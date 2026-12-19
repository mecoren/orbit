/**
 * 截取 React/Tauri 版桌面 UI 作为 GPUI 复刻的逐像素参照。
 *
 * 运行前提：`apps/desktop-tauri` 已用 `VITE_E2E_MOCK=1` 起在 5273 端口
 * （ipc-mock 会伪造 Tauri IPC，`window.__orbitMock` 暴露内存库）。
 *
 * 用法：node scripts/shoot-react.mjs [输出.png] [路由]
 *   node scripts/shoot-react.mjs target/gpui-shots/react-todo.png /todo
 */
import { chromium } from "@playwright/test";
import path from "node:path";

const out = process.argv[2] || "target/gpui-shots/react-todo.png";
const route = process.argv[3] || "/todo";
const base = process.env.ORBIT_WEB_URL || "http://127.0.0.1:5273";

const browser = await chromium.launch();
const page = await browser.newPage({
  viewport: { width: 1280, height: 832 },
  deviceScaleFactor: 1,
  colorScheme: "dark",
});

await page.goto(`${base}${route}`, { waitUntil: "domcontentloaded" });
await page.getByRole("heading", { name: "全部任务" }).waitFor({ timeout: 60_000 });
await page.evaluate(() => window.__orbitMock?.seed());
await page.getByText("既有任务-今天截止").waitFor({ timeout: 20_000 });
// 等字体/主题/布局稳定，避免截到骨架屏。
await page.waitForTimeout(600);

await page.screenshot({ path: path.resolve(out), fullPage: false });
console.log(`saved ${out}`);
await browser.close();
