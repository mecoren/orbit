#!/usr/bin/env node
/**
 * token-parity.mjs — Flutter ↔ CMP 设计 token 逐值对拍（零依赖，2026-12-19 第二十七轮）。
 *
 * 以 Flutter `apps/mobile/lib/core/theme/` 与 `logic/*` 现网源码为真值，逐值比对
 * CMP `OrbitTheme.kt` / 组件原语的色彩、间距、圆角、字阶与关键几何，防止
 * 「风格重构」再次偏离 Flutter 现网（2026-12-18 e16266c Apple 换血事故）。
 *
 * 用法：node scripts/token-parity.mjs   # 通过输出 TOKEN_PARITY_OK，失败退出码 1
 */
import { readFileSync } from 'node:fs';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const appRoot = join(here, '..');
const repo = join(here, '..', '..', '..');
const readFlutter = (rel) => readFileSync(join(repo, 'apps/mobile/lib', rel), 'utf8');
const readCmp = (rel) => readFileSync(join(appRoot, rel), 'utf8');

let failures = 0;
let total = 0;
function check(name, ok, detail = '') {
  total++;
  if (!ok) failures++;
  if (!ok) console.log(`FAIL  ${name}${detail ? ` — ${detail}` : ''}`);
}
function eq(name, actual, expected) {
  check(name, actual === expected, `CMP=${actual} Flutter=${expected}`);
}

const theme = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitTheme.kt');
const components = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
const taskRow = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt');
const cardSegment = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCardSegment.kt');
const homeShell = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const todayStrip = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/TodayStrip.kt');
const taskQuery = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskQuery.kt');
const taskViews = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const sidebar = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const settingsScreens = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');

// ── 1. AppColorSet 亮/暗色板逐字段 ──
const flutterColors = readFlutter('core/theme/app_colors.dart');
function parseFlutterSet(name) {
  const m = new RegExp(`static const AppColorSet ${name} = AppColorSet\\(([\\s\\S]*?)\\);`).exec(flutterColors);
  const out = {};
  if (m) for (const mm of m[1].matchAll(/(\w+):\s*Color\(0x([0-9A-Fa-f]{8})\)/g)) out[mm[1]] = mm[2].toUpperCase();
  return out;
}
function parseCmpSet(name) {
  const m = new RegExp(`val ${name} = OrbitColors\\(([\\s\\S]*?)\\n\\)`).exec(theme);
  const out = {};
  if (m) for (const mm of m[1].matchAll(/(\w+) = Color\(0x([0-9A-Fa-f]{8})\)/g)) out[mm[1]] = mm[2].toUpperCase();
  return out;
}
for (const [flutterName, cmpName] of [['light', 'OrbitLightColors'], ['dark', 'OrbitDarkColors']]) {
  const f = parseFlutterSet(flutterName);
  const c = parseCmpSet(cmpName);
  check(`色板解析：${flutterName} / ${cmpName}`, Object.keys(f).length >= 16 && Object.keys(c).length >= 16, `Flutter=${Object.keys(f).length} CMP=${Object.keys(c).length}`);
  for (const key of Object.keys(f)) eq(`色板.${flutterName}.${key}`, c[key], f[key]);
  // CMP 侧不得残留 Apple 风格色值（灯改回归防护）
  for (const banned of ['111114', '63636A', '9C9CA3', '1A9E6F', 'D9480F', 'F3F4F6']) {
    check(`色板无 Apple 残留 ${banned}（${cmpName}）`, !JSON.stringify(c).includes(banned));
  }
}

// ── 2. 双强调色与语义色（Flutter OrbitAccents ↔ CMP 顶层常量） ──
const flutterAccents = readFlutter('core/theme/orbit_accents.dart');
function flutterConst(src, name) {
  const m = new RegExp(`${name}\\s*=\\s*Color\\(0x([0-9A-Fa-f]{8})\\)`).exec(src);
  return m ? m[1].toUpperCase() : null;
}
function cmpTopColor(name) {
  const m = new RegExp(`val ${name} = Color\\(0x([0-9A-Fa-f]{8})\\)`).exec(theme);
  return m ? m[1].toUpperCase() : null;
}
eq('强调色 todoAccent', cmpTopColor('OrbitTodoAccent'), flutterConst(flutterAccents, 'todoAccent'));
eq('强调色 themeAccent 默认', cmpTopColor('OrbitThemeAccentDefault'), flutterConst(flutterAccents, 'defaultThemeAccent'));
eq('语义色 overdueRed', cmpTopColor('OrbitOverdueRed'), flutterConst(flutterAccents, 'overdueRed'));
eq('语义色 starYellow', cmpTopColor('OrbitStarYellow'), flutterConst(flutterAccents, 'starYellow'));
eq('语义色 myDayAmber', cmpTopColor('OrbitMyDayAmber'), flutterConst(flutterAccents, 'myDayAmber'));
eq('语义色 doneGreen', cmpTopColor('OrbitDoneGreen'), flutterConst(flutterAccents, 'doneGreen'));
check('CMP 强调色为 Flutter 主题蓝 #4E8CFF', theme.includes('val OrbitThemeAccentDefault = Color(0xFF4E8CFF)'));
check('CMP 不残留 Apple 单色墨（OrbitType/inkGlass 等）', !theme.includes('OrbitType') && !theme.includes('inkGlass') && !theme.includes('titanium'));

// ── 3. 月历周末/调休徽标色 ──
const flutterMonthCal = readFlutter('shared/widgets/shadcn/orbit_month_calendar.dart');
const cmpLight = parseCmpSet('OrbitLightColors');
eq('月历周末色', cmpLight.calendarWeekend, flutterConst(flutterMonthCal, 'weekend'));
eq('月历调休徽标色', cmpLight.calendarWorkdayBadge, flutterConst(flutterMonthCal, 'workdayBadge'));

// ── 4. 优先级六档 / 状态 / 四象限 / 快捷视图 / 色板 ──
const flutterTaskLogic = readFlutter('modules/todo/logic/task_logic.dart');
const flutterPriority = [.../String priorityColorHex\(int priority\) => switch \(priority\) \{([\s\S]*?)\};/.exec(flutterTaskLogic)[1].matchAll(/(\d) => '#([0-9A-F]{6})'/gi)].map((m) => `#${m[2].toUpperCase()}`);
const cmpPriority = [.../val colors = listOf\(([^)]+)\)/.exec(taskQuery)[1].matchAll(/"#([0-9A-F]{6})"/gi)].map((m) => `#${m[1].toUpperCase()}`);
eq('优先级六档色板（0..5）', cmpPriority.join(','), flutterPriority.join(','));
const flutterStatus = {
  doing: /'doing' => '#([0-9A-F]{6})'/i.exec(flutterTaskLogic)[1].toUpperCase(),
  done: /'done' => '#([0-9A-F]{6})'/i.exec(flutterTaskLogic)[1].toUpperCase(),
  pending: /_ => '#([0-9A-F]{6})',\s*\};\s*\n\s*\/\/\/ 状态文案/.exec(flutterTaskLogic)?.[1]?.toUpperCase() ?? '6B7280',
};
const cmpStatusDoing = /TaskStatus\.DOING -> "#([0-9A-F]{6})"/i.exec(taskViews)?.[1]?.toUpperCase();
const cmpStatusDone = /TaskStatus\.DONE -> "#([0-9A-F]{6})"/i.exec(taskViews)?.[1]?.toUpperCase();
const cmpStatusPending = /TaskStatus\.PENDING -> "#([0-9A-F]{6})"/i.exec(taskViews)?.[1]?.toUpperCase();
eq('状态色 doing', cmpStatusDoing, flutterStatus.doing);
eq('状态色 done', cmpStatusDone, flutterStatus.done);
eq('状态色 pending', cmpStatusPending, flutterStatus.pending);
const flutterQuadrant = {
  URGENT_IMPORTANT: flutterConst(flutterAccents, 'overdueRed').slice(-6),
  IMPORTANT_NOT_URGENT: flutterConst(flutterAccents, 'myDayAmber').slice(-6),
  URGENT_NOT_IMPORTANT: flutterConst(flutterAccents, 'todoAccent').slice(-6),
  NEITHER: flutterConst(flutterAccents, 'doneGreen').slice(-6),
};
for (const [q, hex] of Object.entries(flutterQuadrant)) {
  const m = new RegExp(`${q}\\("[^"]+", "#([0-9A-F]{6})"\\)`, 'i').exec(taskQuery);
  eq(`四象限色 ${q}`, m ? m[1].toUpperCase() : null, hex);
}
const flutterLabelPalette = [.../const List<String> labelPaletteHexes = \[([\s\S]*?)\];/.exec(flutterTaskLogic)[1].matchAll(/'#([0-9A-F]{6})'/gi)].map((m) => `#${m[1].toUpperCase()}`);
const cmpLabelPalette = [.../val LabelPaletteHexes = listOf\(([\s\S]*?)\)/.exec(settingsScreens)[1].matchAll(/"#([0-9A-F]{6})"/gi)].map((m) => `#${m[1].toUpperCase()}`);
eq('标签/强调色 10 色板', cmpLabelPalette.join(','), flutterLabelPalette.join(','));
const flutterQuick = {};
for (const m of /QuickViewKey\.(\w+) => '#([0-9A-F]{6})'/g.exec(flutterTaskLogic) ? flutterTaskLogic.matchAll(/QuickViewKey\.(\w+) => '#([0-9A-F]{6})'/g) : []) {
  flutterQuick[m[1]] = `#${m[2].toUpperCase()}`;
}
const quickMap = [
  ['MY_DAY', 'myDay'], ['TODAY', 'today'], ['UPCOMING', 'planned'], ['NEXT_7_DAYS', 'week'],
  ['ALL', 'all'], ['OPEN', 'undone'], ['DONE', 'done'], ['FAVORITE', 'favorite'], ['NO_DATE', 'nodate'],
];
for (const [cmpKey, flKey] of quickMap) {
  const m = new RegExp(`QuickView\\.${cmpKey} -> hexColor\\("#([0-9A-F]{6})"\\)`, 'i').exec(sidebar);
  eq(`快捷视图色 ${cmpKey}`, m ? m[1].toUpperCase() : null, flutterQuick[flKey]?.replace('#', '') ?? null);
}

// ── 5. Dimens 逐键 ──
const flutterDimensSrc = readFlutter('core/theme/app_dimens.dart');
const flutterDimensRaw = {};
for (const m of flutterDimensSrc.matchAll(/static const double (\w+) = ([^;]+);/g)) flutterDimensRaw[m[1]] = m[2].trim();
const flutterDimens = {};
const resolve = (v, depth = 0) => {
  if (/^-?[\d.]+$/.test(v)) return Number(v);
  if (depth > 8) return NaN;
  return flutterDimensRaw[v] !== undefined ? resolve(flutterDimensRaw[v], depth + 1) : NaN;
};
for (const k of Object.keys(flutterDimensRaw)) flutterDimens[k] = resolve(flutterDimensRaw[k]);
const cmpDimens = {};
for (const m of theme.slice(theme.indexOf('object OrbitDimens')).matchAll(/val (\w+) = ([\d.]+)\.dp/g)) cmpDimens[m[1]] = Number(m[2]);
for (const k of Object.keys(flutterDimens)) {
  eq(`间距/尺寸 ${k}`, cmpDimens[k], flutterDimens[k]);
}

// ── 6. Shapes 逐键 ──
const flutterShapes = {};
for (const m of readFlutter('core/theme/app_shapes.dart').matchAll(/static const double (radius\w+) = ([\d.]+);/g)) flutterShapes[m[1]] = Number(m[2]);
const cmpShapes = {};
for (const m of theme.slice(theme.indexOf('object OrbitShapes')).matchAll(/const val (\w+) = ([\d.]+)f/g)) cmpShapes[m[1]] = Number(m[2]);
for (const k of Object.keys(flutterShapes)) eq(`圆角 ${k}`, cmpShapes[k], flutterShapes[k]);

// ── 7. 关键组件几何（Flutter 现网原语真值） ──
check('页头（非 OS4）标题 18sp / 行高 56 / 水平 16', components.includes('fontSize = 18.sp') && components.includes('.height(56.dp)') && components.includes('.padding(horizontal = 16.dp)'));
check('页头（OS4）标题 20sp / 副标 12sp', components.includes('fontSize = 20.sp') && components.includes('fontSize = 12.sp'));
check('页头主题色渐变（顶强底弱 8%/10%）', components.includes('colors.accent.copy(alpha = if (dark) 0.10f else 0.08f)'));
check('按钮 48/14/17sp（对齐 Flutter OrbitButton）', components.includes('fontSize = 17.sp') && components.includes('minHeight = OrbitDimens.touchTarget') && components.includes('cornerRadius = OrbitShapes.radiusMedium.dp'));
check('勾选框方角 4dp（对齐 Flutter OrbitCheckbox）', components.includes('RoundedCornerShape(4.dp)'));
check('开关走 SaltUI Switcher + 主题桥', components.includes('Switcher(state = checked, onChange = onCheckedChange') && components.includes('OrbitSaltTheme'));
check('任务行 16sp/500、16/8 内边距、最小高 48', taskRow.includes('fontSize = 16.sp') && taskRow.includes('FontWeight.Medium') && taskRow.includes('padding(horizontal = 16.dp, vertical = 8.dp)') && taskRow.includes('heightIn(min = 48.dp)'));
check('卡片分段圆角 medium(14) + surface 填充', cardSegment.includes('radius: Dp = OrbitShapes.radiusMedium.dp') && cardSegment.includes('val fill = colors.surface') && !cardSegment.includes('surface.copy(alpha = 0.90f)'));
check('今日条 40 高 + surface 底 + 16/8 内边距', todayStrip.includes('.height(40.dp)') && todayStrip.includes('.background(colors.surface)') && todayStrip.includes('.padding(horizontal = 16.dp, vertical = 8.dp)'));
check('底栏选中胶囊使用 navIndicator（Flutter MiuixGlassNavigationBar 同源）', theme.includes('val navIndicator: Color') && homeShell.includes('orbitBottomNavIndicator') && homeShell.includes('colors.navIndicator'));

console.log(`[token-parity] 通过 ${total - failures}/${total}${failures ? `，失败 ${failures}` : ''}`);
if (failures === 0) console.log('TOKEN_PARITY_OK');
process.exit(failures === 0 ? 0 : 1);
