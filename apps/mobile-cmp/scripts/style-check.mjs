#!/usr/bin/env node
/**
 * style-check.mjs — CMP UI token 审计（零依赖，2026-12-14）
 *
 * 目标不是消灭所有字面量（组件内部紧凑网格允许），而是拦住会破坏主题体系的
 * 新增：裸 hex 色、裸黑/白扩张、裸 Duration。白字在强调色/玻璃卡上是合法语义，
 * 因此按基线计数只许降不许升。
 */
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const COMMON = path.join(ROOT, "composeApp", "src", "commonMain", "kotlin");
const UI = path.join(COMMON, "cn", "wait", "orbit", "cmp", "ui");

function walk(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((name) => {
    const full = path.join(dir, name);
    return statSync(full).isDirectory() ? walk(full) : full.endsWith(".kt") ? [full] : [];
  });
}

const files = walk(UI);
// 全生产源集（common/android/desktop/iOS + desktopApp 壳）——测试源集不在此规则内。
const allFiles = [
  COMMON,
  path.join(ROOT, "composeApp", "src", "androidMain", "kotlin"),
  path.join(ROOT, "composeApp", "src", "desktopMain", "kotlin"),
  path.join(ROOT, "composeApp", "src", "iosMain", "kotlin"),
  path.join(ROOT, "desktopApp", "src", "main", "kotlin"),
].flatMap(walk);
const counts = { hex: 0, white: 0, black: 0, duration: 0, println: 0, todo: 0, material: 0, haptic: 0, basicText: 0, nativeUi: 0 };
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

// 全生产源集补充规则（零基线）：不留 println/TODO，不引用 Material 组件。
for (const file of allFiles) {
  const rel = path.relative(ROOT, file).split(path.sep).join("/");
  const text = readFileSync(file, "utf8");
  text.split(/\r?\n/).forEach((line, i) => {
    if (/^\s*println\(/.test(line)) {
      counts.println++;
      hits.push(`${rel}:${i + 1} println：${line.trim()}`);
    }
    if (/TODO\(/.test(line)) {
      counts.todo++;
      hits.push(`${rel}:${i + 1} TODO：${line.trim()}`);
    }
    if (/import androidx\.compose\.material\./.test(line) && !/material\.icons/.test(line)) {
      counts.material++;
      hits.push(`${rel}:${i + 1} Material 组件：${line.trim()}`);
    }
    // 第四十六轮：触感一律经 HapticPolicy/performOrbitHaptic（禁止 UI 裸 HapticFeedbackType / performHapticFeedback）。
    if (/HapticFeedbackType\.|performHapticFeedback\(/.test(line) && !rel.endsWith("data/HapticPolicy.kt")) {
      counts.haptic++;
      hits.push(`${rel}:${i + 1} 裸触感：${line.trim()}`);
    }
    // 第四十七轮：纯 Miuix 纯度——禁止 Compose 基础 BasicTextField 与平台原生对话框/Toast 回流。
    if (/import androidx\.compose\.foundation\.text\.BasicTextField|BasicTextField\(/.test(line)) {
      counts.basicText++;
      hits.push(`${rel}:${i + 1} 非 Miuix 输入：${line.trim()}`);
    }
    if (/import android\.widget\.(Toast|AlertDialog)|import android\.app\.(AlertDialog|DatePickerDialog|TimePickerDialog)|Toast\.makeText\(/.test(line)) {
      counts.nativeUi++;
      hits.push(`${rel}:${i + 1} 原生控件：${line.trim()}`);
    }
  });
}

const limits = { hex: 0, white: 12, black: 2, duration: 0, println: 0, todo: 0, material: 0, haptic: 0, basicText: 0, nativeUi: 0 };
const failures = [];
for (const key of Object.keys(limits)) {
  if (counts[key] > limits[key]) {
    failures.push(`${key}=${counts[key]} > ${limits[key]}`);
  }
}
console.log(`[style-check] files=${files.length}/${allFiles.length} hex=${counts.hex} white=${counts.white} black=${counts.black} duration=${counts.duration} println=${counts.println} todo=${counts.todo} material=${counts.material} haptic=${counts.haptic} basicText=${counts.basicText} nativeUi=${counts.nativeUi}`);
for (const hit of hits.slice(0, 20)) console.log(`  ${hit}`);
if (failures.length) {
  console.error(`[style-check] FAIL：\n  ${failures.join("\n  ")}`);
  process.exit(1);
}
console.log("[style-check] 通过");
