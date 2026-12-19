//! orbit-cmp-ffi — Compose Multiplatform 端 FFI 探针与桥接薄壳。
//!
//! 边界口径：
//! - **JSON 入/出**：跨语言只交换 UTF-8 JSON 字符串，不暴露 Rust 类型布局；
//!   平台侧（Kotlin JNI / iOS cinterop）零 Rust 依赖，DTO 演进只改 JSON 字段。
//! - **无业务逻辑**：每个 op 一行委托 `orbit_core::api::*`，与 orbit-flutter
//!   FRB 函数、桌面 Tauri command 同源。
//! - **双入口**：
//!   - JNI：`Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall`
//!     （Android / 桌面 JVM 同一符号；Kotlin 侧 `OrbitCoreNative` 封装）；
//!   - C ABI：`orbit_cmp_ffi_call(op, payload) -> *mut c_char` +
//!     `orbit_cmp_ffi_free(ptr)`（iOS staticlib cinterop 预留）。
//!
//! 探针 ops（当前阶段，验证 read/write + JSON 回传构建矩阵）：
//! - `ping`：`{"ok":true,"bridge":"orbit-cmp-ffi","version":"0.1.4"}`
//! - `init` `{"base_dir":"..."}`：初始化明文库（与 Flutter `db_init_plaintext` 同口径）
//! - `create_task` `{"title":"...", ...}`：`business_api::create_todo_task`
//! - `get_task` `{"id":1}`：`business_api::get_todo_task`
//! - `list_tasks` `{"page":1,"page_size":20}`：`business_api::list_todo_tasks`
//!
//! 后续替换路径：按需把 `dispatch` 的 op 逐项扩展到 todo 全量/同步/备份/加密，
//! 再把 Kotlin `OrbitRepository` 按域切到 FFI（`OrbitCoreNative.call`）。

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{Value, json};
use sqlx::SqlitePool;

struct BridgeState {
    pool: SqlitePool,
    #[allow(dead_code)]
    base_dir: PathBuf,
}

static STATE: Lazy<Mutex<Option<BridgeState>>> = Lazy::new(|| Mutex::new(None));
static RUNTIME: Lazy<tokio::runtime::Runtime> = Lazy::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("orbit-cmp-ffi: tokio runtime 初始化失败")
});

fn ok_json(mut value: Value) -> String {
    if let Some(obj) = value.as_object_mut() {
        obj.insert("ok".to_string(), Value::Bool(true));
    }
    value.to_string()
}

fn err_json(message: impl Into<String>) -> String {
    json!({ "ok": false, "error": message.into() }).to_string()
}

fn with_pool(f: impl FnOnce(&SqlitePool) -> Result<Value, String>) -> Result<Value, String> {
    let guard = STATE.lock();
    let state = guard
        .as_ref()
        .ok_or_else(|| "[not_initialized] 数据库未初始化，请先调用 init".to_string())?;
    f(&state.pool)
}

async fn init_db(base_dir: String) -> Result<Value, String> {
    if base_dir.is_empty() {
        return Err("[invalid_input] base_dir 不能为空".to_string());
    }
    let dir = PathBuf::from(&base_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let db_path = orbit_core::db::lifecycle::db_path(&dir);
    let pool = orbit_core::db::pool::init_pool_unencrypted(&db_path)
        .await
        .map_err(|e| format!("数据库初始化失败: {e}"))?;
    *STATE.lock() = Some(BridgeState {
        pool,
        base_dir: dir,
    });
    Ok(json!({
        "db_path": db_path.display().to_string(),
    }))
}

fn dispatch(op: &str, payload: &str) -> String {
    let result: Result<Value, String> = match op {
        "ping" => Ok(json!({
            "bridge": "orbit-cmp-ffi",
            "version": env!("CARGO_PKG_VERSION"),
            "orbit_core": orbit_core_version(),
        })),
        "init" => {
            #[derive(serde::Deserialize)]
            struct InitInput {
                base_dir: String,
            }
            serde_json::from_str::<InitInput>(payload)
                .map_err(|e| format!("[invalid_input] init 参数解析失败: {e}"))
                .and_then(|input| RUNTIME.block_on(init_db(input.base_dir)))
        }
        "create_task" => (|| {
            let input: orbit_core::models::business::TodoTaskCreateInput =
                serde_json::from_str(payload)
                    .map_err(|e| format!("[invalid_input] create_task 参数解析失败: {e}"))?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_task(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "get_task" => (|| {
            let value: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
            let id = value
                .get("id")
                .and_then(Value::as_i64)
                .ok_or_else(|| "[invalid_input] get_task 缺 id".to_string())?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "list_tasks" => {
            let value: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
            let mut filter = orbit_core::models::business::ListFilter {
                page: value.get("page").and_then(Value::as_u64).unwrap_or(1) as u32,
                page_size: value.get("page_size").and_then(Value::as_u64).unwrap_or(20) as u32,
                ..Default::default()
            };
            filter.sort_key = value
                .get("sort_key")
                .and_then(Value::as_str)
                .map(str::to_string);
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_tasks(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        }
        other => Err(format!("[unknown_op] 未知 op: {other}")),
    };
    match result {
        Ok(value) => ok_json(value),
        Err(message) => err_json(message),
    }
}

fn orbit_core_version() -> &'static str {
    // 同 workspace.package.version（orbit-core 未暴露常量，取桥版本即可；
    // 需要精确值时可从 Cargo.lock/构建期注入，探针阶段不做额外依赖）。
    env!("CARGO_PKG_VERSION")
}

// ── C ABI（iOS cinterop / 任意 C 宿主）──

/// C ABI 入口：传入 op 与 payload（NUL 结尾 UTF-8），返回新分配的 JSON 字符串
/// （NUL 结尾）；调用方必须用 [orbit_cmp_ffi_free] 释放。
#[unsafe(no_mangle)]
pub extern "C" fn orbit_cmp_ffi_call(op: *const c_char, payload: *const c_char) -> *mut c_char {
    if op.is_null() || payload.is_null() {
        return to_c_string(err_json("[invalid_input] op/payload 为空指针"));
    }
    let op_str = unsafe { CStr::from_ptr(op) }.to_string_lossy();
    let payload_str = unsafe { CStr::from_ptr(payload) }.to_string_lossy();
    to_c_string(dispatch(&op_str, &payload_str))
}

/// 释放 [orbit_cmp_ffi_call] 返回的字符串。
#[unsafe(no_mangle)]
pub extern "C" fn orbit_cmp_ffi_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

fn to_c_string(text: String) -> *mut c_char {
    CString::new(text)
        .unwrap_or_else(|_| {
            CString::new("{\"ok\":false,\"error\":\"NUL byte in response\"}").unwrap()
        })
        .into_raw()
}

// ── JNI 入口（Android / 桌面 JVM；iOS 不编译）──

#[cfg(not(target_os = "ios"))]
mod jni_entry {
    use super::dispatch;
    use jni::JNIEnv;
    use jni::objects::{JClass, JString};
    use jni::sys::jstring;

    /// Kotlin: `cn.wait.orbit.cmp.core.ffi.OrbitCoreNativeJni.nativeCall(op, payload)`。
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall(
        mut env: JNIEnv,
        _class: JClass,
        op: JString,
        payload: JString,
    ) -> jstring {
        let op_str: String = env.get_string(&op).map(|s| s.into()).unwrap_or_default();
        let payload_str: String = env
            .get_string(&payload)
            .map(|s| s.into())
            .unwrap_or_default();
        let response = dispatch(&op_str, &payload_str);
        match env.new_string(response) {
            Ok(value) => value.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_returns_json() {
        let out = dispatch("ping", "{}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["bridge"], "orbit-cmp-ffi");
    }

    #[test]
    fn unknown_op_returns_error_json() {
        let out = dispatch("nope", "{}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("unknown_op"));
    }

    #[test]
    fn init_create_get_list_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().display().to_string();
        let out = dispatch("init", &json!({ "base_dir": base }).to_string());
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{out}");
        let out = dispatch("create_task", r#"{"title":"ffi probe task"}"#);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{out}");
        let id = v["task"]["id"].as_i64().unwrap();
        let out = dispatch("get_task", &json!({ "id": id }).to_string());
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{out}");
        assert_eq!(v["task"]["title"], "ffi probe task");
        let out = dispatch("list_tasks", r#"{"page":1,"page_size":20}"#);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{out}");
        assert_eq!(v["items"].as_array().unwrap().len(), 1);
        assert_eq!(v["items"][0]["title"], "ffi probe task");
    }
}
