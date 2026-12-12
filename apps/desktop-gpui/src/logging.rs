//! 文件日志与崩溃留痕：与 Tauri 壳同口径（`{log_dir}/app_log.log` 4MB×5 轮转、
//! `{log_dir}/crash.log` 1MB×2 轮转）。
//!
//! 为什么需要它：GPUI 壳此前只 `env_logger` 到 stderr，打包后
//! `windows_subsystem = "windows"` 把 stderr 丢弃——设置页「诊断日志」永远是空目录，
//! 用户报障时没有任何现场可给（Tauri 侧 `tauri-plugin-log` 自 2026-09-13 起已有）。
//! 日志是旁路观测：目录不可写时只退化到 stderr，绝不否决启动（与 Tauri
//! `log_dir_writable` 的既有裁决一致）。
//!
//! 口径（PRIVACY.md §三）：**只写本机，不上报**。

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::service;

/// 单个日志文件上限（与 Tauri 插件 `max_file_size(4_000_000)` 同值）。
const LOG_MAX_BYTES: u64 = 4_000_000;
/// 轮转保留代数（`KeepSome(5)`）。
const LOG_KEEP: usize = 5;
/// 崩溃日志单文件上限（与 Tauri `CRASH_LOG_MAX_BYTES` 同值）。
const CRASH_LOG_MAX_BYTES: u64 = 1_000_000;

/// 初始化文件日志 + panic hook。日志目录不可写时静默退化为 stderr。
pub fn init(data_dir: &Path) {
    install_crash_hook(data_dir);
    let dir = service::resolve_log_dir(data_dir);
    if std::fs::create_dir_all(&dir).is_err() {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
            .try_init();
        return;
    }
    rotate_if_needed(&dir, 0);
    let Ok(file) = open_append(&dir.join("app_log.log")) else {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
            .try_init();
        return;
    };
    let writer = TeeWriter {
        file: Some(file),
        dir,
        written: 0,
    };
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Pipe(Box::new(writer)))
        .try_init();
}

/// 同时写 stderr 与 `app_log.log`，超过上限就地轮转。
struct TeeWriter {
    file: Option<std::fs::File>,
    dir: PathBuf,
    written: u64,
}

impl std::io::Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        if self.written + buf.len() as u64 > LOG_MAX_BYTES {
            // Windows 不允许 rename 一个仍打开的文件：先释放句柄再轮转。
            self.file.take();
            rotate_if_needed(&self.dir, LOG_KEEP);
            self.file = open_append(&self.dir.join("app_log.log")).ok();
            self.written = 0;
        }
        match self.file.as_mut() {
            Some(file) => {
                let written = file.write(buf)?;
                self.written += written as u64;
                Ok(written)
            }
            // 目录突然不可写：已写 stderr，返回成功避免 env_logger 把日志丢弃。
            None => Ok(buf.len()),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let _ = std::io::stderr().flush();
        if let Some(file) = self.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

fn open_append(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
}

/// `app_log.log` 超限时移位：`.5` 删除，`.4→.5` … `app_log.log→.1`。
fn rotate_if_needed(dir: &Path, _keep: usize) {
    let current = dir.join("app_log.log");
    let too_large = std::fs::metadata(&current)
        .map(|meta| meta.len() > LOG_MAX_BYTES)
        .unwrap_or(false);
    if !too_large {
        return;
    }
    let _ = std::fs::remove_file(dir.join(format!("app_log.{LOG_KEEP}.log")));
    for generation in (1..LOG_KEEP).rev() {
        let from = dir.join(format!("app_log.{generation}.log"));
        let to = dir.join(format!("app_log.{}.log", generation + 1));
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::rename(&from, &to);
    }
    let _ = std::fs::remove_file(dir.join("app_log.1.log"));
    let _ = std::fs::rename(&current, dir.join("app_log.1.log"));
}

/// 安装 panic hook：进程退出前把现场落到 `crash.log`（与 Tauri `install_crash_hook` 同格式）。
fn install_crash_hook(data_dir: &Path) {
    let log_dir = service::resolve_log_dir(data_dir);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<non-string panic payload>".to_string());
        append_crash_log(&log_dir, &format!("[panic] {location}\n{payload}"));
        default_hook(info);
    }));
}

/// 追加一条崩溃记录；超限先把 `crash.log` 轮转为 `crash.log.1`。
/// hook 内任何一步失败都只能放弃（不能再 panic）。
fn append_crash_log(dir: &Path, message: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let entry = format!("=== {ts} ===\n{message}\n\n");
    let path = dir.join("crash.log");
    let too_large = std::fs::metadata(&path)
        .map(|meta| meta.len() > CRASH_LOG_MAX_BYTES)
        .unwrap_or(false);
    if too_large {
        let backup = dir.join("crash.log.1");
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::rename(&path, &backup);
    }
    if let Ok(mut file) = open_append(&path) {
        let _ = file.write_all(entry.as_bytes());
    }
}
