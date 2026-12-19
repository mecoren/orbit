// Playwright 冒烟配置（07 报告 §五-P2#19）
//
// 策略：纯浏览器环境跑主链路——不启动 Tauri 壳，src/test/ipc-mock.ts
// 在页面加载时伪造 __TAURI_INTERNALS__ 接管 invoke/listen，内存库模拟
// Rust 后端。这样 e2e 只依赖 vite dev server（CI 上免 Rust 工具链），
// 与 web job 同一依赖面。
//
// ⚠️ 覆盖边界：这批 e2e 跑的是 mock IPC + 内存库，**不覆盖真 Tauri 壳**。
// 全绿不能证明 IPC 契约、Tauri 权限 scope、更新器 relaunch、崩溃日志轮转
// 在 WebView2 运行时正确；发布前仍需单独做真机 / 真壳冒烟（docs/08 §7）。
// 这条边界由 src/test/ipc-contract.test.ts 的静态用例锁住，别误当验收证据。
//
// - webServer：自动起 apps/desktop-tauri 的 vite dev——专用端口 5273，
//   不用 vite 默认 5173：reuseExistingServer 在本地会直连已监听端口，
//   若恰被同机其他项目的 dev server 占用（实测踩过），测试会全程跑在
//   别人的页面上静默假绿/假红。5273 + strictPort 双保险。
// - 只装 chromium：冒烟主链路单浏览器足够（07 原文「新建→完成→删除」）
// - workers 显式钉死：默认取「逻辑核一半」，本机 12 核 → 6 worker，实测每个
//   worker 各自冷启一套 React SPA + vite 按需编译，`page.goto("/")` 后等
//   「全部任务」标题的 30s 会 starve：全量并行 6 个 calendar 用例假红（同一
//   代码 --workers=3 全绿）。过订阅只在本机高核机器上出现，CI 2 核本来就跑
//   1 worker，所以这批假红长期只在本机冒出来。钉 3/2 后本地与 CI 同口径。
import { defineConfig, devices } from "@playwright/test";

const PORT = 5273;

export default defineConfig({
  testDir: "./e2e",
  timeout: 30_000,
  workers: process.env.CI ? 2 : 3,
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  reporter: process.env.CI ? "github" : "list",
  use: {
    baseURL: `http://localhost:${PORT}`,
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] },
    },
  ],
  webServer: {
    command: "pnpm --filter orbit dev --port " + PORT,
    // VITE_E2E_NO_STRICT=1：mock IPC 同步 resolve 与 React 19 StrictMode 的
    // 双调用/批处理组合会让事件内写命令的子树提交静默丢失（见 main.tsx 注释）。
    // 经 webServer.env 注入，跨平台免 cross-env 依赖。
    env: { VITE_E2E_NO_STRICT: "1" },
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
    stdout: "ignore",
    timeout: 60_000,
  },
});
