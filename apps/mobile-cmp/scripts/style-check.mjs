#!/usr/bin/env node
/**
 * style-check.mjs — CMP UI token 审计（零依赖，2026-12-14）
 *
 * 目标不是消灭所有字面量（组件内部紧凑网格允许），而是拦住会破坏主题体系的
 * 新增：裸 hex 色、裸黑/白扩张、裸 Duration。白字在强调色/玻璃卡上是合法语义，
 * 因此按基线计数只许降不许升。
 */
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const UI = path.join(ROOT, "composeApp", "src", "commonMain", "kotlin", "cn", "wait", "orbit", "cmp", "ui");

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    return statSync(full).isDirectory() ? walk(full) : full.endsWith(".kt") ? [full] : [];
  });
}

const files = walk(UI);
const counts = { hex: 0, white: 0, black: 0, duration: 0 };
const hits = [];
for (const file of files) {
  const rel = path.relative(ROOT, file).split(path.sep).join("/");
  const text = readFileSync(file, "utf8");
  const lines = text.split(/\r?\n/);
  lines.forEach((line, i) => {
    if (/Color\(0x/.test(line) && !rel.endsWith("ui/components/OrbitComponents.kt")) {
      counts.hex++;
      hits.push(`${rel}:${i + 1} 裸 hex：${line.trim()}`);
    }
    if (/Color\.White/.test(line)) counts.white++;
    if (/Color\.Black/.test(line)) counts.black++;
    if (/\bDuration\(/.test(line)) {
      counts.duration++;
      hits.push(`${rel}:${i + 1} 裸 Duration：${line.trim()}`);
    }
  });
}

const limits = { hex: 0, white: 12, black: 2, duration: 0 };
const failures = [];
for (const key of Object.keys(limits)) {
  if (counts[key] > limits[key]) {
    failures.push(`${key}=${counts[key]} > ${limits[key]}`);
  }
}
console.log(`[style-check] files=${files.length} hex=${counts.hex} white=${counts.white} black=${counts.black} duration=${counts.duration}`);
for (const hit of hits.slice(0, 20)) console.log(`  ${hit}`);
if (failures.length) {
  console.error(`[style-check] FAIL：\n  ${failures.join("\n  ")}`);
  process.exit(1);
}
console.log("[style-check] 通过");
