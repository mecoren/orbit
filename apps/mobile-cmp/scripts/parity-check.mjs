// 功能面对标检查（零依赖）：页面/模块/快捷视图/UI 依赖/版本四类硬约束
// 用法：node scripts/parity-check.mjs
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const appRoot = join(here, '..');
const repo = join(here, '..', '..', '..');
const read = (p) => readFileSync(join(appRoot, p), 'utf8');
let failures = 0;

function check(name, ok, detail = '') {
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail && !ok ? ` — ${detail}` : ''}`);
  if (!ok) failures++;
}

// 1. 页面文件齐全
const screens = {
  '今天': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TodayScreen.kt',
  '清单': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt',
  '日历': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt',
  '四象限': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt',
  '统计': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/StatsScreen.kt',
  '搜索/回收站': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt',
  '设置族': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt',
  '详情/项目': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt',
  '任务列表': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt',
  '看板/表格': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt',
  '保存筛选器': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt',
  '收件箱分诊': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TriageScreen.kt',
  '云同步/备份': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncBackupScreens.kt',
  '关于/更新日志/开源': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/AboutScreens.kt',
  '诊断/存储清理': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/OpsScreens.kt',
  '快速添加': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt',
  '规划今天/排程作息': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/PlanDaySheet.kt',
  '快速操作模型': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/QuickActions.kt',
  '加密全量备份': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/FullBackupService.kt',
  '小组件端口': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/platform/WidgetPlatform.kt',
};
for (const [name, path] of Object.entries(screens)) {
  check(`页面：${name}`, existsSync(join(appRoot, path)), path);
}

const infrastructure = {
  '加密': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/crypto/OrbitCrypto.kt',
  '农历': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/lunar/LunarCalendar.kt',
  '节假日': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/holiday/HolidayData.kt',
  '平台文件 IO': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/io/PlatformFileIO.kt',
  '提醒调度': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/platform/ReminderPlatform.kt',
  'WebDAV 同步': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/CloudSyncService.kt',
  '日排程算法': 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/DayPlanner.kt',
};
for (const [name, path] of Object.entries(infrastructure)) {
  check(`基础设施：${name}`, existsSync(join(appRoot, path)), path);
}

// 2. 8 个导航模块与 9 个快捷视图
const models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const modules = ['视图', '清单', '日历', '四象限', '统计', '搜索', '回收站', '设置'];
for (const m of modules) check(`导航模块：${m}`, models.includes(`"${m}"`));
const quickViews = ['我的一天', '今天', '计划内', '近7天', '全部任务', '未完成', '已完成', '收藏', '无日期'];
for (const q of quickViews) check(`快捷视图：${q}`, models.includes(`"${q}"`));

// 3. Flutter 侧模块池仍存在这些中文模块名（防止参照漂移）
const flutterNav = join(repo, 'apps/mobile-flutter/lib/modules/shell/nav_modules.dart');
if (existsSync(flutterNav)) {
  const flutter = readFileSync(flutterNav, 'utf8');
  for (const m of ['视图', '清单', '日历', '四象限', '统计', '搜索', '回收站', '设置']) {
    check(`Flutter 参照仍含模块：${m}`, flutter.includes(m));
  }
}

// 4. UI 依赖唯一性：只允许 Compose + Miuix 全家桶（禁止 Material3/shadcn/其他组件库/SaltUI）
const gradle = read('composeApp/build.gradle.kts');
const androidGradle = read('androidApp/build.gradle.kts');
const desktopGradle = read('desktopApp/build.gradle.kts');
const catalog = read('gradle/libs.versions.toml');
const forbidden = ['compose.material3', 'org.jetbrains.compose.material3', 'shadcn', 'flutter', 'moriafly', 'salt-ui'];
for (const f of forbidden) {
  check(`无禁用 UI 依赖：${f}`, !gradle.includes(f) && !catalog.includes(f), '只允许 Compose + Miuix');
}
check('Miuix 依赖存在', catalog.includes('top.yukonga.miuix.kmp'));
check('Miuix 原生模糊模块存在', catalog.includes('top.yukonga.miuix.kmp:miuix-blur') && gradle.includes('libs.miuix.blur'));
check(
  'Miuix OS4 玻璃/偏好模块存在',
  ['miuix-glass', 'miuix-preference', 'miuix-material', 'miuix-icons-symbol'].every((m) => catalog.includes(`top.yukonga.miuix.kmp:${m}`)) &&
    ['libs.miuix.glass', 'libs.miuix.preference', 'libs.miuix.material', 'libs.miuix.icons.symbol'].every((m) => gradle.includes(m)),
);
check(
  'Miuix 原生导航模块存在（第四十轮：NavDisplay 转场/预测返回/侧滑返回/卡片展开）',
  catalog.includes('top.yukonga.miuix.kmp:miuix-nav') && gradle.includes('libs.miuix.nav'),
);
const themeSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitTheme.kt');
check(
  '主题层走 Miuix ThemeController + Orbit 语义 token 派生',
  themeSource.includes('ThemeController(') &&
    themeSource.includes('MiuixThemeHost(controller = controller)') &&
    themeSource.includes('fun orbitColorsFrom(') &&
    themeSource.includes('OrbitSeedColors'),
);
const uiSources = [gradle, catalog, read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitGlass.kt'), read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt')].join(String.fromCharCode(10));
const orbitComponentsSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
check(
  '按压指示走 Miuix LocalIndication，玻璃走 Miuix miuix-blur（无 Haze 直用）',
  orbitComponentsSource.includes('LocalIndication.current') &&
    !/dev\.chrisbanes\.haze|GlassEffect/.test(uiSources),
);
check('Google Play 依赖上报关闭', androidGradle.includes('includeInApk = false') && androidGradle.includes('includeInBundle = false'));
check('KMP 库使用 AGP 9 android DSL', gradle.includes('    android {') && !gradle.includes('com.android.application'));
check('Android 应用壳独立', existsSync(join(appRoot, 'androidApp/build.gradle.kts')));
check('桌面壳独立', existsSync(join(appRoot, 'desktopApp/build.gradle.kts')));
const manifest = read('androidApp/src/main/AndroidManifest.xml');
check('Android 通知/网络/开机权限', manifest.includes('POST_NOTIFICATIONS') && manifest.includes('INTERNET') && manifest.includes('RECEIVE_BOOT_COMPLETED'));
check('提醒接收器注册', manifest.includes('ReminderReceiver') && manifest.includes('BootReceiver'));
check('小组件/磁贴注册', manifest.includes('OrbitWidgetProvider') && manifest.includes('OrbitTileService') && manifest.includes('OrbitWidgetToggleReceiver'));
// 本地优先/端到端加密口径：应用数据不得进系统云备份或换机迁移。
check('Android 系统备份关闭', manifest.includes('android:allowBackup="false"'));
check('dataExtractionRules 已声明', manifest.includes('android:dataExtractionRules="@xml/data_extraction_rules"'));
check('备份全量排除规则', existsSync(join(appRoot, 'androidApp/src/main/res/xml/data_extraction_rules.xml')) && read('androidApp/src/main/res/xml/data_extraction_rules.xml').includes('<exclude domain="root" path="." />'));
check('应用内更新安装权限', manifest.includes('REQUEST_INSTALL_PACKAGES'));
check('更新 FileProvider 注册', manifest.includes('androidx.core.content.FileProvider') && manifest.includes('${applicationId}.fileprovider'));
check('更新缓存白名单', existsSync(join(appRoot, 'androidApp/src/main/res/xml/file_paths.xml')) && read('androidApp/src/main/res/xml/file_paths.xml').includes('cache-path'));
check('Compose 依赖存在', catalog.includes('org.jetbrains.compose'));

// 同步口令会话 / 加密全量备份 / 项目默认视图档（第五轮硬约束；第二十五轮备份页 1:1 拆分）
const syncScreens = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncBackupScreens.kt');
for (const label of ['同步密码（端到端加密）', '同步历史']) {
  check(`同步/备份入口：${label}`, syncScreens.includes(label));
}
const backupScreens = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/BackupScreen.kt');
for (const label of [
  '备份是端到端加密的全量数据包（.orfullsync，OFS2 v2 容器',
  '导出本地备份',
  '备份到云端',
  '从本地文件恢复',
  '从云端副本恢复',
  '自动备份',
  '写入本机备份目录',
  '上传云端副本',
  '仅保留最新一份',
  '本机备份文件',
  '从备份恢复全部数据',
  '最后确认：立即覆盖恢复',
  '版本不一致仍要恢复',
  '仍然恢复',
]) {
  check(`备份与恢复入口：${label}`, backupScreens.includes(label));
}
check(
  '备份恢复三段 5s 冷静期',
  (backupScreens.match(/holdSeconds = 5/g) ?? []).length >= 2 &&
    backupScreens.includes('mutableStateOf(5)') &&
    backupScreens.includes('delay(1000)'),
);
const fullBackupSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/FullBackupService.kt');
const backupRepoSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
check(
  '备份元数据与预览（来源设备/schema/统计/抽样）',
  fullBackupSource.includes('val deviceId: String = ""') &&
    fullBackupSource.includes('CURRENT_SCHEMA_VERSION') &&
    fullBackupSource.includes('val schemaMismatch') &&
    fullBackupSource.includes('val alive: Int') &&
    fullBackupSource.includes('val sampleTasks: List<BackupSampleTask>'),
);
check(
  '恢复保留本机身份与同步凭据',
  backupRepoSource.includes('syncCrypto = previous.settings.syncCrypto') &&
    backupRepoSource.includes('deviceId = previous.settings.deviceId'),
);
check('备份预设备忘关闭且目标双开', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('val scheduleMinute: Int? = null'));
check('备份静态与回归用例', existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round25BackupUiTest.kt')));
const repoSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
check('同步口令只存校验器', repoSource.includes('OrbitCrypto.sha256(key).b64()') && repoSource.includes('fun requireSyncKey') && !repoSource.includes('val syncPassword: String = ""'));
check('项目默认视图档', repoSource.includes('fun projectViewMode') && repoSource.includes('fun setProjectViewMode'));
const projectEdit = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt');
check(
  '项目编辑含四张视图预览卡与页头菜单',
  projectEdit.includes('ProjectViewTypeCard') &&
    projectEdit.includes('ProjectViewPreview') &&
    projectEdit.includes('视图类型') &&
    projectEdit.includes('项目操作'),
);
const settingsScreenSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
check('设置含桌面小组件卡', settingsScreenSource.includes('桌面小组件') && settingsScreenSource.includes('刷新小组件'));
check('关于页含检查更新', settingsScreenSource.includes('检查更新') && existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/UpdateService.kt')));

// 规划今天 / 排程作息（第八轮硬约束，F3 / ADR 0013）
const planSheet = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/PlanDaySheet.kt');
for (const label of ['规划今天', '排程作息', '应用到', '已逾期', '未排入', '保存作息']) {
  check(`日排程 UI：${label}`, planSheet.includes(label));
}
check('日排程纯函数与容量', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/DayPlanner.kt').includes('fun planDaySlots') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/DayPlanner.kt').includes('fun dayPlanCapacityMinutes'));
check('日排程预览/应用/撤销', repoSource.includes('fun dayPlanPreview') && repoSource.includes('fun applyDayPlan') && repoSource.includes('fun undoDayPlan'));
check('作息偏好本机持久化', repoSource.includes('fun dayPlanPrefs') && repoSource.includes('fun setDayPlanPrefs'));
check('开始时刻字段', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('val startTime: Int?'));
const todayScreen = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TodayScreen.kt');
const taskListScreen = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
check('规划今天入口（今天/列表）', taskListScreen.includes('"规划今天"'));
check('日排程单测', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/DayPlannerTest.kt')));

// 导入预设（第八轮补充，对齐 Flutter 设置页导入卡）
const csvImport = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/CsvImport.kt');
for (const label of ['Orbit 导出格式', 'Todoist 模板', 'TickTick 模板', 'ICS 日历']) {
  check(`导入预设：${label}`, csvImport.includes(label));
}
check('导入映射/预览入口', csvImport.includes('fun mapCsvRows') && csvImport.includes('fun previewCsvImport'));
check('导入执行落库', repoSource.includes('fun importCsvPreset'));
const importCard = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsDataCards.kt');
check('导入卡含预设选择与预览', importCard.includes('CsvImportPreset.ORBIT') && importCard.includes('选择文件并预览导入'));
check('预览弹层', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/CsvImportSheet.kt')));
check('ICS 优先级导出表', repoSource.includes('6 - task.priority') && repoSource.includes('DTSTART;VALUE=DATE') && repoSource.includes('CATEGORIES:'));
check('导入单测', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/CsvImportTest.kt')));

// 第九轮：数据安全 / 导入任务 / 提醒 / 重复 / 关联 / 分组 / 统计 / Markdown
const repositorySource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
check('损坏隔离与备份回退', repositorySource.includes('readBackup') && repositorySource.includes('quarantine') && repositorySource.includes('loadError'));
check('原子写存储契约', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitStorage.kt').includes('原子落盘'));
check('导入后台任务', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ImportJob.kt')) && repositorySource.includes('fun importCsvRowsIncremental'));
check('导入进度/取消用例', read('composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/CsvImportTest.kt').includes('incrementalImportKeepsCommittedBatchesOnCancel'));
check('持续提醒编辑', repositorySource.includes('fun updateReminder') && repositorySource.includes('fun setReminderConstant') && existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/ReminderTest.kt')));
check('重复规则引擎', repositorySource.includes('RepeatEnd.AFTER_COUNT') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/RepeatLogic.kt').includes('fun repeatLabel') && existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/RepeatEditorSheet.kt')));
check('重复规则用例', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/RepeatEngineTest.kt')));
check('任务关联模型与仓库', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('data class TaskRelation') && repositorySource.includes('fun addRelation') && repositorySource.includes('fun relationsOf'));
check('任务关联 UI 与用例', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/RelationPickerSheet.kt')) && existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/RelationTest.kt')));
check('计划内四桶与完成日分组', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskGrouping.kt').includes('fun groupPlanned') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskGrouping.kt').includes('fun groupDoneByDay') && existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/TaskGroupingTest.kt')));
check('统计补项用例', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/StatsCalcTest.kt')) && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/StatsCalc.kt').includes('bestStreak'));
check('描述 Markdown', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMarkdown.kt')) && existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/MarkdownTest.kt')));
check('列表显示偏好', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('val showDetail') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt').includes('显示详细'));
const manifestXml = read('androidApp/src/main/AndroidManifest.xml');
for (const token of ['VIBRATE', 'MY_PACKAGE_REPLACED', 'QUICKBOOT_POWERON', 'android:launchMode="singleTop"', 'adjustResize', 'application/vnd.android.package-archive']) {
  check(`Manifest：${token}`, manifestXml.includes(token));
}
check('第九轮实施计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-14-round9.md')));

// 第十四/二十二轮：Miuix OS4 玻璃（miuix-blur + miuix-glass）+ 壳层几何 + 居中页头
const glassSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitGlass.kt');
check('Miuix 原生玻璃底座', glassSource.includes('textureBlur') && glassSource.includes('LayerBackdrop') && glassSource.includes('LocalOrbitGlassSource') && glassSource.includes('orbitBottomNavClearance'));
const homeShellSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
check('主壳接线玻璃采样源', homeShellSource.includes('rememberOrbitGlassSource') && homeShellSource.includes('layerBackdrop(glassSource)') && homeShellSource.includes('GlassNavigationBar'));
check(
  '底栏默认 Miuix OS4 玻璃（可选悬浮 FloatingNavigationBar / 经典 NavigationBar 均为 Miuix 原语）',
  homeShellSource.includes('GlassNavigationBar') &&
    homeShellSource.includes('top.yukonga.miuix.kmp.basic.FloatingNavigationBar') &&
    homeShellSource.includes('top.yukonga.miuix.kmp.basic.NavigationBar'),
);
const orbitDimensSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitTheme.kt');
for (const token of ['bottomNavHeight = 54.dp', 'bottomNavSideGap = 16.dp', 'bottomNavTopGap = 8.dp', 'bottomNavBottomGap = 12.dp', 'bottomNavMaxWidth = 520.dp']) {
  check(`底栏几何：${token}`, orbitDimensSource.includes(token));
}
check('玻璃 FAB', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitOverlay.kt').includes('OrbitGlassPanel('));
check('带壳页面滚动尾部净空', taskListScreen.includes('orbitBottomNavClearance') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt').includes('orbitBottomNavClearance'));
check('OS4 居中玻璃页头（MiuixHeader 形态）', orbitComponentsSource.includes('居中玻璃页头') && orbitComponentsSource.includes('orbitHeaderGlass(source = glassSource') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt').includes('os4 = true'));
check('底部弹层走 Miuix GlassBottomSheet（MiuixBottomSheet 形态）', orbitComponentsSource.includes('GlassBottomSheet(') && orbitComponentsSource.includes('onDismissFinished'));
check('底栏「更多」走 Miuix 下拉菜单', homeShellSource.includes('OverlayListPopup(') && homeShellSource.includes('ListPopupColumn') && homeShellSource.includes('DropdownImpl(') && !homeShellSource.includes('showMoreSheet'));
check('今天页头视图菜单标题', taskListScreen.includes('openViewMenu') && taskListScreen.includes('OrbitIconName.chevronDown') && todayScreen.includes('showViewMenu = true'));
check('玻璃回归用例', existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitGlassTest.kt')) && read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitGlassTest.kt').includes('miuixBlurGlassSamplesContentBehindBar'));
check('第十四轮计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-15-round14.md')));

// 第十五轮：Miuix 原生组件（卡片任务行 + 侧栏列表 + OS4 底栏）
check('勾选框走 Miuix Checkbox', orbitComponentsSource.includes('fun OrbitCheckbox') && orbitComponentsSource.includes('Checkbox(') && orbitComponentsSource.includes('CheckboxDefaults.checkboxColors('));
check('按钮几何 48/14/17sp', orbitComponentsSource.includes('fontSize = 17.sp') && orbitComponentsSource.includes('cornerRadius = OrbitShapes.radiusMedium.dp') && orbitComponentsSource.includes('minHeight = OrbitDimens.touchTarget'));
check(
  '设置分组卡走 Miuix Card + 按压指示走 LocalIndication',
  orbitComponentsSource.includes('Card(') &&
    orbitComponentsSource.includes('CardDefaults.defaultColors(MiuixTheme.colorScheme.surfaceContainer)') &&
    orbitComponentsSource.includes('LocalIndication.current') &&
    orbitComponentsSource.includes('fun Modifier.orbitClickable'),
);
check(
  '开关使用 Miuix Switch / SwitchPreference',
  orbitComponentsSource.includes('fun OrbitSwitch') &&
    orbitComponentsSource.includes('Switch(checked = checked, onCheckedChange = onCheckedChange') &&
    orbitComponentsSource.includes('SwitchPreference('),
);
check('页头玻璃材质（Miuix textureBlur + 72% 底色压底）', orbitComponentsSource.includes('orbitHeaderGlass(source = glassSource, tint = colors.background.copy(alpha = 0.72f))'));
check('底栏为 Miuix GlassNavigationBar（OS4）', orbitDimensSource.includes('val navIndicator: Color') && homeShellSource.includes('GlassNavigationBar(') && homeShellSource.includes('GlassNavigationItem('));
const cardSegmentSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCardSegment.kt');
check('卡片分段原语', cardSegmentSource.includes('enum class OrbitCardEdge') && cardSegmentSource.includes('fun OrbitCardSegment') && cardSegmentSource.includes('OrbitCardEdge.SINGLE'));
const taskRowSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt');
check('任务行卡片化 + 右列开关/日期', taskRowSource.includes('OrbitCardSegment(') && taskRowSource.includes('dueShortText') && taskRowSource.includes('onToggleFavorite') && taskRowSource.includes('onToggleMyDay') && taskRowSource.includes('FlowRow'));
check('今天页逾期卡头/今天分隔/分段', taskListScreen.includes('TaskOverdueHead') && taskListScreen.includes('TaskRestDivider') && taskListScreen.includes('OrbitCardEdge.of'));
check('列表页卡片分段', taskListScreen.includes('OrbitCardEdge.of(index, shownTasks.size)') && taskListScreen.includes('start = 12.dp'));
const sidebarSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
check('侧栏快捷行/功能行对齐 Flutter', sidebarSource.includes('SidebarCountBadge') && sidebarSource.includes('SidebarFeatureRow') && sidebarSource.includes('OrbitCardEdge.of(index, quickViews.size)'));
check('快捷视图标签/图标对齐', read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('NEXT_7_DAYS("近7天", OrbitIconName.calendarRange)'));
check('任务行回归用例', existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitTaskRowTest.kt')));

// 第二十二轮：设置主页数据导出（明文）/ 数据库维护 / 导入文件（迁移）1:1
const settingsDataCards = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsDataCards.kt');
check('设置数据导出卡（明文）', settingsDataCards.includes('fun SettingsPlaintextExportCard') && ['数据导出（明文）', '导出 JSON', '导出 CSV', '导出日历（ICS）', '导出明文数据', '排除已删除条目'].every((t) => settingsDataCards.includes(t)));
check('设置数据库维护卡', settingsDataCards.includes('fun SettingsMaintenanceCard') && ['数据库维护', '立即维护', '快照已重写'].every((t) => settingsDataCards.includes(t)) && repoSource.includes('fun maintainStorage') && repoSource.includes('data class StorageMaintenanceResult'));
check('设置导入迁移卡', settingsDataCards.includes('fun SettingsImportCard') && ['导入文件（迁移）', '选择文件并预览导入', 'CsvImportPreviewSheet'].every((t) => settingsDataCards.includes(t)));
const settingsOrder = ['SettingsPlaintextExportCard', 'SettingsMaintenanceCard', 'SettingsImportCard', 'about-group'].map((t) => settingsScreenSource.indexOf(t));
check('设置三卡接入且位于关于卡之前', settingsOrder.every((i) => i >= 0) && settingsOrder.every((v, i, arr) => i === 0 || v > arr[i - 1]));
check('存储维护单测', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/MaintenanceTest.kt')) && existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/SettingsDataCardsTest.kt')));
check('第二十二轮计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-17-round22.md')));

// 第二十三轮：设置子页逐屏 1:1 + 弹层层栈 + 调试测试数据页
const r23HolidayService = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/HolidayService.kt');
const r23Overlay = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitOverlay.kt');
const r23Sheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r23Screens = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/Screens.kt');
const r23About = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/AboutScreens.kt');
const r23Ops = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/OpsScreens.kt');
const r23Conflicts = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncConflictsScreen.kt');
const r23TestData = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TestDataScreen.kt');
const r23PlatformInfo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/platform/PlatformInfo.kt');
check('外观页主题预览 + 下拉偏好', ['OrbitThemeModeSelector', 'OrbitGlassDropdownPreference', '主题模式', '亮暗随系统或手动指定', '全文文本缩放档位', '标题与正文的笔画粗细', '强调色与整套表面配色', '自定义…', 'OrbitSeedColors'].every((t) => settingsScreenSource.includes(t)));
check('标签/模板管理分组卡与行内操作', ['fun LabelManagerScreen', 'fun LabelRow', '更换颜色', '新建标签', 'fun TemplateManagerScreen', 'fun TemplateRow', '不预填'].every((t) => settingsScreenSource.includes(t)));
check('节假日缓存独立页与更新范围修复', r23Screens.includes('data object HolidayCache') && settingsScreenSource.includes('fun HolidayCacheScreen') && r23HolidayService.includes('fun holidayUpdateScopeYears') && ['缓存概览', '立即更新', '按年份范围获取', '更新该年', '每月自动更新'].every((t) => settingsScreenSource.includes(t)));
check('通知历史分组与下拉偏好', ['提醒设置', '历史记录', 'OrbitGlassDropdownPreference(', 'formatMonthDayTime'].every((t) => settingsScreenSource.includes(t)));
check('弹层层栈（嵌套选择器保草稿）', r23Overlay.includes('class OrbitOverlayState') && r23Overlay.includes('layerEntries') && r23Overlay.includes('fun clear()'));
check('确认弹层冷静期 holdSeconds', orbitComponentsSource.includes('holdSeconds') && r23Sheets.includes('holdSeconds'));
check('测试数据页（仅 debug）', r23TestData.includes('fun TestDataScreen') && ['生成规模', '一键生成', '清除示例', '生成示例数据（第 1 步 / 共 2 步）'].every((t) => r23TestData.includes(t)) && repoSource.includes('fun devSeedDemoData') && repoSource.includes('fun devSeedClear') && r23PlatformInfo.includes('expect fun isDebugBuild'));
check('关于/日志/开源版式', ['ChangelogCategoryBadge', 'OrbitCardSegment', '筛选与排序', '基础信息'].every((t) => r23About.includes(t)) && ['查看历史版本', '查看开源组件', '查看开源许可'].every((t) => settingsScreenSource.includes(t)));
check('诊断/存储/冲突版式', ['采样场景', 'OrbitGlassDropdownPreference('].every((t) => r23Ops.includes(t)) && r23Conflicts.includes('查看差异') && r23Conflicts.includes('载荷损坏'));
check('设置子页回归用例', existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/SettingsSubpagesParityTest.kt')) && existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/DevSeedAndHolidayTest.kt')));
check('第二十三轮计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-17-round23.md')));

// 第二十四轮：三路审计差距清零 + 发版门禁对齐
const r24QuickParse = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/QuickParse.kt');
const r24Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r24TaskQuery = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskQuery.kt');
const r24Sheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r24Today = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TodayScreen.kt');
const r24Calendar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt');
const r24Trash = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r24Detail = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt');
const r24Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/StatsScreen.kt');
const r24TestDir = 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp';
const r24UiTestDir = 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp';
check('第二十四轮：NLP 共享向量与默认值对齐', r24QuickParse.includes('repeatMode') && r24QuickParse.includes('nowMinutes') && existsSync(join(appRoot, `${r24UiTestDir}/QuickParseVectorsTest.kt`)) && existsSync(join(appRoot, `${r24TestDir}/Round24LogicTest.kt`)) && existsSync(join(appRoot, `${r24UiTestDir}/Round24ParityTest.kt`)));
check('第二十四轮：保存筛选器新条件', r24Models.includes('val priorityMin: Int = 0') && r24Models.includes('val dueOverdue: Boolean = false') && r24Models.includes('val hasOpenSubtask: Boolean? = null') && r24TaskQuery.includes('savedConditionsFromList') && existsSync(join(appRoot, `${r24TestDir}/SavedFilterConditionsTest.kt`)));
check('第二十四轮：提醒预设/改期/视图与日历偏好', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ReminderPresets.kt')) && existsSync(join(appRoot, `${r24TestDir}/ReminderPresetsTest.kt`)) && existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/RescheduleDue.kt')) && r24Models.includes('todayQuickView') && r24Models.includes('calendarDayCompact'));
check('第二十四轮：菜单/今天九视图/日历样式/垃圾箱冷静期', r24Sheets.includes('onEnterSelection') && r24Sheets.includes('添加评论') && taskListScreen.includes('QuickView.entries') && r24Calendar.includes('切换为时间线样式') && r24Trash.includes('holdSeconds = 3') && r24Trash.includes('再次确认：清空回收站') && r24Detail.includes('showDurationPicker'));
check('第二十四轮：统计空态与主 CI 门禁', r24Stats.includes('星期分布（已完成）') && r24Stats.includes('暂无统计数据') && readFileSync(join(repo, '.github/workflows/ci.yml'), 'utf8').includes('mobile-cmp:') && readFileSync(join(repo, '.github/workflows/mobile-cmp-release.yml'), 'utf8').includes('SHA256SUMS.cmp-unix-${RUNNER_OS}'));
check('第二十四轮计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-17-round24.md')));

check('Flutter token 逐值对拍门禁存在（scripts/token-parity.mjs）', existsSync(join(appRoot, 'scripts/token-parity.mjs')));

// 第二十七轮：Flutter↔CMP 交互/数据语义对齐（审计差距关闭项）
const r27Date = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/time/OrbitDate.kt');
const r27OrbitSheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r27Calendar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt');
const r27Trash = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r27Detail = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt');
const r27Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
const r27QuickAdd = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt');
const r27App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
const r27Conflicts = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncConflictsScreen.kt');
const r27Sidebar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const r27Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r27TaskQuery = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskQuery.kt');
const r27TaskList = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
check('「下周」= 下周一（nextMonday 统一）', r27Date.includes('fun LocalDate.nextMonday()') && r27OrbitSheets.includes('today.nextMonday()') && r27Calendar.includes('nextMonday().epochDay()'));
check('回收站过期态「即将清除」危险色', r27Trash.includes('"即将清除"') && r27Trash.includes('if (expired) colors.destructive else colors.secondaryText'));
check('项目 10 色预设 + 无颜色 + 编辑页色板', r27Settings.includes('val ProjectPaletteHexes = listOf(') && r27Settings.includes('includeNoColor: Boolean = false') && r27Detail.includes('palette = ProjectPaletteHexes') && r27Detail.includes('includeNoColor = true'));
check('侧栏新建项目输入即建 + 轮换预设色', r27Sidebar.includes('showTextInputSheet(overlay, "新建项目"') && r27Sidebar.includes('ProjectPaletteHexes') && r27Sidebar.includes('createProject(title, color)'));
check('项目回顾展示纯函数与行元信息对齐', existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ReviewFormat.kt')) && r27Detail.includes('ReviewFormat.rowMeta(') && r27Detail.includes('ReviewFormat.overdueLabel(') && r27Detail.includes('ReviewFormat.presets'));
check('项目列表聚合全部子孙任务', r27TaskQuery.includes('val scope = if (projectIds.isNotEmpty())') && r27TaskQuery.includes('if (task.projectId == null || task.projectId !in scope) return false') && r27TaskList.includes('descendantProjectIds(state.repo.projects, root)'));
check('列表默认档位对齐 Flutter（manual / project）', r27Models.includes('val sortKey: SortKey = SortKey.MANUAL') && r27Models.includes('val kanbanGroupBy: String = "PROJECT"') && r27TaskList.includes('getOrDefault(BoardGroupBy.PROJECT)'));
check('快速添加「更多」固定设置入口', r27QuickAdd.includes('onSettings: () -> Unit') && r27QuickAdd.includes('Screen.QuickActions') && r27QuickAdd.includes('title = "设置"'));
check('节假日自动更新调度（启动检查/30 天节流）', r27App.includes('holidayAutoEnabled') && r27App.includes('holidayUpdateScopeYears') && r27App.includes('holidayLastUpdateMs'));
check('同步冲突差异覆盖任务扩展字段与标签/模板/筛选器', r27Conflicts.includes('"label" ->') && r27Conflicts.includes('"template" ->') && r27Conflicts.includes('"saved_filter" ->') && r27Conflicts.includes('DiffLine("所属项目"'));
check('第二十七轮回归用例', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round27LogicTest.kt')) && existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round27ListUiTest.kt')));

// 第二十七轮第二批：今天页签统一 TaskListScreen + 标准列表（逾期置顶/其余任务/已完成折叠卡）+ 筛选弹层 + 完整表单
const r27Today = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TodayScreen.kt');
check('今天页签统一 TaskListScreen（标题即视图菜单）',
    r27Today.includes('TaskListScreen(') && r27Today.includes('todayTab = true') && r27Today.includes('showViewMenu = true'));
check('标准列表逾期置顶 + 其余任务分隔行 + 已完成折叠卡',
    r27TaskList.includes('TaskOverdueHead(') && r27TaskList.includes('TaskRestDivider(') &&
    r27TaskList.includes('DoneCardHeader(') && r27TaskList.includes('DoneCardMore(') &&
    r27TaskList.includes('"查看全部 $total 条已完成"') && r27TaskList.includes('"其余任务"') &&
    r27TaskList.includes('doneSectionOpen'));
check('列表筛选收敛到 ⋮ 弹层（状态多选/未完成快捷/优先级 0–5/标签/清除全部）',
    r27TaskList.includes('fun showFilterSheet(') && r27TaskList.includes('showFilterSheet(state, overlay, options, onChange)') &&
    r27TaskList.includes('"清除全部筛选"') && r27TaskList.includes('"未完成"') && r27TaskList.includes('(0..5).forEach { level ->') &&
    !r27TaskList.includes('private fun FilterChips('));
const r27Nav = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitAppState.kt');
check('跨模块返回历史（栈底回上一操作模块并保留其栈）',
    r27Nav.includes('moduleHistory') && r27Nav.includes('hasModuleHistory') && r27Nav.includes('while (moduleHistory.isNotEmpty())') && r27App.includes('state.hasModuleHistory'));
check('完整表单：NLP 预览 + 截止快捷胶囊 + 完整重复编辑器',
    r27QuickAdd.includes('已识别') && r27QuickAdd.includes('QuickParse.parse(') &&
    r27QuickAdd.includes('showRepeatEditor(') && r27QuickAdd.includes('nextMondayDay') &&
    r27QuickAdd.includes('repeatEndType') && r27QuickAdd.includes('repeatNthWeek'));

// 第二十七轮第三批：详情/日历/筛选/拖拽/同步历史/性能热路径与发版加固
const r27Sync = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncBackupScreens.kt');
const r27Update = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/UpdateService.kt');
const r27Backup = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/BackupScreen.kt');
const r27Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/StatsCalc.kt');
const r27Search = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r27Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
check('详情页行内子任务（进度条/加子级/提顶层/转独立/删除）与行内评论输入',
    r27Detail.includes('fun DetailSubtasksCard') && r27Detail.includes('LinearProgressIndicator(') &&
    r27Detail.includes('"添加子级"') && r27Detail.includes('"提到顶层"') && r27Detail.includes('"转为独立任务"') &&
    r27Detail.includes('fun DetailCommentsCard') && r27Detail.includes('formatRelativeTime(comment.createdAt)') && r27Detail.includes('"输入评论..."'));
check('日历：月历上滑收周条 + 时间轴比例块/车道 + 选中日农历副标',
    r27Calendar.includes('monthCollapsed') && r27Calendar.includes('if (monthCollapsed) {') &&
    r27Calendar.includes('TIMELINE_HOUR_HEIGHT') && r27Calendar.includes('fun TimelineDayView') &&
    r27Calendar.includes('LunarCalendar.label(date)'));
check('保存筛选器提醒/附件三态',
    r27Models.includes('val hasReminder: Boolean? = null') && r27Models.includes('val hasAttachment: Boolean? = null') &&
    r27TaskQuery.includes('c.hasReminder?.let { want ->') && r27TaskQuery.includes('c.hasAttachment?.let { want ->') &&
    read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt').includes('fun TriStateFilterRow'));
check('编辑操作/功能模块：实时预览 + 拖拽把手排序 + 横滑换段',
    r27Settings.includes('fun ReorderHandle(') && r27Settings.includes('detectHorizontalDragGestures(') &&
    r27Settings.includes('previewList.forEach { id ->') && r27Settings.includes('底栏预览'));
check('同步历史类型筛选 + 单文件引擎同步账本诊断',
    r27Sync.includes('historyScope') && r27Sync.includes('完整同步') && r27Sync.includes('先拉后推') &&
    r27Sync.includes('同步账本') && r27Sync.includes('单文件加密快照引擎'));
check('性能热路径：备份后台化 / 缓存单遍 / 搜索后台 / 统计单遍 / 活动有界 / 图标缓存',
    r27Backup.includes('withContext(Dispatchers.Default)') && r27Backup.includes('exportLocal()') &&
    r27Repo.includes('cached.tasksSource === current.tasks') && r27Repo.includes('private var derivedIndexes') &&
    r27Repo.includes('MAX_TASK_ACTIVITIES') &&
    r27Search.includes('state.repo.search(debounced)') && r27Search.includes('state.repo.searchQuery(effective)') && r27Search.includes('var loading by remember') &&
    r27Stats.includes('单遍聚合') && read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/ui/OrbitIcon.kt').includes('iconPathCache'));
check('应用内更新：解析 apk/sha256 并在下载流中校验哈希',
    r27Update.includes('fun parseManifest(') && r27Update.includes('sha256') && r27Update.includes('apkName') &&
    read('composeApp/src/androidMain/kotlin/cn/wait/orbit/cmp/core/platform/UpdateInstallPlatform.android.kt').includes('更新包 SHA-256 校验失败'));

// 第二十八轮：批量双向派生/折叠与议程/项目编辑/分享直建与通知动作队列
const r28Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r28Batch = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/BatchActions.kt');
const r28TaskList = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
const r28Calendar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt');
const r28Manifest = read('androidApp/src/main/AndroidManifest.xml');
check('批量操作双向派生与快捷改期四档',
    r28Repo.includes('fun batchSetDone(') && r28Repo.includes('fun batchReschedule(') &&
    r28Batch.includes('fun toggleDoneTarget(') && r28Batch.includes('fun rescheduleDay(') &&
    r28Batch.includes('BatchReschedule.CLEAR') && r28TaskList.includes('SelectionActionBar(') && r28TaskList.includes('BatchReschedule.entries'));
check('计划内折叠持久化 + 行动画 + 议程自动定位今天',
    r28TaskList.includes('PlannedGroups.parse(') && r28TaskList.includes('plannedCollapsed = nextRaw') &&
    r28TaskList.includes('orbitItemMotion()') && r28TaskList.includes('DoneCardExpandedBody(') &&
    r28Calendar.includes('agendaScrollToken') && r28Calendar.includes('agendaListState.animateScrollToItem('));
const r28App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
const r28Share = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ReminderActionProcessor.kt');
check('分享文本直接 NLP 建任务 + 通知动作后台队列',
    r28Share.includes('object ShareIntake') && r28Share.includes('object ReminderActionProcessor') &&
    r28App.includes('ShareIntake.createTaskFromText(') && r28App.includes('ReminderActionProcessor.applyAll(') &&
    r28Manifest.includes('ReminderActionReceiver') &&
    read('composeApp/src/androidMain/kotlin/cn/wait/orbit/cmp/core/platform/ReminderPlatform.android.kt').includes('PendingIntent.getBroadcast('));
const r28TaskViews = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const r28Matrix = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt');
check('大列表窗口化增量加载（列表/表格/看板/四象限）',
    r28TaskList.includes('TASK_WINDOW_PAGE') && r28TaskList.includes('WindowLoadMore(') &&
    r28TaskList.includes('nextWindowLimit(') && r28TaskList.includes('windowedGroups') &&
    r28TaskViews.includes('BOARD_WINDOW_PAGE') && r28TaskViews.includes('visibleTasks') &&
    r28Matrix.includes('mutableStateMapOf<EisenhowerQuadrant, Int>()') && r28Matrix.includes('onLoadMore'));

// 6.6 第三十九轮：运行时引擎 / 宽屏工作区 / 结构化搜索与命令面板
const r39SearchQuery = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchQuery.kt');
const r39CommandPalette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r39PaletteUi = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r39Adaptive = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitAdaptive.kt');
const r39AppShortcuts = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/AppShortcuts.kt');
const r39HomeShell = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const r39Detail = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt');
check('第三十九轮：运行时索引/批量日志/投影缓存',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchIndex.kt').includes('internal class SearchIndex') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/StatsAccumulator.kt').includes('internal class StatsAccumulator') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/BoundedProjectionCache.kt').includes('internal class BoundedProjectionCache') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/IncrementalJournal.kt').includes('internal data class BatchDoneDelta') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt').includes('fun searchQuery(') &&
  existsSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json')));
check('第三十九轮：宽屏主从工作区与分栏 token',
  r39Adaptive.includes('enum class OrbitWindowClass') && r39Adaptive.includes('fun orbitDetailPaneWidth(') &&
  r39HomeShell.includes('private fun WideDetailPane(') && r39HomeShell.includes('SaveableStateProvider') &&
  r39HomeShell.includes('OrbitNavHost(') &&
  r39Detail.includes('embedded: Boolean = false') && r39Detail.includes('"关闭详情"'));
check('第三十九轮：结构化搜索查询与筛选 chip',
  r39SearchQuery.includes('data class SearchQuery(') && r39SearchQuery.includes('fun parse(raw: String)') &&
  r39SearchQuery.includes('fun withoutToken(') && r27Search.includes('parsed.tokens.forEach') &&
  r27Search.includes('OrbitChip(') && r27Search.includes('state.repo.searchQuery(effective)'));
check('第三十九轮：全局命令面板、模糊匹配与快捷键帮助',
  r39CommandPalette.includes('enum class CommandId') && r39CommandPalette.includes('fun fuzzyMatch(') &&
  r39CommandPalette.includes('fun search(query: String)') && r39PaletteUi.includes('fun showCommandPalette(') &&
  r39PaletteUi.includes('shortcutHelpOverlay') && r39AppShortcuts.includes('PALETTE') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt').includes('showCommandPalette(state, overlay)'));

// 4.40 第四十轮：Miuix 原生导航（NavDisplay/转场/预测返回/侧滑返回/卡片展开）
const r40NavStack = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitNavStack.kt');
const r40NavHost = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/OrbitNavHost.kt');
const r40HomeShell = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const r40TaskRow = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt');
check('第四十轮：Miuix NavDisplay 导航宿主与栈同步',
  r40NavStack.includes('data class OrbitNavKey') && r40NavStack.includes('fun syncOrbitNavBackStack(') &&
  r40NavHost.includes('NavDisplay(') && r40NavHost.includes('NavTransitions.MiuixDefault') &&
  r40NavHost.includes('NavTransitions.expansion(') && r40NavHost.includes('NavTransitions.None') &&
  r40NavHost.includes('syncOrbitNavBackStack(backStack, screens)') &&
  r40HomeShell.includes('OrbitNavHost(') && r40HomeShell.includes('WideDetailPane('));
check('第四十轮：预测返回/侧滑返回/卡片展开来源与 Manifest',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt').includes('pageBackOwnedByNav') &&
  manifest.includes('android:enableOnBackInvokedCallback="true"') &&
  r40TaskRow.includes('navTransitionSource(') && r40TaskRow.includes('orbitNavKeyOf(Screen.Detail(task.id), navDepth + 1)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/platform/PlatformInfo.kt').includes('expect fun orbitNavExpansionSupported()') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round40NavStackTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round40NavigationUiTest.kt')));

// 4.41 第四十轮阶段二：应用内更新双通道（稳定/预览）+ 滚动预发布 + 回滚扩展
const r40UpdateService = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/UpdateService.kt');
const r40Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
const r40BetaWorkflow = readFileSync(join(repo, '.github/workflows/mobile-cmp-beta.yml'), 'utf8');
const r40BetaScript = read('scripts/beta-version.mjs');
const r40Rollback = read('scripts/release-rollback.mjs');
check('第四十轮：应用内更新双通道（稳定/预览）与 SemVer/versionCode 比较',
  r40UpdateService.includes('enum class UpdateChannel') && r40UpdateService.includes('BETA_MANIFEST_URL') &&
  r40UpdateService.includes('latest-cmp-beta.json') && r40UpdateService.includes('fun compareVersions(') &&
  r40UpdateService.includes('fun isNewerVersion(') && r40UpdateService.includes('version_code') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('val updateChannel: String = "STABLE"') &&
  r40Settings.includes('更新通道') && r40Settings.includes('checkLatest(updateChannel)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round40UpdateChannelUiTest.kt')));
check('第四十轮：预览通道滚动工作流、版本脚本与回滚扩展',
  r40BetaWorkflow.includes('mobile-cmp-beta') && r40BetaWorkflow.includes('cmp-beta') &&
  r40BetaWorkflow.includes('beta-version.mjs --apply --run') && r40BetaWorkflow.includes('BETA_RELEASE_OK') &&
  r40BetaScript.includes('BETA_VERSION_SELF_TEST_OK') && r40BetaScript.includes('nextBetaVersion(') &&
  r40Rollback.includes('betaChannel') && r40Rollback.includes('latest-cmp-beta.json') &&
  read('docs/RELEASE.md').includes('### 4.4'));

// 4.42 第四十一轮：运行时引擎 3.0 / 撤销重做中心 / UI 表现力 2.0 / 快速捕获 2.0
const r41SearchIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchIndex.kt');
const r41EditHistory = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/EditHistory.kt');
const r41State = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitAppState.kt');
const r41Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r41Swipe = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SwipePhysics.kt');
const r41Heatmap = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/HeatmapGeometry.kt');
const r41QuickParse = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/QuickParse.kt');
const r41QuickAdd = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt');
check('第四十一轮：运行时引擎 3.0（结构变更增量索引）与记分板门禁',
  r41SearchIndex.includes('structural: Boolean') && r41SearchIndex.includes('buildBuckets(next)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt').includes('withOverlay(') &&
  readFileSync(join(repo, 'perf-metrics/cmp-scorecard.mjs'), 'utf8').includes('structural') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round41RuntimeTest.kt')));
check('第四十一轮：多步撤销重做中心与快捷键',
  r41EditHistory.includes('class EditHistory') && r41State.includes('fun recordUndoable(') &&
  r41State.includes('fun undo(): Boolean') && r41State.includes('fun redo(): Boolean') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/AppShortcuts.kt').includes('UNDO') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round41UndoHistoryTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round41UndoHistoryUiTest.kt')));
check('第四十一轮：UI 表现力 2.0（手势物理/热力图擦洗/纯黑高对比）',
  r41Swipe.includes('object SwipePhysics') && r41Heatmap.includes('object HeatmapGeometry') &&
  r41Models.includes('val oledBlack: Boolean = false') && r41Models.includes('val highContrast: Boolean = false') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round41ExpressionTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round41ExpressionUiTest.kt')));
check('第四十一轮：快速捕获 2.0（解析扩展/字段锁定/预览）',
  r41QuickParse.includes('enum class QuickField') && r41QuickParse.includes('val reminderLeadMinutes') &&
  r41QuickParse.includes('val repeatMonthMode') && r41QuickParse.includes('val repeatNthWeek') &&
  r41QuickParse.includes('nextNthWeekdayAnchor(') && r41QuickAdd.includes('清除解析结果') &&
  r41QuickAdd.includes('dueManual') && r41QuickAdd.includes('previewItems') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round41QuickParseTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round41QuickCaptureUiTest.kt')));

// 4.43 第四十二轮：参考 c001apk / Melox 的交互升级（转场来源键 / 按压高光 / 设置搜索）
check('第四十二轮：共享元素展开来源键与行底色容器',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitNavStack.kt').includes('fun orbitExpansionSourceKey(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt').includes('sourceKey = orbitExpansionSourceKey(task.id)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt').includes('containerColor = rowSurfaceColor'));
check('第四十二轮：按压高光（Melox InteractiveHighlight 思路）',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/PressHighlight.kt').includes('object PressHighlight') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMotionPrimitives.kt').includes('fun Modifier.orbitPressHighlight(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt').includes('orbitPressHighlight(interaction, shape)'));
check('第四十二轮：设置项搜索索引与设置页搜索框',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/SettingsSearch.kt').includes('object SettingsSearch') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt').includes('SettingsSearch.match(query)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt').includes('settings-search-results') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round42InteractionTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round42InteractionUiTest.kt')));
check('第四十二轮：依赖复核（kotlinx-datetime 0.9.1 升级）', catalog.includes('datetime = "0.9.1"'));

// 4.44 第四十四轮：运行时 1000× 门禁 / 功能覆盖 / UI 表现力
const r44SearchIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchIndex.kt');
const r44Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r44Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r44CommandCatalog = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r44ScorecardBaseline = readFileSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json'), 'utf8');
check('第四十四轮：搜索 bigram 倒排剪枝 + 结构变更日期桶增量 + 热路径单槽快路径',
  r44SearchIndex.includes('class SearchGramIndex') && r44SearchIndex.includes('fun candidates(') &&
  r44SearchIndex.includes('incrementalBuckets(') &&
  r44Repo.includes('index.candidates(qLower)') && r44Repo.includes('taskListMemo') &&
  r44ScorecardBaseline.includes('"searchMissSpeedup"') && r44ScorecardBaseline.includes('"filterWarmSpeedup"') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round44RuntimeTest.kt')));
check('第四十四轮：批量复制 + 搜索行内动作 + 命令面板 2.0 与最近命令持久化',
  r44Repo.includes('fun duplicateTasks(') && r44Models.includes('val recentCommands: List<String> = emptyList()') &&
  r44CommandCatalog.includes('GO_REVIEW_CENTER') && r44CommandCatalog.includes('GO_LABELS') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt').includes('BatchBarAction("复制"') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt').includes('state.completeTaskWithUndo(task.id)') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round44FeatureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round44FeatureUiTest.kt')));
check('第四十四轮：方向感知揭示 + 完成反馈曲线 + 动效 token',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/MotionDirection.kt').includes('fun motionDirection(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/CompletionFeedback.kt').includes('object CompletionFeedback') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMotionPrimitives.kt').includes('fun Modifier.orbitDirectionalReveal(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt').includes('orbitDirectionalReveal(revealKey, revealDirection)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt').includes('CompletionFeedback.flashAlpha(progress)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitMotion.kt').includes('val completionFlash = 340') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round44ExpressionTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round44ExpressionUiTest.kt')));

// 4.45 第四十五轮：运行时 1000× 3.0 / 功能覆盖 2.0 / UI 表现力 3.0
const r45Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r45SearchScreen = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r45Matrix = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt');
const r45List = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
const r45QuickFilters = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchQuickFilters.kt');
const r45FilterIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskFilterIndex.kt');
const r45Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r45Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/StatsAccumulator.kt');
check('第四十五轮阶段一：结构化过滤倒排 + 关键词候选 + 摘要直方图 + 写路径定位表',
  r45FilterIndex.includes('class TaskFilterIndex') && r45FilterIndex.includes('fun candidates(') &&
  r45FilterIndex.includes('fun ungroupedOpenCandidates(') &&
  r45Repo.includes('filter.candidates(query') && r45Repo.includes('filterWithCandidates') &&
  r45Repo.includes('fun todaySummary(') && r45Repo.includes('fun quickViewCounts(') &&
  r45Repo.includes('sourcePositionsOf(') && r45Repo.includes('changedActiveIndex') &&
  r45Stats.includes('dueLoadByDay') && r45Stats.includes('fun quickViewCounts(') &&
  readFileSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json'), 'utf8').includes('"searchStructuredMissSpeedup"') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round45RuntimeTest.kt')));
check('第四十五轮阶段二：搜索 2.0 最近搜索/快捷筛选 + 矩阵多选批量 + 列表关键词筛选',
  r45Models.includes('val recentSearches: List<String> = emptyList()') &&
  r45QuickFilters.includes('object RecentSearches') && r45QuickFilters.includes('object SearchQuickFilters') &&
  r45SearchScreen.includes('state.rememberSearch(debounced)') && r45SearchScreen.includes('SearchQuickFilters.items.forEach') &&
  r45SearchScreen.includes('删除最近搜索：$term') &&
  r45Matrix.includes('selectionMode: Boolean = false') && r45Matrix.includes('onToggleSelect(task.id)') &&
  r45List.includes('onValueChange = { apply(current.copy(keyword = it)) }') && r45List.includes('OrbitTextField(') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round45FeatureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round45FeatureUiTest.kt')));

check('第四十五轮阶段三：统一列表项动效 + 完成/按压反馈 3.0 + 触感策略',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMotionPrimitives.kt').includes('fun LazyItemScope.orbitItemMotion(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMotionPrimitives.kt').includes('fun rememberCompletionFlash(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/HapticPolicy.kt').includes('object HapticPolicy') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/HapticPolicy.kt').includes('fun performOrbitHaptic(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt').includes('orbitItemMotion()') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt').includes('rememberCompletionFlash(task.done)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt').includes('rememberCompletionFlash(done)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt').includes('orbitPressHighlight(interaction)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt').includes('orbitItemMotion()') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/LogbookScreen.kt').includes('orbitItemMotion()') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/SwipeTaskRow.kt').includes('performOrbitHaptic(') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round45ExpressionTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round45ExpressionUiTest.kt')));

// 4.46 第四十六轮：运行时 1000× 4.0 / 功能覆盖 3.0 / UI 表现力 4.0（逐阶段追加锚点）
const r46FilterIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TaskFilterIndex.kt');
const r46Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r46ScorecardBaseline = readFileSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json'), 'utf8');
check('第四十六轮阶段一：搜索命中/列表/日历/Logbook/周回顾/保存筛选器/提醒/关联候选剪枝与写路径定位替换',
  r46FilterIndex.includes('fun listCandidates(') && r46FilterIndex.includes('fun conditionsCandidates(') &&
  r46FilterIndex.includes('fun calendarDay(') && r46FilterIndex.includes('fun dueBetween(') &&
  r46FilterIndex.includes('fun reminderCandidates(') && r46FilterIndex.includes('fun stalledOpenCandidates(') &&
  r46Repo.includes('fun tasksDueBetween(') && r46Repo.includes('fun tasksDueOn(') &&
  r46Repo.includes('fun logbookTasks(') && r46Repo.includes('fun savedFilterTasks(') &&
  r46Repo.includes('fun savedFilterCount(') && r46Repo.includes('fun weeklyReview(') &&
  r46Repo.includes('fun pendingReminders(') && r46Repo.includes('fun dueReminders(') &&
  r46Repo.includes('replaceTasksById(') &&
  existsSync(join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/RelationIndex.kt')) &&
  r46ScorecardBaseline.includes('"searchHitSpeedup"') && r46ScorecardBaseline.includes('"relationLookupSpeedup"') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round46RuntimeTest.kt')));

const r46Pinyin = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/pinyin/Pinyin.kt');
const r46PinyinData = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/pinyin/PinyinData.kt');
const r46ListKeyboard = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ListKeyboard.kt');
const r46SearchIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchIndex.kt');
const r46TaskList = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
const r46TaskViews = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const r46TableSort = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/TableSort.kt');
const r46Sheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r46SavedFilters = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt');
const r46DesktopMain = read('desktopApp/src/main/kotlin/cn/wait/orbit/cmp/DesktopMain.kt');
check('第四十六轮阶段二：拼音/首字母搜索 + 列表键盘工作流 + 表格优先级/开始列 + 交互长尾',
  r46Pinyin.includes('object Pinyin') && r46Pinyin.includes('fun isPinyinQuery(') &&
  r46PinyinData.includes('internal object PinyinData') && r46PinyinData.includes('fun syllableOf(') &&
  r46SearchIndex.includes('class SearchPinyinCache') && r46SearchIndex.includes('fun pinyinCache(') &&
  r46Repo.includes('Pinyin.isPinyinQuery(q)') && r46Repo.includes('index.pinyinCache()') &&
  r46ListKeyboard.includes('object ListKeyboard') && r46ListKeyboard.includes('fun selectionRange(') &&
  r46TaskList.includes('onPreviewKeyEvent') && r46TaskList.includes('ListKeyboardGuard.register') &&
  r46DesktopMain.includes('ListKeyboardGuard.consumeEscape()') &&
  r46TableSort.includes('PRIORITY("优先级")') && r46TableSort.includes('START("开始")') &&
  r46TaskViews.includes('TableSortColumn.START') && r46TaskViews.includes('startLabel') &&
  r46Sheets.includes('TextInputPolicy.limit(') && r46Sheets.includes('isSubmitShortcut(') &&
  r46SavedFilters.includes('已删除筛选器') && r46SavedFilters.includes('当前条件下没有匹配任务') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round46FeatureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round46FeatureUiTest.kt')));

const r46OrbitMotion = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/theme/OrbitMotion.kt');
const r46OrbitComponents = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
const r46MonthGrid = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMonthGrid.kt');
const r46Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r46Overlay = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitOverlay.kt');
const r46HomeShell = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const r46Calendar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/CalendarScreen.kt');
const r46StyleCheck = readFileSync(join(appRoot, 'scripts/style-check.mjs'), 'utf8');
check('第四十六轮阶段三：动效减弱合规 + a11y 语义 + 空态/反馈一致 + 裸触感门禁',
  r46OrbitMotion.includes('fun <T> orbitTransition(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitStrikethrough.kt').includes('LocalOrbitReduceMotion.current') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt').includes('orbitTransition') &&
  r46OrbitComponents.includes('orbitTransition<Color>') && r46OrbitComponents.includes('mergeDescendants = true') &&
  r46OrbitComponents.includes('compact: Boolean = false') &&
  r46MonthGrid.includes('this.selected = isSelected') && r46MonthGrid.includes('contentDescription = "${year}年${month}月${day}日"') &&
  r46Palette.includes('this.selected = selected') && r46Palette.includes('bringIntoViewRequester(bringIntoView)') &&
  r46Overlay.includes('LiveRegionMode.Polite') && r46Overlay.includes('minHeight = 48.dp') &&
  r46Overlay.includes('EnterTransition.None') &&
  r46HomeShell.includes('pagerState.scrollToPage(target)') &&
  r46Calendar.includes('agendaListState.scrollToItem') && r46Calendar.includes('goToYear(') &&
  r46TaskList.includes('EnterTransition.None') && r46TaskList.includes('OrbitMotion.dragLiftScale') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt').includes('OrbitMotion.dragLiftScale') &&
  r46StyleCheck.includes('counts.haptic') && r46StyleCheck.includes('裸触感') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round46ExpressionTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round46ExpressionUiTest.kt')));

// 第四十七轮阶段一：底栏样式三档（参考 c001apk BarStyles）
const r47Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r47Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
check('第四十七轮阶段一：底栏样式三档（OS4/悬浮/经典）与外观偏好落库',
  r47Models.includes('enum class BottomBarStyle') && r47Models.includes('fun resolveBottomBarStyle(') &&
  r47Models.includes('val bottomBarStyle: String = "OS4"') &&
  r47Settings.includes('title = "底栏样式"') && r47Settings.includes('BottomBarStyle.entries') &&
  r47Settings.includes('bottomBarStyle = style.name') &&
  r46HomeShell.includes('BottomBarStyle.CLASSIC') && r46HomeShell.includes('FloatingNavigationBar(') &&
  r46HomeShell.includes('FloatingNavigationBarItem(') && r46HomeShell.includes('NavigationBar(') &&
  r46HomeShell.includes('NavigationBarItem(') && r46HomeShell.includes('GlassNavigationBar(') &&
  r46HomeShell.includes('resolveBottomBarStyle(') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round47FeatureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round47FeatureUiTest.kt')));

// 第四十七轮阶段二：Miuix 滚动条原语 + 列表激活筛选摘要条
const r47ScrollBar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitScrollBar.kt');
const r47FilterSummary = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/ListFilterSummary.kt');
const r47Sidebar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const r47Search = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
check('第四十七轮阶段二：Miuix 纵向滚动条原语接入主滚动页 + 列表激活筛选摘要条',
  r47ScrollBar.includes('fun Modifier.orbitVerticalScrollBar(') &&
  r47ScrollBar.includes('verticalScrollBar(state = state') &&
  r46TaskList.includes('orbitVerticalScrollBar(listState, listPadding)') &&
  r47Sidebar.includes('orbitVerticalScrollBar(sidebarListState, sidebarPadding)') &&
  r47Settings.includes('orbitVerticalScrollBar(settingsListState, settingsContentPadding)') &&
  r47Search.includes('orbitVerticalScrollBar(searchListState, searchListPadding)') &&
  r47FilterSummary.includes('fun activeListFilters(') && r47FilterSummary.includes('fun clearListFilter(') &&
  r47FilterSummary.includes('fun clearAllListFilters(') && r47FilterSummary.includes('fun hasActiveListFilters(') &&
  r46TaskList.includes('ActiveFilterSummaryRow(') && r46TaskList.includes('activeListFilters(options)') &&
  r46TaskList.includes('clearAllListFilters(options)') && r46TaskList.includes('clearListFilter(options, kind)'));

// 第四十七轮阶段三：夜间常态化自动对标 + 纯 Miuix 纯度门禁
const r47NightlyPath = join(repo, '.github/workflows/mobile-cmp-nightly.yml');
const r47Nightly = existsSync(r47NightlyPath) ? readFileSync(r47NightlyPath, 'utf8') : '';
const r47StyleCheck = readFileSync(join(appRoot, 'scripts/style-check.mjs'), 'utf8');
const r47ParityReport = readFileSync(join(appRoot, 'scripts/parity-report.mjs'), 'utf8');
const r47Readiness = readFileSync(join(appRoot, 'scripts/release-readiness.mjs'), 'utf8');
const r47OrbitComponents = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
check('第四十七轮阶段三：夜间自动对标工作流 + 13 门禁报告 + 纯 Miuix 纯度门禁',
  r47Nightly.includes('schedule:') && r47Nightly.includes('workflow_dispatch:') &&
  r47Nightly.includes('parity-report.mjs --out build/parity-report.md') &&
  r47Nightly.includes('cmp-scorecard.mjs --run --gate') &&
  r47Nightly.includes('upload-artifact') && r47Nightly.includes('GITHUB_STEP_SUMMARY') &&
  r47ParityReport.includes("version-monotonic.mjs', args: ['--self-test']") &&
  r47ParityReport.includes('../../perf-metrics/cmp-mobile.mjs') &&
  r47ParityReport.includes('../../perf-metrics/cmp-scorecard.mjs') &&
  r47Readiness.includes('nightlyWorkflow') && r47Readiness.includes('第四十七轮计划存在') &&
  r47StyleCheck.includes('counts.basicText') && r47StyleCheck.includes('BasicTextField') &&
  r47StyleCheck.includes('counts.nativeUi') &&
  !r47OrbitComponents.includes('import androidx.compose.foundation.text.BasicTextField') &&
  existsSync(join(appRoot, 'docs/PLAN-2026-12-29-round47.md')));

// 第四十八轮阶段一：依赖最新线（Miuix rc07）与依赖新鲜度常态化巡检
const r48Catalog = read('gradle/libs.versions.toml');
const r48DepsPath = join(appRoot, 'scripts/deps-check.mjs');
const r48Deps = existsSync(r48DepsPath) ? readFileSync(r48DepsPath, 'utf8') : '';
const r48Nightly = existsSync(join(repo, '.github/workflows/mobile-cmp-nightly.yml'))
  ? readFileSync(join(repo, '.github/workflows/mobile-cmp-nightly.yml'), 'utf8')
  : '';
const r48About = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt');
check('依赖最新线（当前 Miuix 0.9.5-rc08）与 deps-check 依赖新鲜度巡检',
  r48Catalog.includes('miuix = "0.9.5-rc08"') &&
  r48About.includes('"0.9.5-rc08"') &&
  r48Deps.includes('DEPS_SELF_TEST_OK') && r48Deps.includes('DEPS_LATEST_OK') &&
  r48Deps.includes('evaluateDependencies') && r48Deps.includes('parseTomlVersions') &&
  r48Nightly.includes('deps-check.mjs --check') && r48Nightly.includes('deps-check.mjs --self-test') &&
  existsSync(join(appRoot, 'docs/PLAN-2026-12-30-round48.md')));

// 第四十八轮阶段二：触感反馈总开关 + 页头双击回顶 + 滚动尽头触感
const r48Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r48Haptic = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/HapticPolicy.kt');
const r48TopBar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTopBarScroll.kt');
const r48App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
const r48Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
const r48TaskList = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
const r48Sidebar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const r48Search = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r48Components = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
const r48ScrollBar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitScrollBar.kt');
check('第四十八轮阶段二：触感反馈总开关、页头双击回顶与滚动尽头触感',
  r48Models.includes('val hapticFeedback: Boolean = true') &&
  r48Haptic.includes('fun gateHapticFeedback(') &&
  r48App.includes('LocalHapticFeedback provides gatedHaptics') &&
  r48Settings.includes('title = "触感反馈"') && r48Settings.includes('hapticFeedback = on') &&
  r48TopBar.includes('object OrbitTopBarScrollBus') && r48TopBar.includes('fun OrbitTopBarScrollEffect(') &&
  r48Components.includes('.orbitTopBarDoubleTap()') &&
  r48ScrollBar.includes('scrollEndHaptic()') &&
  r48TaskList.includes('OrbitTopBarScrollEffect { listState.animateScrollToItem(0) }') &&
  r48Sidebar.includes('OrbitTopBarScrollEffect { sidebarListState.animateScrollToItem(0) }') &&
  r48Settings.includes('OrbitTopBarScrollEffect { settingsListState.animateScrollToItem(0) }') &&
  r48Search.includes('OrbitTopBarScrollEffect { searchListState.animateScrollToItem(0) }') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round48FeatureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round48FeatureUiTest.kt')));

// 第四十八轮阶段三：根装配 O(1) 摘要 + 拼音检索倒排 + 记分板门禁
const r48Insights = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AppInsights.kt');
const r48Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r48Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/StatsAccumulator.kt');
const r48SearchIndex = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/SearchIndex.kt');
const r48HomeShell = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const r48Scorecard = read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/CmpScorecardTest.kt');
const r48ScorecardScript = existsSync(join(repo, 'perf-metrics/cmp-scorecard.mjs'))
  ? readFileSync(join(repo, 'perf-metrics/cmp-scorecard.mjs'), 'utf8')
  : '';
const r48ScorecardBaseline = existsSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json'))
  ? readFileSync(join(repo, 'perf-metrics/cmp-scorecard-baselines.json'), 'utf8')
  : '';
check('第四十八轮阶段三：根装配 O(1) 摘要与拼音检索倒排 + 记分板门禁',
  r48Insights.includes('data class HomeSummary(') && r48Insights.includes('fun digestBody(') &&
  r48Stats.includes('fun homeSummary(today: Int): HomeSummary') &&
  r48Repo.includes('fun homeSummary(') && r48Repo.includes('statsAccumulator.homeSummary(today)') &&
  r48Repo.includes('pinyin.candidates(qLower)') &&
  r48SearchIndex.includes('class SearchPinyinCache') &&
  r48SearchIndex.includes('fun candidates(queryLower: String): SearchCandidates') &&
  r48SearchIndex.includes('gramPostings') && r48SearchIndex.includes('charPostings') &&
  r48SearchIndex.includes('class PinyinPostingBuilder') &&
  r48App.includes('.homeSummary(todayLocal().epochDay()).digestBody') &&
  r48App.includes('repo.homeSummary().todayActionCount') &&
  r48HomeShell.includes('homeSummary(today).todayActionCount') &&
  r48Scorecard.includes('pinyinHitSpeedup') && r48Scorecard.includes('homeSummarySpeedup') &&
  r48Scorecard.includes('homeSummaryAfterEditMs') && r48Scorecard.includes('pinyinIndexBytes') &&
  r48ScorecardScript.includes('pinyin hit speedup below threshold fails') &&
  r48ScorecardScript.includes('home summary speedup below 1000x fails') &&
  r48ScorecardScript.includes('SearchPinyinCache 缺少拼音倒排 posting') &&
  r48ScorecardBaseline.includes('100000.pinyinHitSpeedup') && r48ScorecardBaseline.includes('20000.homeSummarySpeedup') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round48RuntimeTest.kt')));

// 5. 版本与主清单一致
const pkg = JSON.parse(readFileSync(join(repo, 'apps/desktop-tauri/package.json'), 'utf8'));
check(`版本与主清单一致：${pkg.version}`, androidGradle.includes(`versionName = "${pkg.version}"`), '运行 sync-version.mjs');
check('桌面打包版本一致', desktopGradle.includes(`packageVersion = "${pkg.version}"`));
const buildInfo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt');
check('构建期版本常量一致', buildInfo.includes(`VERSION = "${pkg.version}"`), '运行 sync-version.mjs');
const aboutContent = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt');
check('关于页日志头版本一致', aboutContent.includes(`version = "${pkg.version}"`));
const coreChangelog = readFileSync(join(repo, 'crates/orbit-core/src/models/changelog/data.rs'), 'utf8');
check('core 日志含当前版本', coreChangelog.includes(`"${pkg.version}"`));
check('关于页无写死版本 0.1.0', !read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt').includes('版本 0.1.0'));

// 6. 单测与文档存在
check('单测文件', existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/OrbitLogicTest.kt')));
check('对标表', existsSync(join(appRoot, 'docs/PARITY.md')));
check('发版流程', existsSync(join(appRoot, 'docs/RELEASE.md')));
check('实施计划', existsSync(join(appRoot, 'docs/PLAN-2026-12-14.md')));
const settingsSource = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
for (const label of ['编辑操作', '诊断', '存储清理', '更新日志', '开源组件', '开源许可']) {
  check(`设置入口：${label}`, settingsSource.includes(label));
}

// 6.5 跨端桥/附件/时间精度与无障碍回归（2026-12-21 优化批次）
const ffiLib = readFileSync(join(repo, 'crates/orbit-cmp-ffi/src/lib.rs'), 'utf8');
const ffiKotlin = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/ffi/OrbitCoreNative.kt');
check('CMP FFI 业务域 ops 覆盖 todo/备份（48 ops）',
  ffiLib.includes('export_backup_v2') && ffiLib.includes('import_backup_v2') &&
  ffiLib.includes('complete_task') && ffiLib.includes('create_subtask') &&
  ffiLib.includes('OPS.len()') && ffiKotlin.includes('object OrbitCoreBridge') &&
  ffiKotlin.includes('fun exportBackupV2('));
check('跨壳语义/格式夹具存在且双向对拍',
  existsSync(join(repo, 'fixtures/cross-shell/task_flutter_dto_v1.json')) &&
  existsSync(join(repo, 'fixtures/cross-shell/task_cmp_expected_v1.json')) &&
  existsSync(join(repo, 'fixtures/cross-shell/core_v2_backup.orfullsync.b64')) &&
  existsSync(join(repo, 'fixtures/cross-shell/cmp_core_v2_backup.orfullsync.b64')) &&
  existsSync(join(repo, 'crates/orbit-core/tests/cmp_backup_interop.rs')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/CoreBackupFixtureTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitCoreBridgeTest.kt')));
check('附件上限 50MB + 非图片打开端口',
  r27Repo.includes('MAX_SINGLE_BYTES = 50L') && r27Repo.includes('MAX_BYTES_PER_TASK = 50L') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt').includes('点按打开') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/io/PlatformFileIO.kt').includes('fun openBytes(') &&
  read('composeApp/src/androidMain/kotlin/cn/wait/orbit/cmp/core/io/AndroidFileIO.kt').includes('ACTION_VIEW') &&
  read('androidApp/src/main/res/xml/file_paths.xml').includes('path="open/"'));
check('完成时刻毫秒精度贯通 ICS/OFS2/CSV',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt').includes('val doneAtMs: Long? = null') &&
  r27Repo.includes('task.doneAtMs ?: task.doneAt?.let { epochDayStartMillis(it) }') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/CoreBackupCodec.kt').includes('doneAtMs = row.long("done_at")') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/TimestampPrecisionTest.kt')));
check('无障碍回归 4 例（页头/色板/勾选语义与 48dp）',
  read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitA11yTest.kt').includes('pageHeaderBackButtonExposesDescriptionAnd48DpTarget') &&
  read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitA11yTest.kt').includes('colorSwatchesKeep48DpTargetsAndSelectOnTap') &&
  read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/OrbitA11yTest.kt').includes('assertIsToggleable()'));

// 第五十轮：insights Top-7 增量缓存 + 命令面板触感反馈命令与选中行过渡
const r50Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r50Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r50PaletteUi = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r50ScorecardScript = existsSync(join(repo, 'perf-metrics/cmp-scorecard.mjs'))
  ? readFileSync(join(repo, 'perf-metrics/cmp-scorecard.mjs'), 'utf8')
  : '';
check('第五十轮：insights Top-7 增量缓存 + 触感反馈命令 + 命令面板选中过渡',
  r50Repo.includes('fun widgetTopFor(') && r50Repo.includes('fun advanceWidgetTop(') && r50Repo.includes('computeWidgetTop(') &&
  r50Palette.includes('TOGGLE_HAPTIC') && r50PaletteUi.includes('CommandId.TOGGLE_HAPTIC') &&
  r50PaletteUi.includes('animateColorAsState') && r50PaletteUi.includes('orbitTransition<Color>') &&
  r50ScorecardScript.includes('insights speedup below 1000x fails') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round50RuntimeTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round50FeatureTest.kt')));

// 第五十一轮：设置页小组件刷新/每日摘要预览 O(1) + 每日摘要命令 + 月历选中过渡
const r51Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r51Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
const r51Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r51PaletteUi = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r51MonthGrid = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMonthGrid.kt');
check('第五十一轮：设置页 O(1) + 每日摘要命令 + 月历选中过渡',
  r51Repo.includes('fun digestBody(') && r51Repo.includes('fun widgetSnapshot(') &&
  r51Settings.includes('state.repo.digestBody(') && r51Settings.includes('state.repo.widgetSnapshot(') &&
  r51Palette.includes('TOGGLE_DIGEST') && r51PaletteUi.includes('CommandId.TOGGLE_DIGEST') &&
  r51MonthGrid.includes('animateColorAsState') && r51MonthGrid.includes('orbitTransition<Color>') &&
  r50ScorecardScript.includes('widget refresh speedup below 1000x fails') &&
  r50ScorecardScript.includes('settings digest speedup below 1000x fails') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round51RuntimeTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round51FeatureTest.kt')));

// 第五十二轮：四象限分桶 O(1) 缓存 + 规划今天命令 + 矩阵行颜色过渡
const r52Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r52Matrix = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt');
const r52Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r52PaletteUi = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
check('第五十二轮：四象限分桶 O(1) + 规划今天命令 + 矩阵行颜色过渡',
  r52Repo.includes('fun eisenhowerBuckets(') && r52Matrix.includes('repo.eisenhowerBuckets(') &&
  r52Palette.includes('PLAN_DAY') && r52PaletteUi.includes('CommandId.PLAN_DAY') &&
  r52Matrix.includes('animateColorAsState') && r52Matrix.includes('orbitTransition<Color>') &&
  r50ScorecardScript.includes('matrix 20k speedup below 1000x fails') &&
  r50ScorecardScript.includes('matrix 100k speedup below 1000x fails') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round52RuntimeTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round52FeatureTest.kt')));

// 第五十四轮：共享控件桌面端悬停/焦点反馈全覆盖（按钮/操作行/信息行/筛选标签/设置行/色板）
const r54Components = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
check('第五十四轮：共享控件悬停/焦点反馈与像素回归',
  (r54Components.match(/orbitHoverFocusRing\(/g) ?? []).length >= 8 &&
  r54Components.includes('interactionSource = interaction') &&
  r54Components.includes('interactionSource = if (onClick != null) interaction else null') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round54HoverFocusUiTest.kt')));

// 第五十四轮：命令面板键盘导航（↑↓ 高亮 / 滚动跟随 / 筛选复位 / Enter 执行）
check('第五十四轮：命令面板键盘导航回归',
  read('composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round54PaletteKeyboardUiTest.kt')
    .includes('arrowKeysNavigateScrollIntoViewAndEnterExecutesSelectedCommand'));

// 第五十四轮：模块切换轻过渡（宽屏 / 「更多」模块；与 GPUI switch_reveal 同档）
check('第五十四轮：模块切换轻过渡',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt')
    .includes('orbitSwitchReveal(state.activeModule)') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMotionPrimitives.kt')
    .includes('fun Modifier.orbitSwitchReveal('));

// 第五十五轮：表单/键盘/焦点/可访问性交互修复
const r55QuickAdd = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt');
const r55Overlay = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitOverlay.kt');
check('第五十五轮：同步超时输入草稿与撤销让位输入框',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncBackupScreens.kt')
    .includes('timeoutDraft') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/TextInputFocusGuard.kt')
    .includes('fun AppShortcut.yieldsToTextEditing(') &&
  read('desktopApp/src/main/kotlin/cn/wait/orbit/cmp/DesktopMain.kt')
    .includes('it.yieldsToTextEditing(TextInputFocusGuard.isEditingText())') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55FormInputUiTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55TextUndoGuardUiTest.kt')));
check('第五十五轮：快速添加防重复提交与焦点基线',
  r55QuickAdd.includes('if (submitted) return') &&
  r55QuickAdd.includes('overlay.activeDepth') &&
  r55Overlay.includes('val activeDepth: Int') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55QuickAddSubmitUiTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55QuickAddFocusUiTest.kt')));
check('第五十五轮：月历日格可访问与日期选择器年代同步',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMonthGrid.kt')
    .includes('orbitCombinedClickable(') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt')
    .includes('decadeStart = (year / 10) * 10') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55MonthGridA11yUiTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round55DatePickerDecadeUiTest.kt')));

// 第五十六轮：Esc 单一归属（弹层先消费，窗口冒泡阶段兜底全局返回）
const r56DesktopMain = read('desktopApp/src/main/kotlin/cn/wait/orbit/cmp/DesktopMain.kt');
check('第五十六轮：Esc 单一归属与弹层层栈',
  r56DesktopMain.includes('onKeyEvent = { event ->') &&
  r56DesktopMain.includes('PendingShortcuts.emit(AppShortcut.BACK)') &&
  !r56DesktopMain.includes('event.key == Key.Escape -> AppShortcut.BACK') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56OverlayEscapeUiTest.kt')));
check('第五十六轮：保存筛选器绝对日期按所选年月日与相对窗口独立',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt')
    .includes('kotlinx.datetime.LocalDate(pickerYear, pickerMonth, day).epochDay()') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56SavedFilterDateUiTest.kt')));
check('第五十六轮：快速添加更多菜单进设置连关两层',
  /onSettings = \{[\s\S]{0,160}overlay\.dismiss\(\)\s+overlay\.dismiss\(\)[\s\S]{0,120}Screen\.QuickActions/.test(r55QuickAdd) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56QuickAddSettingsUiTest.kt')));
check('第五十六轮：通用表单弹层提交闸与退场窗防重复',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt').includes('var submitted by remember') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt').includes('if (!submitted && text.isNotBlank())') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/RepeatEditorSheet.kt').includes('if (submitted) return@OrbitPrimaryButton') &&
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt').includes('if (submitted) return@OrbitPrimaryButton') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56SheetSubmitUiTest.kt')));
check('第五十六轮：自定义时刻不覆盖已有预设时间',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitMonthGrid.kt')
    .includes('if (selectedMinutes == null) onSelect(9 * 60)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56TimePresetUiTest.kt')));
check('第五十六轮：主密码表单错误输入即清除',
  read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt')
    .includes('{ newPassword = it; error = null }') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round56PasswordErrorUiTest.kt')));

// 第五十七轮：云同步一致性对齐（Flutter 43f2441：冲突清空总数、间隔 0 回退、会话可观察、串行闸、改密回滚）
const r57Conflicts = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncConflictsScreen.kt');
const r57Models = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/model/Models.kt');
const r57Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r57CloudSync = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/CloudSyncService.kt');
const r57S3 = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/S3SyncClient.kt');
const r57App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
const r57SyncSettings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SyncBackupScreens.kt');
const r57SyncInfo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/SyncInfoSheet.kt');
check('第五十七轮：云同步一致性对齐（冲突清空总数/间隔回退/会话可观察/串行闸/改密回滚）',
  r57Conflicts.includes('val total = state.repo.countConflicts(null)') &&
  r57Conflicts.includes('enabled = total > 0') &&
  r57Conflicts.includes('将删除全部 $total 条本地冲突记录（含已处置）') &&
  r57Models.includes('val effectiveIntervalMinutes: Int') &&
  r57App.includes('config.effectiveIntervalMinutes') &&
  r57SyncInfo.includes('config.effectiveIntervalMinutes') &&
  r57SyncSettings.includes('val effectiveInterval = config.effectiveIntervalMinutes') &&
  r57SyncSettings.includes('if (intervalIndex == intervalOptions.size)') &&
  r57Repo.includes('private var syncPasswordCache: String? by mutableStateOf(null)') &&
  r57Repo.includes('fun verifySyncPassword(') &&
  r57CloudSync.includes('private val runGate = Mutex()') &&
  r57CloudSync.includes('runGate.withLock') &&
  r57CloudSync.includes('fetchRemoteCipher') && r57CloudSync.includes('putRemoteCipher') &&
  r57CloudSync.includes('deleteRemoteCipher') && r57CloudSync.includes('NonCancellable') &&
  r57S3.includes('suspend fun delete()') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round57CloudSyncTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round57SyncHardeningUiTest.kt')) &&
  existsSync(join(appRoot, 'docs/PLAN-2027-01-02-round57.md')));

// 第五十七轮：数据层与交互审计修复（日志默认值差分/项目父级映射/复制子任务层级/确认退场闸/桌面到期提醒）
const r57Journal = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/IncrementalJournal.kt');
const r57SavedFilters = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt');
const r57Components = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitComponents.kt');
check('第五十七轮：数据层与交互审计修复',
  r57Journal.includes('private val fieldJson') && r57Journal.includes('fieldJson.encodeToJsonElement(Task.serializer(), new)') &&
  r57Repo.includes('val projectRemapped =') && r57Repo.includes('p.parentId?.let { projectMap[it] }') &&
  r57Repo.includes('parentId = sub.parentId?.let { subtaskIds[it] }') &&
  r57SavedFilters.includes('1 to "今天"') && r57SavedFilters.includes('if (days == 1) "截止今天" else') &&
  r57Components.includes('var submitted by remember(title) { mutableStateOf(false) }') &&
  r57App.includes('if (ReminderPlatform.showsSystemNotifications)') && r57App.includes('suspend fun deliverDue(') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round57DataFixTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round57DataFixUiTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round57InteractionFixUiTest.kt')));

// 第五十八轮：周回顾归集单槽 memo（运行时 1000×）+ 周回顾命令 + 进度条/操作片颜色过渡
const r58Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r58Commands = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r58Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r58WeeklySheet = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/WeeklyReviewSheet.kt');
check('第五十八轮：周回顾单槽 memo + 周回顾命令 + 周回顾进度条颜色过渡',
  r58Repo.includes('private class WeeklyReviewMemo(') &&
  r58Repo.includes('private data class WeeklyReviewKey(') &&
  r58Repo.includes('fun weeklyReviewComputed(') &&
  r58Repo.includes('if (memo != null && memo.key == key) return memo.value') &&
  r58Repo.includes('weeklyReviewMemo = null') &&
  r58Commands.includes('WEEKLY_REVIEW,') &&
  r58Commands.includes('CommandId.WEEKLY_REVIEW,') &&
  r58Palette.includes('CommandId.WEEKLY_REVIEW ->') &&
  r58Palette.includes('WeeklyReviewSheet(state, overlay)') &&
  r58WeeklySheet.includes('animateColorAsState(') &&
  r58WeeklySheet.includes('review-step-segment-') &&
  r58WeeklySheet.includes('review-chip-bg-') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round58RuntimeTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round58FeatureTest.kt')) &&
  existsSync(join(appRoot, 'docs/PLAN-2027-01-02-round58.md')));

// 第五十九轮：关联筛选表单/通用弹层快捷键/标签去重/规划今天应用锁存
const r59Relation = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/RelationPickerSheet.kt');
const r59Sheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r59Plan = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/PlanDaySheet.kt');
check('第五十九轮：关联筛选改词清旧候选 + Ctrl/Cmd+Enter 提交 + 点行单次提交',
  r59Relation.includes('var submitted by remember { mutableStateOf(false) }') &&
  r59Relation.includes('results = emptyList()') &&
  r59Relation.includes('TextInputPolicy.isSubmitShortcut(event.isCtrlPressed || event.isMetaPressed, submitKey)') &&
  r59Relation.includes('if (!submitted) {') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round59RelationPickerUiTest.kt')));
check('第五十九轮：通用单行输入弹层 Ctrl/Cmd+Enter 提交 + 标签就地去重与回车创建',
  r59Sheets.includes('fun submitNewLabel()') &&
  r59Sheets.includes('it.title.trim().equals(title, ignoreCase = true)') &&
  r59Sheets.includes('if (existing.id !in (state.repo.task(taskId)?.labelIds ?: emptyList()))') &&
  (r59Sheets.match(/TextInputPolicy.isSubmitShortcut\(event.isCtrlPressed \|\| event.isMetaPressed, submitKey\)/g) || []).length >= 2 &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round59SheetShortcutUiTest.kt')));
check('第五十九轮：规划今天应用锁存防连点 + 改选解锁',
  r59Plan.includes('var applied by remember { mutableStateOf(false) }') &&
  r59Plan.includes('if (applied) return@OrbitPrimaryButton') &&
  r59Plan.includes('enabled = selected.isNotEmpty() && !applied') &&
  r59Plan.includes('applied = false') &&
  existsSync(join(appRoot, 'docs/PLAN-2027-01-02-round59.md')));

// 第六十轮：规划今天单槽 memo（运行时 1000×）+ 快捷视图/隐藏已完成命令 + TaskRow 颜色过渡/卡片路径缓存
const r60Repo = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/OrbitRepository.kt');
const r60Commands = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/CommandPalette.kt');
const r60Palette = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
const r60State = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitAppState.kt');
const r60Row = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitTaskRow.kt');
const r60Card = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCardSegment.kt');
check('第六十轮：规划今天预览单槽 memo + 快捷视图/隐藏已完成命令 + TaskRow 颜色过渡与卡片路径缓存',
  r60Repo.includes('private class DayPlanMemo(') &&
  r60Repo.includes('private data class DayPlanKey(') &&
  r60Repo.includes('fun dayPlanPreviewComputed(') &&
  r60Repo.includes('if (memo != null && memo.key == key) return memo.value') &&
  r60Repo.includes('dayPlanMemo = null') &&
  r60Commands.includes('QUICK_VIEW_MY_DAY,') &&
  r60Commands.includes('TOGGLE_HIDE_COMPLETED,') &&
  r60Palette.includes('CommandId.QUICK_VIEW_FAVORITE -> state.openQuickView(QuickView.FAVORITE)') &&
  r60Palette.includes('CommandId.TOGGLE_HIDE_COMPLETED -> state.toggleHideCompleted()') &&
  r60State.includes('fun openQuickView(view: QuickView)') &&
  r60State.includes('fun toggleHideCompleted()') &&
  r60Row.includes('private val REMINDER_ORDER =') &&
  r60Row.includes('animateColorAsState(') &&
  r60Card.includes('drawWithCache {') &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round60RuntimeTest.kt')) &&
  existsSync(join(appRoot, 'composeApp/src/commonTest/kotlin/cn/wait/orbit/cmp/Round60FeatureTest.kt')) &&
  existsSync(join(appRoot, 'docs/PLAN-2027-01-02-round60.md')));

// 第六十一轮：命令面板「切换隐藏已完成」与列表折叠卡同源 + 弹层打开时快捷键/列表键不穿透
const r61State = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitAppState.kt');
const r61List = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
check('第六十一轮：命令面板切换隐藏已完成与列表已完成折叠卡同源生效',
  r61State.includes('val show = !settings.doneSectionOpen') &&
  r61State.includes('settings.copy(doneSectionOpen = show, hideCompleted = !show)') &&
  r61List.includes('val doneExpanded = state.repo.settings.doneSectionOpen') &&
  r61List.includes('val setDoneExpanded: (Boolean) -> Unit = { next ->') &&
  r61List.includes('onDoneExpandedChange = setDoneExpanded') &&
  r61List.includes('onToggle = { setDoneExpanded(!doneExpanded) }') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round61FeatureUiTest.kt')));
const r61App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
check('第六十一轮：弹层打开时全局快捷键与列表键盘不穿透',
  r61App.includes('overlay.content == null') &&
  r61App.includes('AppShortcut.BACK -> when {') &&
  r61List.includes('if (overlay.content != null) return false') &&
  r61List.includes('if (!keyboardFocused || overlay.content != null) return@register false') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round61OverlayShortcutUiTest.kt')));
const r61Adaptive = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitAdaptive.kt');
const r61Segment = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCardSegment.kt');
const r61Sidebar = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SidebarScreen.kt');
const r61Views = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const r61Search = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r61PaletteUi = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitCommandPalette.kt');
check('第六十一轮：屏幕级可点行桌面悬停/焦点反馈补齐（分段形状环 + 按压高光）',
  r61Adaptive.includes('shape: Shape') &&
  r61Adaptive.includes('shape.createOutline(size, layoutDirection, this)') &&
  r61Segment.includes('fun OrbitCardEdge.segmentShape(radius: Dp = 16.dp): Shape') &&
  (r61Sidebar.match(/orbitHoverFocusRing\(interaction, shape\)/g) || []).length >= 5 &&
  (r61Sidebar.match(/orbitPressHighlight\(interaction, shape\)/g) || []).length >= 5 &&
  r61Sidebar.includes('orbitCombinedClickable(') &&
  r61Views.includes('orbitHoverFocusRing(interaction, shape)') &&
  r61Views.includes('orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)') &&
  r61Search.includes('orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)') &&
  r61PaletteUi.includes('orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)') &&
  r61PaletteUi.includes('orbitPressHighlight(interaction, OrbitShapes.small)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round61HoverFocusUiTest.kt')));

// 第六十二轮：详情内联子任务/评论表单 Ctrl/Cmd+Enter 与 5000 字上限
const r62Detail = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/DetailScreens.kt');
check('第六十二轮：详情内联子任务/评论表单 Ctrl+Enter 提交与 5000 字上限',
  r62Detail.includes('onValueChange = { draft = TextInputPolicy.limit(it) }') &&
  (r62Detail.match(/TextInputPolicy.isSubmitShortcut\(event.isCtrlPressed \|\| event.isMetaPressed, submitKey\)/g) || []).length >= 2 &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62DetailFormUiTest.kt')));
check('第六十二轮：图片附件预览接入根 Overlay 栈，Esc/返回先关预览不退出详情',
  r62Detail.includes('AttachmentPreviewOverlay(attachment) { overlay.dismiss() }') &&
  !r62Detail.includes('preview?.let { attachment ->') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62PreviewBackUiTest.kt')));
const r62State = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/navigation/OrbitAppState.kt');
const r62Shell = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/shell/HomeShell.kt');
const r62App = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/App.kt');
check('第六十二轮：「更多」导航菜单打开时全局快捷键让位，Esc 先关菜单不返回',
  r62State.includes('var moreMenuExpanded by mutableStateOf(false)') &&
  r62Shell.includes('val moreExpanded = state.moreMenuExpanded') &&
  r62Shell.includes('val onMoreExpandedChange: (Boolean) -> Unit = { state.moreMenuExpanded = it }') &&
  r62App.includes('state.moreMenuExpanded -> state.moreMenuExpanded = false') &&
  r62App.includes('if (overlay.content == null && !state.moreMenuExpanded)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62MoreMenuShortcutUiTest.kt')));
const r62Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/StatsScreen.kt');
const r62TaskList = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskListScreen.kt');
const r62Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
check('第六十二轮：大任务集统计/列表异步投影在途标记与占位，不混用旧数据',
  r62Stats.includes('private data class StatsProjection(') &&
  r62Stats.includes('pending = summaryKey != key') &&
  r62Stats.includes('subtitle = if (pending) "正在统计…"') &&
  r62Stats.includes('OrbitSkeletonList(rows = 4') &&
  r62TaskList.includes('private data class TaskProjection(') &&
  r62TaskList.includes('pending = projectedKey != key') &&
  r62TaskList.includes('filtering -> "正在筛选…"') &&
  r62TaskList.includes('if (filtering) "…" else "$openCount"'));
check('第六十二轮：节假日缓存清空后仍可从缓存页更新并让过页头',
  r62Settings.includes('years.isEmpty() -> "暂无"') &&
  r62Settings.includes('"点击上方「立即更新」或「按年份范围获取」重新拉取"') &&
  !r62Settings.includes('暂无节假日缓存")\n            return@OrbitGlassHeaderPage') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62HolidayEmptyUiTest.kt')));
const r62Overlay = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/components/OrbitOverlay.kt');
check('第六十二轮：Toast 动作防抖与退场窗动作失效',
  r62Overlay.includes('now - lastActionAtMs in 0 until 400L') &&
  r62Overlay.includes('if (toast == null) return@TextButton') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62ToastActionGuardUiTest.kt')));

// 第六十二轮：共用弹层确认钮退场窗提交闸
const r62Sheets = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/OrbitSheets.kt');
const r62Quick = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt');
const r62Plan = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/PlanDaySheet.kt');
const r62Backup = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/BackupScreen.kt');
check('第六十二轮：日期/时长/排程作息/标签/备份恢复确认退场窗提交闸',
  r62Sheets.includes('OrbitSheet(title = "选择日期", onDismiss = { if (!submitted) overlay.dismiss() })') &&
  r62Sheets.includes('if (submitted) return@OrbitPrimaryButton') &&
  (r62Sheets.match(/onDismiss = \{ if \(!submitted\) overlay\.dismiss\(\) \}/g) || []).length >= 2 &&
  r62Quick.includes('OrbitSheet(title = "预计时长", onDismiss = { if (!submitted) overlay.dismiss() })') &&
  r62Plan.includes('onDismiss = { if (!submitted) overlay.dismiss() }') &&
  /enabled = !submitted,\s*onClick = \{\s*if \(submitted\) return@OrbitPrimaryButton\s*state\.repo\.setDayPlanPrefs\(draft\)/.test(r62Plan) &&
  r62Settings.includes('enabled = name.isNotBlank() && !submitted') &&
  r62Backup.includes('enabled = remaining <= 0 && !submitted') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round62SheetGateUiTest.kt')));

// 第六十三轮：编辑操作预览行窄屏（320dp）启用全部档位时横向滚动不越出卡片
const r63Settings = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SettingsScreens.kt');
check('第六十三轮：编辑操作预览行窄屏启用全部档位时横向滚动不越出卡片',
  r63Settings.includes('.testTag("quick-actions-preview")') &&
  r63Settings.includes('.horizontalScroll(rememberScrollState()),') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round63QuickActionsPreviewUiTest.kt')));

// 第六十三轮：快速添加工具栏（工具档/更多/创建）桌面悬停与焦点环反馈
const r63QuickAdd = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/sheets/QuickAddSheet.kt');
check('第六十三轮：快速添加工具栏工具档/更多/创建按钮补齐悬停焦点环与按压高亮',
  (r63QuickAdd.match(/\.orbitPressHighlight\(/g) || []).length >= 3 &&
  (r63QuickAdd.match(/\.orbitHoverFocusRing\(/g) || []).length >= 3 &&
  r63QuickAdd.includes('orbitPressHighlight(moreInteraction, CircleShape)') &&
  r63QuickAdd.includes('orbitHoverFocusRing(sendInteraction, cornerRadius = 20.dp)') &&
  r63QuickAdd.includes('orbitPressHighlight(interaction, shape)') &&
  r63QuickAdd.includes('orbitClickable(onClick = onClick, role = Role.Button, interactionSource = interaction)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round63QuickAddHoverUiTest.kt')));

// 第六十三轮：屏幕级剩余可点行/控件补齐悬停焦点环与按压高亮
const r63About = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/AboutScreens.kt');
const r63Views = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/TaskViews.kt');
const r63Stats = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/StatsScreen.kt');
const r63Matrix = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/MatrixScreen.kt');
check('第六十三轮：关于列表/表格排序与加载更多/统计年份/四象限星标补齐悬停焦点环',
  (r63About.match(/orbitHoverFocusRing\(interaction, shape\)/g) || []).length >= 3 &&
  r63About.includes('onClick = { state.navigate(Screen.ChangelogDetail(entry.version)) }') &&
  r63About.includes('onClick = { state.navigate(Screen.OssDetail(component.name)) }') &&
  r63About.includes('onClick = { state.navigate(Screen.LicenseDetail(license.spdx)) }') &&
  r63Views.includes('orbitPressHighlight(interaction, OrbitShapes.small)') &&
  /orbitClickable\([\s\S]{0,120}onSort\(column\)[\s\S]{0,120}role = Role\.Button/.test(r63Views) &&
  r63Stats.includes('orbitHoverFocusRing(interaction, cornerRadius = 6.dp)') &&
  r63Stats.includes('orbitClickable(onClick = { onYearChange(y) }, interactionSource = interaction)') &&
  r63Matrix.includes('orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)') &&
  r63Matrix.includes('orbitHoverFocusRing(starInteraction, cornerRadius = 16.dp)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round63ScreenHoverUiTest.kt')));

// 第六十三轮：搜索/回收站/保存筛选器/设置色板补齐悬停焦点环与按压高亮
const r63Search = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SearchTrashScreens.kt');
const r63Saved = read('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/ui/screens/SavedFiltersScreen.kt');
check('第六十三轮：搜索最近历史/结果行/回收站恢复删除/保存筛选器行/设置色板补齐悬停焦点环',
  (r63Search.match(/orbitHoverFocusRing\(/g) || []).length >= 7 &&
  /orbitClickable\([\s\S]{0,120}state\.clearRecentSearches\(\)[\s\S]{0,80}interactionSource = clearInteraction/.test(r63Search) &&
  r63Search.includes('orbitClickable(onClick = { query = term }, interactionSource = termInteraction)') &&
  r63Search.includes('orbitHoverFocusRing(restoreInteraction, CircleShape)') &&
  r63Search.includes('orbitHoverFocusRing(deleteInteraction, CircleShape)') &&
  r63Saved.includes('orbitHoverFocusRing(interaction, OrbitShapes.small)') &&
  /orbitClickable\([\s\S]{0,120}state\.openTask\(task\.id\)[\s\S]{0,80}interactionSource = interaction/.test(r63Saved) &&
  r63Settings.includes('orbitHoverFocusRing(noColorInteraction, CircleShape)') &&
  r63Settings.includes('orbitHoverFocusRing(customInteraction, CircleShape)') &&
  r63Settings.includes('orbitHoverFocusRing(colorInteraction, CircleShape)') &&
  existsSync(join(appRoot, 'composeApp/src/desktopTest/kotlin/cn/wait/orbit/cmp/Round63SearchHoverUiTest.kt')));

console.log(failures === 0
  ? '\nPARITY_OK：功能面与依赖口径全部通过'
  : `\nPARITY_FAIL：${failures} 项不通过`);
process.exit(failures === 0 ? 0 : 1);
