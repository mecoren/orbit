#!/usr/bin/env node
/**
 * token-parity.mjs — CMP 设计体系基线校验（零依赖，OS4 / Miuix 主题体系）。
 *
 * 真值来源：
 * - 主题：Miuix ThemeController 生成的 Material 3 色板（默认原生亮/暗色板 +
 *   主题色种子衍生 Monet 色板），Orbit 语义色全部由 Miuix 色板派生；
 * - 主题色档位：默认 Miuix 主色 #3482FF + 18 档种子色（红/粉/紫/…/樱粉）；
 * - 视觉组件：OS4 居中玻璃顶栏（Miuix 玻璃材质 + 居中标题）、OS4 玻璃底栏
 *   （Miuix GlassNavigationBar）、Miuix 偏好组件设置页、横向 Pager 切页；
 * - 功能色（优先级/状态/四象限/标签/快捷视图）与间距/圆角刻度继续逐值校验。
 *
 * 用法：node scripts/token-parity.mjs   # 通过输出 TOKEN_PARITY_OK，失败退出码 1
 */
import { readFileSync } from 'node:fs';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const appRoot = join(here, '..');
const repo = join(here, '..', '..', '..');
const readFlutter = (rel) => readFileSync(join(repo, 'apps/mobile-flutter/lib', rel), 'utf8');
const readCmp = (rel) => readFileSync(join(appRoot, rel), 'utf8');

let failures = 0;
let total = 0;
function check(name, ok, detail = '') {
  total++;
  if (!ok) failures++;
  if (!ok) console.log(`FAIL  ${name}${detail ? ` — ${detail}` : ''}`);
}
function eq(name, actual, expected) {
  check(name, actual === expected, `CMP=${actual} 期望=${expected}`);
}

const theme = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitTheme.kt');
const components = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
const themeModeSelector = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitThemeModeSelector.kt');
const taskRow = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt');
const cardSegment = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCardSegment.kt');
const homeShell = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const todayStrip = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/TodayStrip.kt');
const taskQuery = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskQuery.kt');
const taskViews = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const sidebar = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const settingsScreens = readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');

// ── 1. 主题体系：Miuix ThemeController 驱动整套 Material 3 色板 ──
check('主题走 Miuix ThemeController', theme.includes('ThemeController(') && theme.includes('MiuixThemeHost(controller = controller)'));
check('默认强调色走原生亮/暗色板', theme.includes('ColorSchemeMode.Dark') && theme.includes('ColorSchemeMode.Light') && theme.includes('lightColorScheme()') && theme.includes('darkColorScheme()'));
check('种子主题色走 Monet 衍生色板', theme.includes('ColorSchemeMode.MonetLight') && theme.includes('ColorSchemeMode.MonetDark') && theme.includes('ThemePaletteStyle.TonalSpot') && theme.includes('keyColor = if (nativeDefault) null else accent'));
check(
  'Orbit 语义色由 Miuix 色板派生',
  ['scheme.surface', 'scheme.surfaceContainer', 'scheme.surfaceContainerHighest', 'scheme.surfaceContainerHigh', 'scheme.outline', 'scheme.primary', 'scheme.onSurface', 'scheme.onSurfaceVariantSummary', 'scheme.onSurfaceVariantActions', 'scheme.disabledOnSurface', 'scheme.dividerLine', 'scheme.error', 'scheme.onPrimary'].every((t) => theme.includes(t)),
);
check('默认强调色为 Miuix 主色 #3482FF', theme.includes('val OrbitThemeAccentDefault = Color(0xFF3482FF)'));
check('CMP 不残留 Apple 单色墨（OrbitType/inkGlass 等）', !theme.includes('OrbitType') && !theme.includes('inkGlass') && !theme.includes('titanium'));
check('CMP 不残留 SaltUI 主题桥', !theme.includes('SaltTheme') && !components.includes('OrbitSaltTheme') && !components.includes('Switcher('));

// ── 2. 主题色档位（默认 + 18 档种子色） ──
const seedMatches = [...theme.matchAll(/OrbitSeedColor\("([^"]+)", "#([0-9A-Fa-f]{6})"\)/g)].map((m) => ({ label: m[1], hex: m[2].toUpperCase() }));
eq('主题色档位数量（默认 + 18 档种子色）', seedMatches.length, 19);
eq('默认主题色档位', seedMatches[0]?.hex, '3482FF');
const expectedSeeds = ['F44336', 'E91E63', '9C27B0', '3F51B5', '2196F3', '03A9F4', '00BCD4', '009688', '4FAF50', '8BC3A4', 'CDDC39', 'FFEB3B', 'FFC107', 'FF9800', 'FF5722', '795548', '607D8F', 'FF9CA8'];
eq('18 档种子色逐值', seedMatches.slice(1).map((s) => s.hex).join(','), expectedSeeds.join(','));
eq('默认设置强调色为默认主题色', /val accentHex: String = "#([0-9A-F]{6})"/.exec(readCmp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt'))?.[1]?.toUpperCase(), '3482FF');

// ── 3. 语义色与月历标记 ──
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
eq('语义色 overdueRed', cmpTopColor('OrbitOverdueRed'), flutterConst(flutterAccents, 'overdueRed'));
eq('语义色 starYellow', cmpTopColor('OrbitStarYellow'), flutterConst(flutterAccents, 'starYellow'));
eq('语义色 myDayAmber', cmpTopColor('OrbitMyDayAmber'), flutterConst(flutterAccents, 'myDayAmber'));
eq('语义色 doneGreen', cmpTopColor('OrbitDoneGreen'), flutterConst(flutterAccents, 'doneGreen'));
const flutterMonthCal = readFlutter('shared/widgets/shadcn/orbit_month_calendar.dart');
check('月历周末色', theme.includes(`calendarWeekend = Color(0xFF${flutterConst(flutterMonthCal, 'weekend').slice(-6)})`));
check('月历调休徽标色', theme.includes(`calendarWorkdayBadge = Color(0xFF${flutterConst(flutterMonthCal, 'workdayBadge').slice(-6)})`));

// ── 4. 功能色：优先级六档 / 状态 / 四象限 / 标签色板 / 快捷视图 ──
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
eq('标签 10 色板', cmpLabelPalette.join(','), flutterLabelPalette.join(','));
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

// ── 5. Dimens 逐键（间距刻度保留原值） ──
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

// ── 7. OS4 / Miuix 视觉基线 ──
check('OS4 居中玻璃页头（Miuix 玻璃材质 + 全栏居中标题）', components.includes('居中玻璃页头') && components.includes('orbitHeaderGlass(source = glassSource, tint = colors.background.copy(alpha = 0.72f))') && components.includes('textAlign = androidx.compose.ui.text.style.TextAlign.Center'));
check('页头玻璃材质（Miuix textureBlur + 72% 底色压底）', components.includes('orbitHeaderGlass(source = glassSource, tint = colors.background.copy(alpha = 0.72f))'));
check('按钮 48/14/17sp', components.includes('fontSize = 17.sp') && components.includes('minHeight = OrbitDimens.touchTarget') && components.includes('cornerRadius = OrbitShapes.radiusMedium.dp'));
check('勾选框走 Miuix Checkbox', components.includes('Checkbox(') && components.includes('CheckboxDefaults.checkboxColors('));
check('开关走 Miuix Switch / SwitchPreference', components.includes('Switch(checked = checked, onCheckedChange = onCheckedChange') && components.includes('SwitchPreference('));
check('下拉偏好走 Miuix Glass 下拉', components.includes('GlassDropdownPreference(') && components.includes('OrbitGlassDropdownPreference('));
check('设置分组卡走 Miuix Card', components.includes('Card(') && components.includes('CardDefaults.defaultColors(MiuixTheme.colorScheme.surfaceContainer)'));
check('任务行 16sp/500、16/8 内边距、最小高 48', taskRow.includes('fontSize = 16.sp') && taskRow.includes('FontWeight.Medium') && taskRow.includes('padding(horizontal = 16.dp, vertical = 8.dp)') && taskRow.includes('heightIn(min = 48.dp)'));
check('卡片分段圆角 16 + surfaceContainer 填充（无描边）', cardSegment.includes('radius: Dp = 16.dp') && cardSegment.includes('val fill = colors.surface') && !cardSegment.includes('val outline = colors.outline'));
check('今日条 40 高 + surface 底 + 16/8 内边距', todayStrip.includes('.height(40.dp)') && todayStrip.includes('.background(colors.surface)') && todayStrip.includes('.padding(horizontal = 16.dp, vertical = 8.dp)'));
check('OS4 底栏走 Miuix GlassNavigationBar', homeShell.includes('GlassNavigationBar(') && homeShell.includes('GlassNavigationItem(') && homeShell.includes('72.dp * items.size + 16.dp'));
check('底部留白随手势区让位（无手势区 32 / 有手势区 16 + inset）', homeShell.includes('if (navInset == 0.dp) 32.dp else navInset + 16.dp'));
check('左右滑动切页（HorizontalPager + 弹簧 + 落定回写）', homeShell.includes('HorizontalPager(') && homeShell.includes('springAnimateToPage(') && homeShell.includes('settledPage'));
check('外观页主题预览卡（亮/暗双卡）', themeModeSelector.includes('OrbitThemeModeSelector(') && themeModeSelector.includes('listOf(ThemeMode.LIGHT, ThemeMode.DARK)'));
check('外观页主题色走种子色板 + 自定义取色', settingsScreens.includes('OrbitGlassDropdownPreference(') && settingsScreens.includes('OrbitSeedColors') && settingsScreens.includes('showColorPickerSheet('));

console.log(`[token-parity] 通过 ${total - failures}/${total}${failures ? `，失败 ${failures}` : ''}`);
if (failures === 0) console.log('TOKEN_PARITY_OK');
process.exit(failures === 0 ? 0 : 1);
