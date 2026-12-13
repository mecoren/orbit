import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

import App from "./App";
import { initThemeOnStartup, initFontSettingsOnStartup } from "./lib/theme";
import { hydrateUiPreferences, installUiPreferenceMirror } from "./lib/ui-preferences";
import { applyPlatformClass } from "./lib/platform";
import { installBrowserIpc } from "./test/ipc-mock";
import "./index.css";

// 纯浏览器环境（Playwright 冒烟，#19）：伪造 __TAURI_INTERNALS__ 接管
// invoke/listen。两种情形需要 mock：
//  1) vite dev（DEV=true）—— Playwright e2e；
//  2) 生产构建 + VITE_E2E_MOCK=1 —— CI 的 growth-curve 内存门禁要拿
//     window.__orbitMock 预置万行数据，且它量的是**构建产物口径**（不能用
//     dev server 替代，否则 baselines.json 的历史数值失去可比性）。
// 正式发布构建两者皆 false：Rollup 静态折叠掉整个分支，dist 无 mock 特征
// 字符串（安全口径不变）。真实 Tauri WebView 已注入 internals，任何情况下
// 都不覆盖。⚠️ 只加 DEV 守卫会让内存门禁在生产产物里找不到 mock 而立刻失败。
// 刻意保持同步调用：mock 必须在 React 首帧渲染前装好，改成动态 import + await
// 会改变启动时序，需重跑 e2e 全量冒烟后再评估。
if (
  (import.meta.env.DEV || import.meta.env.VITE_E2E_MOCK === "1") &&
  !("__TAURI_INTERNALS__" in window)
) {
  installBrowserIpc();
}

// 启动时初始化主题：在 React 渲染前应用持久化主题，避免主题闪烁（FOUC）
// 双壳偏好同步必须在主题/字体初始化与 React 挂载之前完成：
// 共享文件更新 → 先导入 localStorage，避免首帧按旧主题渲染再闪一次。
async function bootstrap() {
  try {
    await hydrateUiPreferences();
  } catch (error) {
    console.warn("[startup] 共享偏好同步失败，继续本地启动", error);
  }
  // 启动时初始化主题：在 React 渲染前应用持久化主题，避免主题闪烁（FOUC）
  initThemeOnStartup();
  // 启动时恢复字体设置（字体族 + 字号 + 字重），避免字体闪烁
  initFontSettingsOnStartup();
  // 安装双壳偏好镜像：只监听白名单键，300ms 合并写回共享文件
  installUiPreferenceMirror();
  // 平台类挂载：<html> 添加 .platform-{win|mac|linux}——mac 红绿灯让位、
  // Linux 材质 CSS 回退等平台规则依赖此类（须在首帧渲染前生效）
  applyPlatformClass();

  ReactDOM.createRoot(document.getElementById("root")!).render(
    strictModeDisabled ? (
      <QueryClientProvider client={queryClient}>
        <App />
      </QueryClientProvider>
    ) : (
      <React.StrictMode>
        <QueryClientProvider client={queryClient}>
          <App />
        </QueryClientProvider>
      </React.StrictMode>
    ),
  );
}

// 首帧就绪后显示窗口：tauri.conf.json 配 visible:false 隐藏原生空窗，// 由前端在主题/字体初始化后主动 show，消除启动瞬间的白屏闪烁。
// show 需 capability 显式授权 core:window:allow-show——core:default 内含的
// core:window:default 只有只读查询权限，不含 show（2026-10-22 曾因缺此
// 权限 show 被拒且错误被吞，窗口永不显示）；非 Tauri 环境（纯浏览器 dev）
// 无 window API，静默跳过。
// 唯一例外是开机自启拉起（注册项带 --hidden）：不弹主窗，静默驻留托盘，
// 壳层同步已接隐藏回收链（降档 + 超时销毁，常驻内存回落宿主档）。
// 探针链任一环失败都回退「照常显示」；show 失败打 console 留痕
// （壳层另有 8s 兜底 show，见 lib.rs）——窗口不出现比多弹一次严重得多。
void import("@tauri-apps/api/window")
  .then(async ({ getCurrentWindow }) => {
    const hidden = await import("@/lib/tauri")
      .then((m) => m.startupLaunchedHidden())
      .catch(() => false);
    if (!hidden) await getCurrentWindow().show();
  })
  .catch((e) => console.error("[startup] 主窗显示失败", e));

// 生产环境屏蔽默认网页右键菜单：应用内自定义右键菜单在组件层已 stopPropagation，
// 不受此影响；输入类元素保留原生菜单以便复制粘贴。开发环境不屏蔽，便于调试。
if (!import.meta.env.DEV) {
  document.addEventListener("contextmenu", (e) => {
    const target = e.target as Element | null;
    if (!target?.closest("input, textarea, [contenteditable]")) {
      e.preventDefault();
    }
  });
}

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 1000 * 30,
      // 非活跃查询 10 分钟后整体卸载（含缓存数据）：视图切换频繁的
      // task-panel 各 key（搜索/排序/筛选组合）不会无限累积驻留内存；
      // 活跃观察者不受影响，重进视图自动重拉（staleTime 30s 内秒回）。
      gcTime: 1000 * 60 * 10,
      refetchOnWindowFocus: false,
    },
  },
});

// Playwright 冒烟环境（#19）关闭 StrictMode：mock IPC 同步 resolve 与
// React 19 的双调用/批处理组合会让「事件内写命令 → 缓存更新 → 子树提交」
// 静默丢失（渲染函数执行但不提交 DOM；真 Tauri 的 IPC 异步时序不复现）。
// StrictMode 是开发期检查工具而非产品语义，仅 e2e 注入此开关，不影响日常开发。
const strictModeDisabled = import.meta.env.VITE_E2E_NO_STRICT === "1";

// 共享偏好 hydrate 完成、主题/字体应用后，bootstrap 内部创建根并渲染首帧
void bootstrap();
