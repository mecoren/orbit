//! 单实例守卫。
//!
//! 与 Tauri 壳的 `single_instance` 插件同口径：同一用户会话只允许一个实例。
//! 第二个实例启动时不创建窗口，而是把已存在的主窗口提到前台后退出。
//!
//! - Windows：命名互斥量 + `FindWindowW` 唤起；
//! - Linux/macOS：`$XDG_RUNTIME_DIR`（或临时目录）下的 Unix domain socket。
//!   首个实例监听并置「唤起请求」原子标记，由主线程轮询消费；
//!   第二个实例连上 socket 发一条 `activate` 后退出。崩溃遗留的 socket
//!   文件通过「连接失败即删除重建」回收，不需要额外锁文件。
//!
//! 首实例健康度：主循环每轮调用 [`heartbeat`]（2s 落盘一次），第二实例启动
//! 时读心跳；超过 [`HEARTBEAT_STALE_MS`] 说明首实例 UI 线程已卡死，写一条
//! warn 留痕后再尝试唤起（F-P2-9 的「看门狗/心跳留痕」）。

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 首实例心跳落盘周期（5s，卡死阈值 15s 保留 3 次余量；降低空闲写盘）。
const HEARTBEAT_INTERVAL_MS: i64 = 5_000;
/// 首实例卡死判定阈值（UI 主循环 5 个周期未动）。
pub const HEARTBEAT_STALE_MS: i64 = 15_000;

/// 上次落盘时刻（纪元毫秒，0 = 本进程尚未写过）。
static LAST_HEARTBEAT_WRITE_MS: AtomicI64 = AtomicI64::new(0);

/// 心跳是否已停滞：纯函数，供第二实例诊断与单测复用。
///
/// 未来时间戳（时钟回拨）按「新鲜」处理，不误报卡死。
pub fn heartbeat_stale(now_ms: i64, heartbeat_ms: i64, threshold_ms: i64) -> bool {
    now_ms.saturating_sub(heartbeat_ms) > threshold_ms
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn heartbeat_path() -> std::path::PathBuf {
    crate::service::resolve_data_dir().join("singleton.heartbeat")
}

/// 首实例主循环心跳：每轮调用，2s 才真正落盘（原子替换，读侧不会读到半截）。
pub fn heartbeat() {
    let now = now_ms();
    let last = LAST_HEARTBEAT_WRITE_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < HEARTBEAT_INTERVAL_MS {
        return;
    }
    if LAST_HEARTBEAT_WRITE_MS
        .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let path = heartbeat_path();
    let tmp = path.with_extension("tmp");
    if let Err(error) =
        std::fs::write(&tmp, now.to_string()).and_then(|()| std::fs::rename(&tmp, &path))
    {
        log::warn!("single_instance: 心跳写入失败（{error}）；卡死判定将退化为无心跳提示");
    }
}

fn read_heartbeat_ms() -> Option<i64> {
    std::fs::read_to_string(heartbeat_path())
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// 第二实例退出前记录首实例健康度（app_log.log 留痕，不阻塞唤起）。
fn log_existing_instance_health() {
    let now = now_ms();
    match read_heartbeat_ms() {
        Some(heartbeat) if heartbeat_stale(now, heartbeat, HEARTBEAT_STALE_MS) => log::warn!(
            "single_instance: 首实例心跳已停滞 {} ms（阈值 {HEARTBEAT_STALE_MS} ms），可能无响应；仍尝试唤起窗口",
            now.saturating_sub(heartbeat)
        ),
        Some(heartbeat) => log::info!(
            "single_instance: 首实例心跳 {} ms 前，正常唤起",
            now.saturating_sub(heartbeat)
        ),
        None => log::warn!(
            "single_instance: 未读到首实例心跳文件（旧版本或写入失败），无法判断健康度；仍尝试唤起窗口"
        ),
    }
}

/// 单实例守卫。进程存活期间一直持有，Drop 时释放互斥量/socket。
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: usize,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    socket_path: Option<std::path::PathBuf>,
}

/// 尝试成为唯一实例。
///
/// 返回 `Some(guard)` 表示当前进程是唯一实例，`guard` 需存活到进程结束；
/// 返回 `None` 表示已有实例在运行（本进程应尽快退出）。
pub fn acquire() -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        // Local\ 前缀：同一登录会话内唯一，不跨 RDP 会话冲突。
        let name: Vec<u16> = "Local\\OrbitGpui.SingleInstance\0".encode_utf16().collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // 创建失败时放行，宁可多开也不要拒绝启动。
            log::warn!("single_instance: CreateMutexW failed; allowing multiple instances");
            return Some(SingleInstanceGuard { handle: 0 });
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            log_existing_instance_health();
            activate_existing_window();
            return None;
        }
        Some(SingleInstanceGuard {
            handle: handle as usize,
        })
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::acquire()
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Some(SingleInstanceGuard {})
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.handle != 0 {
            use windows_sys::Win32::Foundation::CloseHandle;
            unsafe { CloseHandle(self.handle as _) };
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(path) = self.socket_path.take() {
            let _ = std::fs::remove_file(path);
        }
        // 正常退出清掉心跳：下一次单实例启动不会读到过期时间戳误报卡死。
        let _ = std::fs::remove_file(heartbeat_path());
    }
}

/// 把已存在实例的主窗口恢复并提到前台。
#[cfg(target_os = "windows")]
pub(crate) fn activate_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };

    // GPUI Windows 后端把主窗口平台类名固定为 `Zed::Window`（与 omnipass 实测一致）。
    let class: Vec<u16> = "Zed::Window\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd.is_null() {
        return;
    }
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
}

/// 非 Windows：第二个实例已通过 Unix socket 置位；主线程轮询
/// [`take_activate_request`] 后调用 `window.activate_window()`。
#[cfg(not(target_os = "windows"))]
pub(crate) fn activate_existing_window() {}

/// 取走「第二实例请求唤起」标记（主线程轮询；无请求返回 false）。
///
/// Windows 由第二个进程直接 `SetForegroundWindow`，这里恒为 false。
#[cfg(target_os = "windows")]
pub fn take_activate_request() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn take_activate_request() -> bool {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        unix::ACTIVATE_REQUESTED.swap(false, std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix {
    use std::io::{Read as _, Write as _};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::SingleInstanceGuard;

    /// 第二个实例发来的唤起请求；主线程 200ms/1s 轮询消费。
    pub(super) static ACTIVATE_REQUESTED: AtomicBool = AtomicBool::new(false);

    /// socket 路径：优先 `$XDG_RUNTIME_DIR`（Linux 登录会话目录，登出即清理），
    /// 否则临时目录。名字固定即可——两个目录都是按用户隔离的。
    fn socket_path() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|dir| dir.is_dir())
            .unwrap_or_else(std::env::temp_dir)
            .join("orbit-gpui.sock")
    }

    pub(super) fn acquire() -> Option<SingleInstanceGuard> {
        let path = socket_path();
        match UnixListener::bind(&path) {
            Ok(listener) => {
                listen(listener);
                Some(SingleInstanceGuard {
                    socket_path: Some(path),
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                // 已有实例在监听：发唤起请求后让本进程退出（写失败也退出，
                // 避免在首实例尚未 accept 时再起一个窗口）。
                if let Ok(mut stream) = UnixStream::connect(&path) {
                    super::log_existing_instance_health();
                    let _ = stream.write_all(b"activate");
                    return None;
                }
                // 连接失败 = 上次崩溃遗留的 socket 文件；删除后重试一次。
                let _ = std::fs::remove_file(&path);
                match UnixListener::bind(&path) {
                    Ok(listener) => {
                        listen(listener);
                        Some(SingleInstanceGuard {
                            socket_path: Some(path),
                        })
                    }
                    Err(error) => {
                        log::warn!(
                            "single_instance: 重建 socket 失败（{error}）；允许本进程继续启动"
                        );
                        Some(SingleInstanceGuard { socket_path: None })
                    }
                }
            }
            Err(error) => {
                // 建 socket 失败时放行，宁可多开也不要拒绝启动。
                log::warn!("single_instance: 创建 socket 失败（{error}）；允许本进程继续启动");
                Some(SingleInstanceGuard { socket_path: None })
            }
        }
    }

    fn listen(listener: UnixListener) {
        let listener = Arc::new(listener);
        std::thread::Builder::new()
            .name("orbit-single-instance".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else {
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let mut buffer = [0u8; 32];
                    if stream.read(&mut buffer).is_ok_and(|read| read > 0) {
                        ACTIVATE_REQUESTED.store(true, Ordering::SeqCst);
                    }
                }
            })
            .ok();
    }
}
