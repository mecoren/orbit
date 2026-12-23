//! Orbit 的 NSH 原生扩展：把 `orbit-core` 全量业务以 JSON 路由暴露给 TSX。
//!
//! TSX 侧只认识一个入口：`OrbitCore.request(route, body)`。路由分派、数据库
//! 生命周期、主密码与解锁全部留在 Rust（见 [`service`]），壳层不写业务。

mod keystore;
mod service;

use nsh_core::prelude::*;

/// What the nshm exports to TSX, imported from `orbit-native`.
#[native_module("orbit-native")]
fn native(registry: &mut Registry) {
    registry.module::<OrbitCore>();
}

/// Orbit 核心桥。
#[module]
pub struct OrbitCore;

#[module]
impl OrbitCore {
    /// JSON-in / JSON-out：`route` 见 `docs/21_nsh-desktop-plan.md` §4，
    /// `body` 为空串时按空对象处理。返回值的形状由路由决定（JSON 字符串）。
    pub async fn request(route: String, body: String) -> Result<String, String> {
        match blocking(move || service::dispatch(&route, &body)).await {
            Ok(result) => result,
            Err(err) => Err(format!("核心桥任务失败：{err}")),
        }
    }
}
