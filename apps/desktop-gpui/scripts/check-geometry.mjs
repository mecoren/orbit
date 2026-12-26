#!/usr/bin/env node
/**
 * GPUI 几何验收脚本（Windows 本机）。
 *
 * 启动 release 版 orbit-gpui（临时数据目录 + 不透明窗口），读取
 * `ORBIT_GEOMETRY_PROBE=1` 打印的首帧几何，与 Arke 规格基线逐项比对：
 *   标题栏 48 / 工具行 44 / 状态行 24 / 侧导航 248 / 详情 348 / 行 32 / 分组头 30 / 表头 30
 *
 * 用法：node scripts/check-geometry.mjs [exe路径]
 * 退出码 0 = 全部相等；1 = 缺探针行或数值不符；2 = 可执行文件不存在。
 */
import { spawn } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const exe = resolve(process.argv[2] ?? join(root, "target", "release", "orbit-gpui.exe"));
const dataDir = join(root, "target", "tmp", "geometry-profile");
const expected = {
  titlebar: 48,
  tabs: 44,
  status: 24,
  nav: 248,
  details: 348,
  row: 32,
  group_header: 30,
  table_header: 30,
};

if (!existsSync(exe)) {
  console.error(`[geometry] missing executable: ${exe}`);
  process.exit(2);
}
mkdirSync(dataDir, { recursive: true });

const child = spawn(exe, [], {
  env: {
    ...process.env,
    ORBIT_GEOMETRY_PROBE: "1",
    ORBIT_OPAQUE_WINDOW: "1",
    ORBIT_DATA_DIR: dataDir,
    RUST_LOG: "orbit::geometry=info",
  },
  stdio: ["ignore", "pipe", "pipe"],
});

let buffer = "";
let settled = false;

function finish(code, message) {
  if (settled) return;
  settled = true;
  clearTimeout(timer);
  child.kill();
  if (message) console.log(message);
  process.exit(code);
}

const timer = setTimeout(() => {
  finish(1, "[geometry] timed out waiting for probe line (10s)\n" + buffer);
}, 10_000);

function onData(chunk) {
  buffer += chunk.toString();
  const match = buffer.match(
    /window=(\d+)(?:px)?x(\d+)(?:px)?(?: first_frame_ms=[\d.]+)? titlebar=([\d.]+) tabs=([\d.]+) status=([\d.]+) nav=([\d.]+) details=([\d.]+) row=([\d.]+) group_header=([\d.]+) table_header=([\d.]+)/,
  );
  if (!match) return;
  const actual = {
    window: `${match[1]}x${match[2]}`,
    titlebar: Number(match[3]),
    tabs: Number(match[4]),
    status: Number(match[5]),
    nav: Number(match[6]),
    details: Number(match[7]),
    row: Number(match[8]),
    group_header: Number(match[9]),
    table_header: Number(match[10]),
  };
  const failures = Object.entries(expected)
    .filter(([key, value]) => actual[key] !== value)
    .map(([key, value]) => `${key}: expected ${value}, got ${actual[key]}`);
  if (failures.length > 0) {
    finish(1, `[geometry] FAIL\n  ${failures.join("\n  ")}`);
    return;
  }
  finish(
    0,
    `[geometry] OK window=${actual.window} ` +
      Object.keys(expected)
        .map((key) => `${key}=${actual[key]}`)
        .join(" "),
  );
}

child.stdout.on("data", onData);
child.stderr.on("data", onData);
child.on("error", (error) => finish(1, `[geometry] spawn failed: ${error.message}`));
child.on("exit", (code) => {
  if (!settled) {
    finish(1, `[geometry] process exited (code ${code}) before probe line\n${buffer}`);
  }
});
