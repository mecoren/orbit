// 设置页：外观 / 通知 / 云同步 / 全量备份 / 数据导入导出 / 模板 / 筛选器 / 标签 / 归档项目 / 关于。
// 全部走 app/kit 的 nsh 原语，业务调用经 store 的 JSON 路由（不碰数据库）。
import { appInfo, effect, linkedSignal, signal, Text, token, View } from "nsh";
import {
  Button,
  Card,
  Checkbox,
  ColorPalette,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  Icon,
  IconButton,
  ProgressIndicator,
  UiText,
  ScrollArea,
  SettingsTitle,
  PreferenceSwitch,
  Tab,
  TabRow,
  TextField,
} from "./kit";
import { checkForUpdate, promptForUpdate } from "nsh/updater";
import { buildFilterConditions, parseDateInputMs, projectSummary } from "./filterform";
import { formatClockMs, syncLedgerModules } from "./syncledger";
import { syncProgressLabel, syncProgressValue } from "./syncprogress";
import {
  syncHistoryCounts,
  syncHistoryDuration,
  syncHistoryStatusKind,
  syncHistoryStatusLabel,
  syncHistoryTypeLabel,
} from "./syncstatus";
import { THEME_PRESETS } from "./themepresets";
import { BACKUP_TABLE_LABELS, orderedTableCounts, sampleTaskTitles } from "./backuppreview";
import {
  accentColor,
  activeCustomTheme,
  addCustomTheme,
  appearanceMode,
  applyCustomTheme,
  clearThemePreset,
  customThemeId,
  customThemes,
  deleteCustomTheme,
  setThemePreset,
  themePresetId,
  applySavedFilter,
  applyTemplate,
  archivedProjects,
  autoStartBusy,
  autoStartEnabled,
  autoStartSupported,
  backupPrefs,
  backups,
  changelog,
  clearNotifications,
  createBackup,
  dataDir,
  csvImportLimits,
  deleteBackup,
  deleteSavedFilter,
  deleteTemplate,
  disconnectSync,
  exportIcs,
  exportPlaintext,
  formatBytes,
  FONT_SIZE_LABELS,
  FONT_WEIGHT_LABELS,
  fontSizeLevel,
  fontWeightLevel,
  initSyncPassword,
  importBusy,
  importProgress,
  cancelCsvImport,
  cancelSync,
  deleteProject,
  keyMismatch,
  lockSyncCrypto,
  rekeyCloud,
  syncHistoryScope,
  syncRunning,
  upgradeSyncV2,
  loadAutoStart,
  layout,
  loadBackups,
  loadChangelog,
  loadCloudBackups,
  loadConflicts,
  loadDiagnostics,
  loadDigestPrefs,
  loadHolidays,
  loadNotifications,
  loadOssComponents,
  loadSyncHistory,
  loadSyncState,
  notifications,
  ossComponents,
  notifyEnabled,
  quickAddHotkeyRegistered,
  parseFilterConditionsSafe,
  parseTemplate,
  pickBackupFilePath,
  pickCsvFile,
  previewBackup,
  previewCsv,
  refresh,
  request,
  restoreBackup,
  restoreProject,
  runSyncNow,
  saveBackupPrefs,
  saveSavedFilter,
  saveSync,
  saveTemplate,
  savedFilters,
  setAccentColor,
  setAppearance,
  setAutoStart,
  setFontSizeLevel,
  setFontWeightLevel,
  setLayoutMode,
  settingsSection,
  setNotifyEnabled,
  setDescPreviewEnabled,
  descPreviewEnabled,
  setConstantReminderDefaultMinutes,
  constantReminderDefaultMinutes,
  setShowDone,
  setSidebarCollapsed,
  showDone,
  showToast,
  sidebarCollapsed,
  startCsvImport,
  statsYear,
  syncBusy,
  syncConfig,
  syncCrypto,
  syncProgress,
  syncHistory,
  syncState,
  loadSyncLedger,
  templates,
  testSync,
  unlockSyncPassword,
  updateProject,
  projects,
  projectScopeMap,
  labels,
} from "./store";
import type {
  LayoutKey,
  SavedFilterConditions,
  SettingsSectionKey,
  SyncConfigInput,
  TemplatePayload,
} from "./store";
import type {
  BackupEntry,
  BackupPrefs,
  BackupPreview,
  Label,
  Project,
  SavedFilter,
  Template,
} from "./types";
import { formatDateTime, PRIORITY_LABEL } from "./format";
import { PROJECT_COLORS } from "./dialogs";
import { SHORTCUT_GROUPS, SHORTCUT_PLATFORM_NOTE } from "./shortcuts";
import {
  CalendarSection,
  CloudBackupSection,
  ConflictSection,
  DiagnosticsSection,
  DigestSection,
  ReviewSection,
  SecuritySection,
  SyncRecoverySection,
} from "./settings_advanced";

const INTERVAL_OPTIONS = [0, 15, 30, 60, 120, 360];
const TIMEOUT_OPTIONS = [15, 30, 60, 120];
const FONT_SIZE_OPTIONS = FONT_SIZE_LABELS.map((label, level) => ({ label, level }));
const FONT_WEIGHT_OPTIONS = FONT_WEIGHT_LABELS.map((label, level) => ({ label, level }));

function Row(props: { title: string; summary?: string; children?: unknown }) {
  return (
    <View class="min-h-[68px] py-[10px] flex-row items-center gap-[10px] px-[16px]">
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[15px] text-foreground">{props.title}</Text>
        <If when={props.summary != null}>
          <Text class="text-[12px] text-muted-foreground">{props.summary}</Text>
        </If>
      </View>
      {props.children as never}
    </View>
  );
}

// ══════════════ 外观 ══════════════

function AppearanceSection() {
  const customOpen = signal(false);
  const customName = signal("");
  const customAccent = signal("#0ea5e9");
  const customMode = signal<"light" | "dark">("dark");
  const presetSelected = (id: string) =>
    customThemeId() == null && themePresetId() === id;
  const openCustomCreate = () => {
    customName.set("");
    customAccent.set("#0ea5e9");
    customMode.set("dark");
    customOpen.set(true);
  };
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="外观" />
      <Card>
        <View class="p-[12px] flex-col gap-[8px]">
          <TabRow
            variant="contour"
            value={appearanceMode()}
            accessibilityLabel="主题"
            onChange={(e) => {
              setAppearance(e.value as "system" | "light" | "dark");
              // 切回跟随系统/浅/深时退出预设与自定义主题（预设/自定义自带基底模式），保留强调色。
              if (customThemeId() != null || themePresetId() !== "default") {
                clearThemePreset();
              }
            }}
          >
            <Tab value="system">跟随系统</Tab>
            <Tab value="light">浅色</Tab>
            <Tab value="dark">深色</Tab>
          </TabRow>
        </View>
        <DropdownMenu
          trigger={
            <Row title="字号" summary="全局文字五档（几何不缩放）">
              <Text class="text-[12px] text-muted-foreground">
                {FONT_SIZE_LABELS[fontSizeLevel()]}
              </Text>
              <Icon name="ChevronRight" size="xs" />
            </Row>
          }
        >
          <Each of={FONT_SIZE_OPTIONS} key={(item) => item.label}>
            {(item) => (
              <DropdownMenuItem
                checked={fontSizeLevel() === item().level}
                onSelect={() => setFontSizeLevel(item().level)}
              >
                {item().label}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <DropdownMenu
          trigger={
            <Row title="字重" summary="全局基础字重五档">
              <Text class="text-[12px] text-muted-foreground">
                {FONT_WEIGHT_LABELS[fontWeightLevel()]}
              </Text>
              <Icon name="ChevronRight" size="xs" />
            </Row>
          }
        >
          <Each of={FONT_WEIGHT_OPTIONS} key={(item) => item.label}>
            {(item) => (
              <DropdownMenuItem
                checked={fontWeightLevel() === item().level}
                onSelect={() => setFontWeightLevel(item().level)}
              >
                {item().label}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <View class="p-[12px] flex-col gap-[10px]">
          <View class="flex-row items-center justify-between gap-[8px]">
            <UiText textType="body2">强调色</UiText>
            <View class="flex-row items-center gap-[8px]">
              <View
                class="w-[18px] h-[18px] rounded-full border border-border"
                style={{ backgroundColor: accentColor() ?? "transparent" }}
              />
              <UiText textType="footnote1" tone="muted">
                {accentColor() ?? "跟随主题"}
              </UiText>
              <Button
                size="sm"
                disabled={accentColor() == null}
                onPress={() => setAccentColor(null)}
              >
                重置
              </Button>
            </View>
          </View>
          <ColorPalette
            value={accentColor() ?? undefined}
            showPreview
            showHex
            accessibilityLabel="强调色"
            onChange={(e) => setAccentColor(e.value.slice(0, 7))}
          />
        </View>
        {/* 主题预设（对齐 Tauri 5 套预设 + 默认 Apple token） */}
        <View class="p-[12px] border-t border-border flex-col gap-[8px]">
          <View class="flex-row items-center justify-between gap-[8px]">
            <UiText textType="body2">主题预设</UiText>
            <UiText textType="footnote1" tone="muted">
              {activeCustomTheme() != null
                ? `自定义 · ${activeCustomTheme()!.name}`
                : (THEME_PRESETS.find((row) => row.id === themePresetId())?.label ?? "默认")}
            </UiText>
          </View>
          <View class="flex-row flex-wrap gap-[8px]">
            <View
              role="button"
              accessibilityLabel="主题预设 默认"
              accessibilityState={{ selected: presetSelected("default") }}
              class={
                presetSelected("default")
                  ? "h-[32px] px-[10px] flex-row items-center gap-[6px] rounded-full border border-primary bg-accent"
                  : "h-[32px] px-[10px] flex-row items-center gap-[6px] rounded-full border border-border hover:bg-muted active:bg-muted"
              }
              onPress={() => setThemePreset("default")}
            >
              <View class="w-[12px] h-[12px] rounded-full border border-border bg-[#f3f4f6]" />
              <Text class="text-[12px] text-foreground">默认</Text>
            </View>
            <Each of={THEME_PRESETS} key={(preset) => preset.id}>
              {(preset) => (
                <View
                  role="button"
                  accessibilityLabel={`主题预设 ${preset().label}`}
                  accessibilityState={{ selected: presetSelected(preset().id) }}
                  class={
                    presetSelected(preset().id)
                      ? "h-[32px] px-[10px] flex-row items-center gap-[6px] rounded-full border border-primary bg-accent"
                      : "h-[32px] px-[10px] flex-row items-center gap-[6px] rounded-full border border-border hover:bg-muted active:bg-muted"
                  }
                  onPress={() => setThemePreset(preset().id)}
                >
                  <View class="w-[12px] h-[12px] rounded-full" style={{ backgroundColor: preset().accent }} />
                  <Text class="text-[12px] text-foreground">{preset().label}</Text>
                </View>
              )}
            </Each>
          </View>
        </View>
        {/* 自定义主题：名称 + 基底模式 + 强调色，可保存/应用/删除 */}
        <View class="p-[12px] border-t border-border flex-col gap-[8px]">
          <View class="flex-row items-center justify-between gap-[8px]">
            <UiText textType="body2">自定义主题</UiText>
            <Button size="sm" accessibilityLabel="添加自定义主题" onPress={openCustomCreate}>
              添加
            </Button>
          </View>
          <If when={customThemes().length === 0}>
            <UiText textType="footnote1" tone="muted">
              还没有自定义主题；可保存常用配色组合并一键切换。
            </UiText>
          </If>
          <Each of={customThemes()} key={(theme) => theme.id}>
            {(theme) => (
              <View class="h-[36px] flex-row items-center gap-[8px] px-[8px] rounded-[10px] border border-border">
                <View
                  class="w-[14px] h-[14px] rounded-full shrink-0"
                  style={{ backgroundColor: theme().accent }}
                />
                <Text class="flex-1 min-w-0 text-[13px] text-foreground line-clamp-1">
                  {theme().name}
                </Text>
                <Text class="text-[12px] text-muted-foreground">
                  {theme().mode === "light" ? "浅色" : "深色"}
                </Text>
                <Button
                  size="xs"
                  accessibilityLabel={`应用自定义主题 ${theme().name}`}
                  onPress={() => applyCustomTheme(theme().id)}
                >
                  应用
                </Button>
                <IconButton
                  icon="Delete"
                  size="xs"
                  accessibilityLabel={`删除自定义主题 ${theme().name}`}
                  onPress={() => deleteCustomTheme(theme().id)}
                />
              </View>
            )}
          </Each>
        </View>
      </Card>
      <Dialog
        open={customOpen()}
        title="添加自定义主题"
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => customOpen.set(e.open)}
        onConfirm={() => {
          if (!customName().trim()) return;
          addCustomTheme(customName(), customAccent(), customMode());
          customOpen.set(false);
        }}
      >
        <TextField
          label="名称"
          accessibilityLabel="自定义主题名称"
          value={customName()}
          onChange={(e) => customName.set(e.value)}
        />
        <View class="flex-col gap-[6px]">
          <UiText textType="body2" tone="secondary">
            基底模式
          </UiText>
          <TabRow
            variant="contour"
            value={customMode()}
            accessibilityLabel="自定义主题模式"
            onChange={(e) => customMode.set(e.value as "light" | "dark")}
          >
            <Tab value="light">浅色</Tab>
            <Tab value="dark">深色</Tab>
          </TabRow>
        </View>
        <ColorPalette
          value={customAccent()}
          rows={4}
          hueColumns={8}
          showPreview
          showHex
          accessibilityLabel="自定义主题强调色"
          onChange={(e) => customAccent.set(e.value.slice(0, 7))}
        />
      </Dialog>
    </View>
  );
}

// ══════════════ 待办 ══════════════

const LAYOUT_OPTIONS: { key: LayoutKey; label: string }[] = [
  { key: "list", label: "列表" },
  { key: "table", label: "表格" },
  { key: "board", label: "看板" },
  { key: "calendar", label: "日历" },
  { key: "matrix", label: "四象限" },
];

function layoutLabel() {
  return LAYOUT_OPTIONS.find((option) => option.key === layout())?.label ?? "列表";
}

export function TodoSection() {
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="待办" />
      <Card>
        <DropdownMenu
          trigger={
            <Row title="默认视图" summary="任务列表的呈现方式">
              <Text class="text-[12px] text-muted-foreground">{layoutLabel()}</Text>
              <Icon name="ChevronRight" size="xs" />
            </Row>
          }
        >
          <Each of={LAYOUT_OPTIONS} key={(option) => option.key}>
            {(option) => (
              <DropdownMenuItem
                checked={layout() === option().key}
                onSelect={() => setLayoutMode(option().key)}
              >
                {option().label}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <PreferenceSwitch
          title="折叠侧栏"
          summary="只保留 48 宽的图标栏"
          checked={sidebarCollapsed()}
          onChange={(e) => setSidebarCollapsed(e.checked)}
        />
        <PreferenceSwitch
          title="显示已完成任务"
          summary="列表底部显示已完成行"
          checked={showDone()}
          onChange={(e) => setShowDone(e.checked)}
        />
        <PreferenceSwitch
          title="描述悬停预览"
          summary="悬停任务行描述图标时预览 Markdown 描述"
          checked={descPreviewEnabled()}
          onChange={(e) => setDescPreviewEnabled(e.checked)}
        />
        <DropdownMenu
          trigger={
            <Row title="持续提醒默认间隔" summary="新建持续提醒时使用的默认间隔">
              <Text class="text-[12px] text-muted-foreground">
                {constantReminderDefaultMinutes()} 分钟
              </Text>
              <Icon name="ChevronRight" size="xs" />
            </Row>
          }
        >
          <Each of={[1, 5, 10, 15, 30, 60]} key={(minutes) => minutes}>
            {(minutes) => (
              <DropdownMenuItem
                checked={constantReminderDefaultMinutes() === minutes()}
                onSelect={() => setConstantReminderDefaultMinutes(minutes())}
              >
                {`${minutes()} 分钟`}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
      </Card>
      <LabelSection />
      <ProjectSection />
      <ReviewSection />
    </View>
  );
}

// ══════════════ 通知 ══════════════

function NotificationSection() {
  const confirmClear = signal(false);
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="通知" />
      <Card>
        <PreferenceSwitch
          title="系统通知"
          summary="任务提醒到期时弹系统通知（需系统授权）"
          checked={notifyEnabled()}
          onChange={(e) => void setNotifyEnabled(e.checked)}
        />
        <View class="h-[44px] flex-row items-center justify-end gap-[8px] px-[12px]">
          <Button size="sm" onPress={() => void loadNotifications()}>
            刷新历史
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={notifications().length === 0}
            onPress={() => confirmClear.set(true)}
          >
            清空通知历史
          </Button>
        </View>
        <Dialog
          open={confirmClear()}
          title="清空通知历史"
          summary="全部通知记录将被删除，无法恢复。"
          cancelText="取消"
          confirmText="清空"
          destructive
          onOpenChange={(e) => confirmClear.set(e.open)}
          onConfirm={() => {
            confirmClear.set(false);
            void clearNotifications();
          }}
        />
        <If when={notifications().length === 0}>
          <View class="px-[12px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              还没有通知记录
            </UiText>
          </View>
        </If>
        <Each of={notifications()} key={(row) => row.id}>
          {(row) => (
            <View class="px-[12px] py-[6px] flex-col gap-[2px] border-t border-border">
              <View class="flex-row items-center gap-[6px]">
                <Text class="flex-1 text-[12px] text-foreground">
                  {row().task_title || "任务"}
                </Text>
                <Text class="text-[12px] text-muted-foreground">
                  {formatDateTime(row().created_at)}
                </Text>
              </View>
              <Text class="text-[12px] text-muted-foreground">
                {row().kind === "reminder_due"
                  ? "提醒到期"
                  : row().kind === "snooze"
                    ? "已推迟"
                    : row().kind === "complete"
                      ? "已完成"
                      : row().kind === "digest"
                        ? "每日摘要"
                        : row().kind === "boot_skip"
                          ? "启动跳过"
                          : row().kind}
              </Text>
            </View>
          )}
        </Each>
      </Card>
    </View>
  );
}

// ══════════════ 云同步 ══════════════

function SyncSection() {
  // 表单草稿跟随已保存配置重算（linkedSignal），用户编辑后保持到下次配置更新。
  const engine = linkedSignal<"webdav" | "s3">(() => syncConfig()?.engine ?? "webdav");
  const endpoint = linkedSignal(() => syncConfig()?.endpoint ?? "");
  const bucket = linkedSignal(() => syncConfig()?.bucket ?? "");
  const region = linkedSignal(() => syncConfig()?.region ?? "");
  const username = linkedSignal(() => syncConfig()?.username ?? "");
  const password = linkedSignal(() => {
    syncConfig();
    return "";
  });
  const sessionToken = linkedSignal(() => {
    syncConfig();
    return "";
  });
  const basePath = linkedSignal(() => syncConfig()?.base_path ?? "orbit");
  const interval = linkedSignal(() => syncConfig()?.interval_minutes ?? 0);
  const timeout = linkedSignal(() => syncConfig()?.timeout_seconds ?? 30);
  const autoSync = linkedSignal(() => syncConfig()?.auto_sync_enabled ?? true);
  const syncOnChange = linkedSignal(() => syncConfig()?.sync_on_change ?? false);
  const skipTls = linkedSignal(() => syncConfig()?.skip_tls_verify ?? false);
  const cryptoPassword = signal("");
  const upgradeOpen = signal(false);
  const upgradePassword = signal("");
  const confirmDisconnect = signal(false);
  const ledgerOpen = signal(false);

  const draft = (): SyncConfigInput => ({
    engine: engine(),
    endpoint: endpoint(),
    bucket: bucket(),
    region: region(),
    username: username(),
    password: password(),
    base_path: basePath(),
    interval_minutes: interval(),
    auto_sync_enabled: autoSync(),
    sync_on_change: syncOnChange(),
    skip_tls_verify: skipTls(),
    timeout_seconds: timeout(),
    ...(sessionToken().trim() !== "" ? { session_token: sessionToken() } : {}),
  });

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="云同步" />
      <Card>
        <View class="flex-col gap-[4px]">
          <View class="p-[16px] pb-[8px] flex-row items-center gap-[8px]">
            <UiText textType="body2" class="flex-1">
              同步加密
            </UiText>
            <UiText textType="body2" tone={syncCrypto().unlocked ? "primary" : "muted"}>
              {syncCrypto().hasPassword
                ? syncCrypto().unlocked
                  ? `已解锁${syncCrypto().version === "v1" ? " · v1" : ""}`
                  : "已设置，未解锁"
                : "未设置"}
            </UiText>
          </View>
          <If when={!syncCrypto().hasPassword}>
            <View class="px-[16px] pb-[8px] flex-row items-center gap-[8px]">
              <View class="flex-1">
                <TextField
                  label="同步密码"
                  masked
                  value={cryptoPassword()}
                  onChange={(e) => cryptoPassword.set(e.value)}
                />
              </View>
              <Button
                size="sm"
                variant="primary"
                onPress={() => {
                  if (!cryptoPassword().trim()) return;
                  void initSyncPassword(cryptoPassword());
                  cryptoPassword.set("");
                }}
              >
                设置密码
              </Button>
            </View>
          </If>
          <If when={syncCrypto().hasPassword && !syncCrypto().unlocked}>
            <View class="px-[16px] pb-[8px] flex-row items-center gap-[8px]">
              <View class="flex-1">
                <TextField
                  label="同步密码"
                  masked
                  value={cryptoPassword()}
                  onChange={(e) => cryptoPassword.set(e.value)}
                />
              </View>
              <Button
                size="sm"
                variant="primary"
                onPress={() => {
                  if (!cryptoPassword().trim()) return;
                  void unlockSyncPassword(cryptoPassword());
                  cryptoPassword.set("");
                }}
              >
                解锁
              </Button>
              <Button size="sm" onPress={() => lockSyncCrypto()}>
                锁定
              </Button>
            </View>
          </If>
          <If when={syncCrypto().unlocked && syncCrypto().version === "v1"}>
            <View class="px-[16px] pb-[8px] flex-row items-center gap-[8px]">
              <UiText textType="footnote2" tone="muted" class="flex-1">
                v1 密钥需分发票据；升级 v2 后同密码跨设备确定性派生（会全量重传云端）。
              </UiText>
              <Button size="sm" onPress={() => upgradeOpen.set(true)}>
                升级 v2
              </Button>
            </View>
          </If>
          <If when={keyMismatch()}>
            <View class="mx-[16px] mb-[8px] p-[12px] rounded-[16px] border border-destructive/40 bg-destructive/5 flex-col gap-[6px]">
              <Text class="text-[13px] font-semibold text-destructive">同步密钥不匹配</Text>
              <Text class="text-[12px] text-muted-foreground">
                云端数据由另一把 Data Key 加密。可在下方「同步恢复」导入密钥包，或以本机为准重加密云端。
              </Text>
              <View class="flex-row gap-[8px]">
                <Button size="sm" variant="destructive" onPress={() => void rekeyCloud()}>
                  以本机为准重加密
                </Button>
                <Button size="sm" onPress={() => keyMismatch.set(false)}>
                  稍后处理
                </Button>
              </View>
            </View>
          </If>

          <DropdownMenu
            trigger={
              <Row title="引擎" summary={engine() === "webdav" ? "WebDAV" : "S3 兼容存储（含阿里云 OSS）"}>
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <DropdownMenuItem checked={engine() === "webdav"} onSelect={() => engine.set("webdav")}>
              WebDAV
            </DropdownMenuItem>
            <DropdownMenuItem checked={engine() === "s3"} onSelect={() => engine.set("s3")}>
              S3 兼容存储
            </DropdownMenuItem>
          </DropdownMenu>

          <View class="px-[16px] pb-[8px] flex-col gap-[8px]">
            <TextField
              label={engine() === "s3" ? "Endpoint（OSS 可填 oss-cn-*.aliyuncs.com）" : "服务器地址"}
              placeholder={engine() === "s3" ? "https://s3.example.com" : "https://dav.example.com"}
              value={endpoint()}
              onChange={(e) => endpoint.set(e.value)}
            />
            <If when={engine() === "s3"}>
              <TextField label="存储桶" value={bucket()} onChange={(e) => bucket.set(e.value)} />
              <TextField label="区域" value={region()} onChange={(e) => region.set(e.value)} />
            </If>
            <TextField
              label={engine() === "s3" ? "Access Key" : "用户名"}
              value={username()}
              onChange={(e) => username.set(e.value)}
            />
            <TextField
              label={engine() === "s3" ? "Secret Key" : "密码"}
              masked
              placeholder={syncConfig()?.password_set ? "已保存（留空沿用）" : ""}
              value={password()}
              onChange={(e) => password.set(e.value)}
            />
            <If when={engine() === "s3"}>
              <TextField
                label="Session Token（STS 临时凭证，可选）"
                masked
                placeholder={syncConfig()?.session_token_set ? "已保存（留空沿用）" : ""}
                value={sessionToken()}
                onChange={(e) => sessionToken.set(e.value)}
              />
            </If>
            <TextField
              label="云端根路径"
              value={basePath()}
              onChange={(e) => basePath.set(e.value)}
            />
          </View>

          <DropdownMenu
            trigger={
              <Row
                title="自动同步"
                summary={interval() === 0 ? "仅手动" : `每 ${interval()} 分钟`}
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <Each of={INTERVAL_OPTIONS} key={(mins) => mins}>
              {(mins) => (
                <DropdownMenuItem checked={interval() === mins()} onSelect={() => interval.set(mins())}>
                  {mins() === 0 ? "仅手动" : `每 ${mins()} 分钟`}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={<Row title="请求超时" summary={`${timeout()} 秒`}><Icon name="ChevronRight" size="xs" /></Row>}
          >
            <Each of={TIMEOUT_OPTIONS} key={(secs) => secs}>
              {(secs) => (
                <DropdownMenuItem checked={timeout() === secs()} onSelect={() => timeout.set(secs())}>
                  {secs()} 秒
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <PreferenceSwitch
            title="修改后自动同步"
            summary="本地编辑后 5 秒防抖同步"
            checked={syncOnChange()}
            onChange={(e) => syncOnChange.set(e.checked)}
          />
          <PreferenceSwitch
            title="跳过 TLS 校验"
            summary="仅自签名证书时开启"
            checked={skipTls()}
            onChange={(e) => skipTls.set(e.checked)}
          />
          <PreferenceSwitch
            title="启用自动同步"
            checked={autoSync()}
            onChange={(e) => autoSync.set(e.checked)}
          />

          <View class="px-[16px] py-[10px] flex-row flex-wrap items-center gap-[8px]">
            <Button size="sm" variant="primary" disabled={syncBusy()} onPress={() => void saveSync(draft())}>
              保存配置
            </Button>
            <Button size="sm" disabled={syncBusy()} onPress={() => void testSync(draft())}>
              测试连接
            </Button>
            <Button
              size="sm"
              disabled={syncBusy() || !syncConfig()}
              busy={syncRunning()}
              onPress={() => void runSyncNow()}
            >
              {syncRunning() ? "同步中…" : "立即同步"}
            </Button>
            <If when={syncRunning()}>
              <Button size="sm" variant="destructive" onPress={() => void cancelSync()}>
                取消同步
              </Button>
            </If>
            <Button
              size="sm"
              disabled={syncBusy() || !syncConfig()}
              onPress={() => void runSyncNow(false, "push_only")}
            >
              仅推送
            </Button>
            <Button
              size="sm"
              disabled={syncBusy() || !syncConfig()}
              onPress={() => void runSyncNow(false, "pull_then_push")}
            >
              先拉后推
            </Button>
            <Button
              size="sm"
              disabled={syncBusy() || !syncConfig()}
              onPress={() => void runSyncNow(false, "force")}
            >
              强制同步
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={syncBusy() || !syncConfig()}
              onPress={() => confirmDisconnect.set(true)}
            >
              断开同步
            </Button>
          </View>
          <If when={syncRunning()}>
            <View testID="sync-progress" class="px-[16px] pb-[12px] flex-col gap-[6px]">
              <View class="flex-row items-center gap-[8px]">
                <Text class="flex-1 text-[12px] text-muted-foreground">
                  {syncProgressLabel(syncProgress(), true)}
                </Text>
                <Text class="text-[12px] text-muted-foreground">
                  {syncProgress().percent}%
                </Text>
              </View>
              <ProgressIndicator variant="linear" value={syncProgressValue(syncProgress())} />
            </View>
          </If>
        </View>
      </Card>

      <If when={syncConfig() != null}>
        <Card>
          <View class="p-[16px] flex-col gap-[8px]">
            <View
              class="flex-row items-center gap-[8px]"
              role="button"
              accessibilityLabel="同步账本"
              onPress={() => {
                ledgerOpen.set(!ledgerOpen());
                if (ledgerOpen()) void loadSyncLedger();
              }}
            >
              <UiText textType="body2" class="flex-1">
                同步账本
              </UiText>
              <Text class="text-[12px] text-muted-foreground">桶指纹与水位线（排障用）</Text>
              <Icon name={ledgerOpen() ? "ChevronUp" : "ChevronDown"} size="xs" />
            </View>
            <If when={ledgerOpen()}>
              <If when={syncState() == null}>
                <Text class="text-[12px] text-muted-foreground">
                  暂无同步账本（完成一次同步后自动更新）
                </Text>
              </If>
              <If when={syncState() != null}>
                <View class="flex-col gap-[4px]">
                  <Text class="text-[12px] text-muted-foreground">
                    上次同步：
                    {syncState()!.last_synced_at
                      ? formatDateTime(syncState()!.last_synced_at!)
                      : "—"}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    推送水位线：{formatClockMs(syncState()!.last_pushed_clock_ms)}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    拉取水位线：{formatClockMs(syncState()!.last_synced_clock_ms)}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    远端清单：
                    {(syncState()!.manifest_epoch ?? 0) > 0
                      ? `epoch ${syncState()!.manifest_epoch}`
                      : "未建立"}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    本机设备：{syncState()!.device_id || "—"}
                  </Text>
                  <Each
                    of={syncLedgerModules(syncState()!.remote_tables ?? {})}
                    key={(row) => row.table}
                  >
                    {(row) => (
                      <View class="flex-col gap-[1px] pt-[4px]">
                        <Text class="text-[12px] text-foreground">
                          远端数据桶 · {row().table}（{row().buckets} 桶）
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">
                          {row().entries.map((entry) => `${entry.key}:${entry.fp}`).join("  ")}
                        </Text>
                      </View>
                    )}
                  </Each>
                  <Each
                    of={syncLedgerModules(syncState()!.remote_tombstones ?? {})}
                    key={(row) => `t:${row.table}`}
                  >
                    {(row) => (
                      <View class="flex-col gap-[1px] pt-[4px]">
                        <Text class="text-[12px] text-foreground">
                          远端墓碑桶 · {row().table}（{row().buckets} 桶）
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">
                          {row().entries.map((entry) => `${entry.key}:${entry.fp}`).join("  ")}
                        </Text>
                      </View>
                    )}
                  </Each>
                  <Text class="text-[12px] text-muted-foreground">
                    指纹 = 桶内数据（按 uuid 排序、排除时间戳与自增 id）的 sha256 前 8 位；两台设备同一桶指纹相同即内容一致。
                  </Text>
                </View>
              </If>
            </If>
          </View>
        </Card>
        <Card>
          <View class="p-[16px] flex-col gap-[8px]">
            <View class="flex-row items-center gap-[8px]">
              <UiText textType="body2" class="flex-1">
                同步历史
              </UiText>
              <Each of={["all", "incremental", "push_only", "pull_only"]} key={(scope) => scope}>
                {(scope) => (
                  <Button
                    size="xs"
                    variant={syncHistoryScope() === scope() ? "primary" : "default"}
                    selected={syncHistoryScope() === scope()}
                    onPress={() => void loadSyncHistory(scope())}
                  >
                    {scope() === "all" ? "全部" : syncHistoryTypeLabel(scope())}
                  </Button>
                )}
              </Each>
            </View>
            <If when={syncHistory().length === 0}>
              <Text class="text-[12px] text-muted-foreground">还没有同步记录</Text>
            </If>
            <Each of={syncHistory()} key={(row) => row.id}>
              {(row) => (
                <View class="flex-row items-center gap-[6px]">
                  <View
                    class="w-[6px] h-[6px] shrink-0 rounded-full"
                    accessibilityLabel={syncHistoryStatusLabel(row().status)}
                    style={{
                      backgroundColor:
                        syncHistoryStatusKind(row().status) === "success"
                          ? token("success")
                          : syncHistoryStatusKind(row().status) === "cancelled"
                            ? token("muted-foreground")
                            : token("destructive"),
                    }}
                  />
                  <Text class="w-[64px] shrink-0 text-[12px] text-muted-foreground">
                    {syncHistoryTypeLabel(row().sync_type)}
                  </Text>
                  <Text
                    class="flex-1 min-w-0 text-[12px] text-muted-foreground"
                    accessibilityLabel={`${syncHistoryStatusLabel(row().status)} ${formatDateTime(
                      row().started_at,
                    )}`}
                  >
                    {formatDateTime(row().started_at)}
                    {syncHistoryDuration(row()) ? ` · ${syncHistoryDuration(row())}` : ""}
                  </Text>
                  <Text class="shrink-0 text-[12px] text-muted-foreground">
                    {syncHistoryCounts(row())}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </Card>
      </If>

      <Dialog
        open={confirmDisconnect()}
        title="断开云同步"
        summary="断开后本机配置被移除，云端数据保留；重新配置并同步可续用。"
        cancelText="取消"
        confirmText="断开"
        destructive
        onOpenChange={(e) => confirmDisconnect.set(e.open)}
        onConfirm={() => {
          confirmDisconnect.set(false);
          void disconnectSync();
        }}
      />
      <Dialog
        open={upgradeOpen()}
        title="升级到 v2 密钥方案"
        summary="验证同步密码后升级本机密钥并全量重传云端。迁移期间请勿在其他设备同步。"
        cancelText="取消"
        confirmText="升级并重传"
        destructive
        onOpenChange={(e) => {
          upgradeOpen.set(e.open);
          if (!e.open) upgradePassword.set("");
        }}
        onConfirm={() => {
          if (!upgradePassword().trim()) return;
          upgradeOpen.set(false);
          void upgradeSyncV2(upgradePassword());
          upgradePassword.set("");
        }}
      >
        <TextField
          label="同步密码"
          masked
          value={upgradePassword()}
          onChange={(e) => upgradePassword.set(e.value)}
        />
      </Dialog>
    </View>
  );
}

// ══════════════ 全量备份 ══════════════

function BackupSection() {
  const previewOpen = signal(false);
  const preview = signal<BackupPreview | null>(null);
  const previewPath = signal("");
  const confirmRestore = signal(false);
  const restoreIgnore = signal(false);
  const confirmDeleteBackup = signal<BackupEntry | null>(null);

  const openPreview = async (entry: BackupEntry) => {
    const result = await previewBackup(entry.file_path);
    if (!result) return;
    preview.set(result);
    previewPath.set(entry.file_path);
    restoreIgnore.set(false);
    previewOpen.set(true);
  };

  const patchPrefs = (patch: Partial<BackupPrefs>) => {
    const current = backupPrefs();
    if (current) void saveBackupPrefs({ ...current, ...patch });
  };
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="备份与恢复" />
      <Card>
        <If when={backupPrefs() != null}>
          <PreferenceSwitch
            title="本地备份"
            summary="同步前自动写一份 .orfullsync 安全副本"
            checked={backupPrefs()?.local_backup_enabled ?? true}
            onChange={(e) => patchPrefs({ local_backup_enabled: e.checked })}
          />
          <PreferenceSwitch
            title="云端副本"
            summary="备份时同时上传到已配置的云同步"
            checked={backupPrefs()?.cloud_backup_enabled ?? true}
            onChange={(e) => patchPrefs({ cloud_backup_enabled: e.checked })}
          />
          <PreferenceSwitch
            title="仅保留最新备份"
            summary="新备份成功后删除旧备份"
            checked={backupPrefs()?.keep_latest ?? false}
            onChange={(e) => patchPrefs({ keep_latest: e.checked })}
          />
          <DropdownMenu
            trigger={
              <Row title="自动备份" summary={scheduleSummary(backupPrefs())}>
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <Each of={SCHEDULE_OPTIONS} key={(item) => item.key}>
              {(item) => (
                <DropdownMenuItem
                  checked={backupPrefs()?.schedule_type === item().key}
                  onSelect={() => patchPrefs({ schedule_type: item().key })}
                >
                  {item().label}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <If when={backupPrefs()?.schedule_type === "hourly"}>
            <DropdownMenu
              trigger={
                <Row title="分钟" summary={`第 ${backupPrefs()?.schedule_minute ?? 0} 分`}>
                  <Icon name="ChevronRight" size="xs" />
                </Row>
              }
            >
              <Each of={[0, 15, 30, 45]} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={backupPrefs()?.schedule_minute === minute()}
                    onSelect={() => patchPrefs({ schedule_minute: minute() })}
                  >
                    第 {minute()} 分
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
          </If>
          <If
            when={
              backupPrefs() != null &&
              ["daily", "weekly", "monthly", "yearly"].includes(backupPrefs()!.schedule_type)
            }
          >
            <View class="px-[16px] py-[8px]">
              <TextField
                label="时刻（HH:mm）"
                value={backupPrefs()?.schedule_time ?? "03:00"}
                onChange={(e) => {
                  const current = backupPrefs();
                  if (current) backupPrefs.set({ ...current, schedule_time: e.value });
                }}
                onSubmit={(e) => patchPrefs({ schedule_time: e.value.trim() || "03:00" })}
              />
            </View>
          </If>
          <If when={backupPrefs()?.schedule_type === "weekly"}>
            <DropdownMenu
              trigger={
                <Row
                  title="星期"
                  summary={WEEKDAY_CN[backupPrefs()?.schedule_weekday ?? 0] ?? "周日"}
                >
                  <Icon name="ChevronRight" size="xs" />
                </Row>
              }
            >
              <Each of={[1, 2, 3, 4, 5, 6, 0]} key={(weekday) => weekday}>
                {(weekday) => (
                  <DropdownMenuItem
                    checked={backupPrefs()?.schedule_weekday === weekday()}
                    onSelect={() => patchPrefs({ schedule_weekday: weekday() })}
                  >
                    {WEEKDAY_CN[weekday()]}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
          </If>
          <If when={backupPrefs()?.schedule_type === "monthly" || backupPrefs()?.schedule_type === "yearly"}>
            <DropdownMenu
              trigger={
                <Row
                  title="日期"
                  summary={`每月 ${backupPrefs()?.schedule_day_of_month ?? 1} 日`}
                >
                  <Icon name="ChevronRight" size="xs" />
                </Row>
              }
            >
              <Each of={Array.from({ length: 28 }, (_, index) => index + 1)} key={(day) => day}>
                {(day) => (
                  <DropdownMenuItem
                    checked={backupPrefs()?.schedule_day_of_month === day()}
                    onSelect={() => patchPrefs({ schedule_day_of_month: day() })}
                  >
                    {day()} 日
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
          </If>
          <If when={backupPrefs()?.schedule_type === "yearly"}>
            <DropdownMenu
              trigger={
                <Row title="月份" summary={`${backupPrefs()?.schedule_month ?? 1} 月`}>
                  <Icon name="ChevronRight" size="xs" />
                </Row>
              }
            >
              <Each of={Array.from({ length: 12 }, (_, index) => index + 1)} key={(month) => month}>
                {(month) => (
                  <DropdownMenuItem
                    checked={backupPrefs()?.schedule_month === month()}
                    onSelect={() => patchPrefs({ schedule_month: month() })}
                  >
                    {month()} 月
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
          </If>
          <Row
            title="上次自动备份"
            summary={
              (backupPrefs()?.last_backup_at ?? 0) > 0
                ? formatDateTime(backupPrefs()!.last_backup_at * 1000)
                : "从未执行"
            }
          />
          <Row
            title="下次自动备份"
            summary={
              (backupPrefs()?.next_backup_at ?? 0) > 0
                ? formatDateTime(backupPrefs()!.next_backup_at * 1000)
                : "未安排"
            }
          />
        </If>
        <If when={!syncCrypto().unlocked}>
          <View class="px-[16px] pb-[6px]">
            <UiText textType="footnote2" tone="muted">
              备份使用同步密码加密：请先在「云同步」区设置并解锁同步密码。
            </UiText>
          </View>
        </If>
        <View class="h-[48px] flex-row items-center gap-[8px] px-[16px]">
          <Button size="sm" variant="primary" onPress={() => void createBackup(false)}>
            导出本地备份
          </Button>
          <Button
            size="sm"
            disabled={!syncConfig()}
            onPress={() => void createBackup(true)}
          >
            备份并上传云端
          </Button>
          <Button size="sm" onPress={() => void loadBackups()}>
            刷新
          </Button>
          <Button
            size="sm"
            accessibilityLabel="导入本地备份文件"
            onPress={async () => {
              const path = await pickBackupFilePath();
              if (!path) return;
              const result = await previewBackup(path);
              if (!result) return;
              preview.set(result);
              previewPath.set(path);
              restoreIgnore.set(false);
              previewOpen.set(true);
            }}
          >
            导入本地文件
          </Button>
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">{backups().length} 份</Text>
        </View>
        <If when={backups().length === 0}>
          <View class="px-[12px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              还没有本地备份
            </UiText>
          </View>
        </If>
        <Each of={backups()} key={(entry) => entry.file_path}>
          {(entry) => (
            <View class="h-[44px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
              <View class="flex-1 min-w-0 flex-col">
                <Text class="text-[12px] text-foreground">{entry().filename}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {formatBytes(entry().file_size)} · {formatDateTime(entry().modified_at * 1000)}
                </Text>
              </View>
              <Button size="sm" onPress={() => void openPreview(entry())}>
                预览
              </Button>
              <IconButton
                icon="Delete"
                size="sm"
                accessibilityLabel={`删除备份 ${entry().filename}`}
                onPress={() => confirmDeleteBackup.set(entry())}
              />
            </View>
          )}
        </Each>
      </Card>

      <Dialog
        open={previewOpen()}
        title="备份预览"
        cancelText="关闭"
        confirmText="恢复此备份"
        destructive
        onOpenChange={(e) => previewOpen.set(e.open)}
        onConfirm={() => {
          if (preview()?.schema_mismatch && !restoreIgnore()) {
            showToast("schema 不一致：请先勾选「忽略 schema 差异」");
            return;
          }
          previewOpen.set(false);
          confirmRestore.set(true);
        }}
      >
        <View class="flex-col gap-[6px]">
          <If when={preview() != null}>
            <ScrollArea class="max-h-[380px] w-full">
              <View class="flex-col gap-[6px]">
                <UiText textType="body2">
                  备份时间：{formatDateTime((preview()?.manifest?.created_at_ts ?? 0) * 1000)}
                  {preview()?.manifest?.device_name
                    ? ` · 来自 ${preview()!.manifest.device_name}`
                    : ""}
                  {preview()?.manifest?.app_version
                    ? ` · v${preview()!.manifest.app_version}`
                    : ""}
                </UiText>
                <UiText textType="body2" tone="muted">
                  schema {preview()?.manifest?.schema_version}（当前 {preview()?.current_schema_version}）
                </UiText>
                <If when={preview()?.schema_mismatch}>
                  <Text class="text-[12px] text-destructive">
                    schema 与当前应用不一致，恢复时需二次确认强制继续
                  </Text>
                </If>
                <Text class="text-[13px] text-foreground">
                  任务 {preview()?.task_stats?.total ?? 0}（存活 {preview()?.task_stats?.alive ?? 0} ·
                  已完成 {preview()?.task_stats?.done ?? 0} · 已删{" "}
                  {preview()?.task_stats?.deleted ?? 0}）
                </Text>
                <Each
                  of={orderedTableCounts(preview()?.manifest?.table_counts ?? {})}
                  key={(row) => row[0]}
                >
                  {(row) => (
                    <Text class="text-[12px] text-muted-foreground">
                      {BACKUP_TABLE_LABELS[row()[0]] ?? row()[0]}：{row()[1]}
                    </Text>
                  )}
                </Each>
                <If
                  when={
                    sampleTaskTitles(preview()?.sample_tasks ?? []).length > 0
                  }
                >
                  <Text class="text-[12px] font-medium text-foreground">样例任务</Text>
                  <Each of={sampleTaskTitles(preview()?.sample_tasks ?? [])} key={(title) => title}>
                    {(title) => (
                      <Text class="text-[12px] text-muted-foreground line-clamp-1">
                        · {title()}
                      </Text>
                    )}
                  </Each>
                </If>
                <If when={preview()?.schema_mismatch}>
                  <Checkbox
                    checked={restoreIgnore()}
                    onChange={(e) => restoreIgnore.set(e.checked)}
                  >
                    忽略 schema 差异并继续恢复
                  </Checkbox>
                </If>
              </View>
            </ScrollArea>
          </If>
        </View>
      </Dialog>

      <Dialog
        open={confirmRestore()}
        title="恢复备份"
        summary="当前数据库内容将被备份内容替换，建议先导出一份当前备份。"
        cancelText="取消"
        confirmText="恢复"
        destructive
        onOpenChange={(e) => confirmRestore.set(e.open)}
        onConfirm={() => {
          confirmRestore.set(false);
          void restoreBackup(previewPath(), restoreIgnore());
        }}
      />
      <Dialog
        open={confirmDeleteBackup() != null}
        title="删除备份"
        summary={`将删除备份文件「${confirmDeleteBackup()?.filename ?? ""}」。`}
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmDeleteBackup.set(null);
        }}
        onConfirm={() => {
          const target = confirmDeleteBackup();
          confirmDeleteBackup.set(null);
          if (target) void deleteBackup(target.file_path);
        }}
      />
    </View>
  );
}

// ══════════════ 数据 / 导入导出 ══════════════

const CSV_PRESETS = [
  { key: "orbit", label: "Orbit CSV" },
  { key: "todoist", label: "Todoist CSV" },
  { key: "ticktick", label: "滴答清单 CSV" },
  { key: "ics", label: "ICS 日历" },
];

const SCHEDULE_OPTIONS = [
  { key: "off", label: "关闭" },
  { key: "hourly", label: "每小时" },
  { key: "daily", label: "每天" },
  { key: "weekly", label: "每周" },
  { key: "monthly", label: "每月" },
  { key: "yearly", label: "每年" },
];

const WEEKDAY_CN = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

function scheduleSummary(prefs: BackupPrefs | null): string {
  if (!prefs) return "关闭";
  switch (prefs.schedule_type) {
    case "hourly":
      return `每小时第 ${prefs.schedule_minute} 分`;
    case "daily":
      return `每天 ${prefs.schedule_time}`;
    case "weekly":
      return `每${WEEKDAY_CN[prefs.schedule_weekday] ?? "周日"} ${prefs.schedule_time}`;
    case "monthly":
      return `每月 ${prefs.schedule_day_of_month} 日 ${prefs.schedule_time}`;
    case "yearly":
      return `每年 ${prefs.schedule_month} 月 ${prefs.schedule_day_of_month} 日 ${prefs.schedule_time}`;
    default:
      return "关闭";
  }
}

function DataSection() {
  const importOpen = signal(false);
  const importPreset = signal("orbit");
  const importFileName = signal("");
  const importContent = signal("");
  const exportTarget = signal<"json" | "csv" | null>(null);
  const exportIncludeDeleted = signal(false);
  const importPreview = signal<{
    success: number;
    skipped: number;
    sample: string[];
  } | null>(null);

  const pickAndPreview = async () => {
    const picked = await pickCsvFileSafe();
    if (!picked) return;
    importFileName.set(picked.name);
    importContent.set(picked.content);
    try {
      const preview = await previewCsv(picked.content, importPreset());
      importPreview.set({
        success: preview.stats.success,
        skipped: preview.stats.skipped,
        sample: preview.rows
          .slice(0, 8)
          .map((row) => row.input?.title || `第 ${row.source_line} 行（跳过）`),
      });
      importOpen.set(true);
    } catch (err) {
      showToast(`预览失败：${String(err)}`);
    }
  };

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="数据" />
      <Card>
        <View class="p-[12px] flex-col gap-[4px]">
          <UiText textType="body2">数据目录</UiText>
          <Text class="text-[12px] text-muted-foreground">{dataDir()}</Text>
          <UiText textType="footnote2" tone="muted">
            与 Tauri / GPUI / Rune 壳共用同一 SQLCipher 数据库与备份目录。
          </UiText>
        </View>
        <View class="h-[48px] flex-row flex-wrap items-center gap-[8px] px-[12px] border-t border-border">
          <Button size="sm" onPress={() => void exportIcs()}>
            导出 ICS
          </Button>
          <Button
            size="sm"
            accessibilityLabel="导出明文 JSON"
            onPress={() => {
              exportIncludeDeleted.set(false);
              exportTarget.set("json");
            }}
          >
            导出明文 JSON
          </Button>
          <Button
            size="sm"
            accessibilityLabel="导出明文 CSV"
            onPress={() => {
              exportIncludeDeleted.set(false);
              exportTarget.set("csv");
            }}
          >
            导出明文 CSV
          </Button>
        </View>
        <View class="h-[48px] flex-row flex-wrap items-center gap-[8px] px-[12px] border-t border-border">
          <Button size="sm" variant="primary" disabled={importBusy()} onPress={() => void pickAndPreview()}>
            导入 CSV / ICS
          </Button>
          <Text class="text-[12px] text-muted-foreground">
            上限 {csvImportLimits().max_rows} 行 · 单文件 ≤{" "}
            {Math.round(csvImportLimits().max_bytes / 1024 / 1024)} MB · 导入前先预览
          </Text>
        </View>
        <If when={importBusy()}>
          <View class="px-[12px] py-[10px] border-t border-border flex-col gap-[6px]">
            <View class="flex-row items-center gap-[8px]">
              <Text class="flex-1 text-[13px] text-foreground">
                正在导入：{importProgress()?.processed ?? 0}
                {importProgress()?.total != null ? ` / ${importProgress()!.total}` : ""} 行
              </Text>
              <Button size="sm" variant="destructive" onPress={() => void cancelCsvImport()}>
                取消导入
              </Button>
            </View>
            <If
              when={importProgress()?.total != null && (importProgress()?.total ?? 0) > 0}
              else={<ProgressIndicator variant="infinite" />}
            >
              <ProgressIndicator
                variant="linear"
                value={
                  (importProgress()?.processed ?? 0) / Math.max(1, importProgress()?.total ?? 1)
                }
              />
            </If>
          </View>
        </If>
      </Card>

      <Dialog
        open={importOpen()}
        title="导入预览"
        cancelText="取消"
        confirmText={importBusy() ? "导入中…" : "开始导入"}
        onOpenChange={(e) => importOpen.set(e.open)}
        onConfirm={() => {
          importOpen.set(false);
          void startCsvImport(importContent(), importPreset());
        }}
      >
        <View class="flex-col gap-[6px]">
          <UiText textType="body2">
            {importFileName()} · 将导入 {importPreview()?.success ?? 0} 行（跳过{" "}
            {importPreview()?.skipped ?? 0}）
          </UiText>
          <View class="flex-row flex-wrap gap-[6px]">
            <Each of={CSV_PRESETS} key={(preset) => preset.key}>
              {(preset) => (
                <Button
                  size="sm"
                  variant={importPreset() === preset().key ? "primary" : "default"}
                  onPress={() => {
                    importPreset.set(preset().key);
                    if (importContent()) {
                      void previewCsv(importContent(), preset().key).then((preview) => {
                        importPreview.set({
                          success: preview.stats.success,
                          skipped: preview.stats.skipped,
                          sample: preview.rows
                            .slice(0, 8)
                            .map((row) => row.input?.title || `第 ${row.source_line} 行（跳过）`),
                        });
                      });
                    }
                  }}
                >
                  {preset().label}
                </Button>
              )}
            </Each>
          </View>
          <Each of={importPreview()?.sample ?? []} key={(line) => line}>
            {(line) => (
              <Text class="text-[12px] text-muted-foreground">· {line()}</Text>
            )}
          </Each>
        </View>
      </Dialog>
      <Dialog
        open={exportTarget() != null}
        title={`导出明文 ${exportTarget()?.toUpperCase() ?? ""}`}
        summary="明文导出不加密，任何拿到文件的人都能读取全部任务、项目、评论与附件元信息。请妥善保管导出文件。"
        cancelText="取消"
        confirmText="继续导出"
        destructive
        onOpenChange={(e) => {
          if (!e.open) exportTarget.set(null);
        }}
        onConfirm={() => {
          const format = exportTarget();
          exportTarget.set(null);
          if (format) void exportPlaintext(format, exportIncludeDeleted());
        }}
      >
        <Checkbox
          checked={exportIncludeDeleted()}
          onChange={(e) => exportIncludeDeleted.set(e.checked)}
        >
          包含已删除（回收站墓碑）任务
        </Checkbox>
      </Dialog>
    </View>
  );
}

/** 读取用户选择的 CSV/ICS 文件（失败返回 null）。 */
async function pickCsvFileSafe() {
  return pickCsvFile();
}

// ══════════════ 模板 ══════════════

function TemplateSection() {
  const editorOpen = signal(false);
  const editId = signal<number | null>(null);
  const name = signal("");
  const taskTitle = signal("");
  const priority = signal(0);
  const dueOffset = signal(0);
  const subtasks = signal("");
  const notes = signal("");

  const openCreate = () => {
    editId.set(null);
    name.set("");
    taskTitle.set("");
    priority.set(0);
    dueOffset.set(0);
    subtasks.set("");
    notes.set("");
    editorOpen.set(true);
  };

  const openEdit = (template: Template) => {
    const payload = parseTemplate(template);
    editId.set(template.id);
    name.set(template.name);
    taskTitle.set(payload.title ?? "");
    priority.set(payload.priority ?? 0);
    dueOffset.set(payload.due_offset_days ?? 0);
    subtasks.set((payload.subtasks ?? []).join("、"));
    notes.set(payload.notes ?? "");
    editorOpen.set(true);
  };

  const submit = () => {
    const payload: TemplatePayload = {
      title: taskTitle().trim() || name().trim(),
      notes: notes().trim() || undefined,
      priority: priority(),
      due_offset_days: dueOffset(),
      subtasks: subtasks()
        .split(/[、,，]/)
        .map((part) => part.trim())
        .filter(Boolean),
    };
    void saveTemplate({ id: editId() ?? undefined, name: name(), payload });
    editorOpen.set(false);
  };

  return (
    <View class="flex-col gap-[6px]">
      <View class="flex-row items-center justify-between">
        <SettingsTitle text="任务模板" />
        <Button size="sm" onPress={openCreate}>
          新建模板
        </Button>
      </View>
      <Card>
        <If when={templates().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              还没有模板；把常用任务（标题/优先级/截止偏移/子任务）存成模板。
            </UiText>
          </View>
        </If>
        <Each of={templates()} key={(template) => template.id}>
          {(template) => (
            <View class="h-[48px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
              <View class="flex-1 min-w-0 flex-col">
                <Text class="text-[12px] text-foreground">{template().name}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {parseTemplate(template()).title ?? template().name} · 优先级{" "}
                  {PRIORITY_LABEL[parseTemplate(template()).priority ?? 0]}
                </Text>
              </View>
              <Button size="sm" variant="primary" onPress={() => void applyTemplate(template())}>
                套用
              </Button>
              <Button size="sm" onPress={() => openEdit(template())}>
                编辑
              </Button>
              <IconButton
                icon="Delete"
                size="sm"
                accessibilityLabel={`删除模板 ${template().name}`}
                onPress={() => void deleteTemplate(template().id)}
              />
            </View>
          )}
        </Each>
      </Card>

      <Dialog
        testID="template-dialog"
        open={editorOpen()}
        title={editId() == null ? "新建模板" : "编辑模板"}
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => editorOpen.set(e.open)}
        onConfirm={submit}
      >
        <View class="flex-col gap-[8px]">
          <TextField label="模板名称" value={name()} onChange={(e) => name.set(e.value)} />
          <TextField label="任务标题" value={taskTitle()} onChange={(e) => taskTitle.set(e.value)} />
          <TextField label="任务描述（可选）" value={notes()} onChange={(e) => notes.set(e.value)} />
          <DropdownMenu
            trigger={
              <Row title="优先级" summary={PRIORITY_LABEL[priority()]}>
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
              {(level) => (
                <DropdownMenuItem checked={priority() === level()} onSelect={() => priority.set(level())}>
                  {PRIORITY_LABEL[level()]}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={
              <Row
                title="截止偏移"
                summary={dueOffset() === 0 ? "今天 18:00" : `${dueOffset()} 天后 18:00`}
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <Each of={[0, 1, 2, 3, 7, 14, 30]} key={(days) => days}>
              {(days) => (
                <DropdownMenuItem checked={dueOffset() === days()} onSelect={() => dueOffset.set(days())}>
                  {days() === 0 ? "今天 18:00" : `${days()} 天后 18:00`}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <TextField
            label="子任务（用、或逗号分隔）"
            value={subtasks()}
            onChange={(e) => subtasks.set(e.value)}
          />
        </View>
      </Dialog>
    </View>
  );
}

// ══════════════ 保存筛选器 ══════════════

function FilterSection() {
  const editorOpen = signal(false);
  const editId = signal<number | null>(null);
  const name = signal("");
  const status = signal<"pending" | "doing" | "done" | "">("");
  const priorityMin = signal(0);
  const dueWithin = signal(0);
  const overdue = signal(false);
  const favoriteOnly = signal(false);
  const projectIds = signal<number[]>([]);
  const labelIds = signal<number[]>([]);
  const hasReminder = signal<"" | "yes" | "no">("");
  const hasAttachment = signal<"" | "yes" | "no">("");
  const hasOpenSubtask = signal<"" | "yes" | "no">("");
  const dueFromText = signal("");
  const dueUntilText = signal("");
  const createdFromText = signal("");
  const doneFromText = signal("");
  const conditionsBroken = signal(false);
  const formError = signal("");

  const msToDateText = (ms: number | null | undefined): string => {
    if (ms == null) return "";
    const d = new Date(ms);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  };
  const dueRangeInvalid = () => {
    const from = parseDateInputMs(dueFromText()).value;
    const until = parseDateInputMs(dueUntilText()).value;
    return from != null && until != null && from >= until;
  };
  const triRule = (value: "" | "yes" | "no"): boolean | undefined =>
    value === "" ? undefined : value === "yes";

  const openCreate = () => {
    editId.set(null);
    conditionsBroken.set(false);
    formError.set("");
    name.set("");
    status.set("");
    priorityMin.set(0);
    dueWithin.set(0);
    overdue.set(false);
    favoriteOnly.set(false);
    projectIds.set([]);
    labelIds.set([]);
    hasReminder.set("");
    hasAttachment.set("");
    hasOpenSubtask.set("");
    dueFromText.set("");
    dueUntilText.set("");
    createdFromText.set("");
    doneFromText.set("");
    editorOpen.set(true);
  };

  const openEdit = (filter: SavedFilter) => {
    const cond = parseFilterConditionsSafe(filter);
    conditionsBroken.set(cond == null);
    formError.set("");
    editId.set(filter.id);
    name.set(filter.name);
    const safe = cond ?? {};
    status.set(safe.status ?? "");
    priorityMin.set(safe.priority_min ?? 0);
    dueWithin.set(safe.due_within_days ?? 0);
    overdue.set(safe.due_overdue ?? false);
    favoriteOnly.set(safe.favorite_only ?? false);
    projectIds.set(safe.project_ids ?? []);
    labelIds.set(safe.label_ids ?? []);
    hasReminder.set(safe.has_reminder == null ? "" : safe.has_reminder ? "yes" : "no");
    hasAttachment.set(safe.has_attachment == null ? "" : safe.has_attachment ? "yes" : "no");
    hasOpenSubtask.set(safe.has_open_subtask == null ? "" : safe.has_open_subtask ? "yes" : "no");
    dueFromText.set(msToDateText(safe.due_from));
    dueUntilText.set(msToDateText(safe.due_until));
    createdFromText.set(msToDateText(safe.created_from));
    doneFromText.set(msToDateText(safe.done_from));
    editorOpen.set(true);
  };

  const submit = () => {
    if (conditionsBroken()) {
      formError.set("筛选条件数据损坏，已禁止保存；请删除后重新创建该筛选器");
      return;
    }
    if (!name().trim()) {
      formError.set("请填写筛选器名称");
      return;
    }
    const dueFrom = parseDateInputMs(dueFromText());
    const dueUntil = parseDateInputMs(dueUntilText());
    const createdFrom = parseDateInputMs(createdFromText());
    const doneFrom = parseDateInputMs(doneFromText());
    if (dueFrom.invalid || dueUntil.invalid || createdFrom.invalid || doneFrom.invalid) {
      formError.set("日期格式无效，请填写 YYYY-MM-DD（例如 2026-12-31）");
      return;
    }
    if (dueFrom.value != null && dueUntil.value != null && dueFrom.value >= dueUntil.value) {
      formError.set("截止区间起始不早于结束，该维度恒无命中（左闭右开）");
      return;
    }
    const conditions = buildFilterConditions({
      status: status(),
      priorityMin: priorityMin(),
      dueWithinDays: dueWithin(),
      overdueOnly: overdue(),
      favoriteOnly: favoriteOnly(),
      projectIds: projectIds(),
      labelIds: labelIds(),
      hasReminder: triRule(hasReminder()) ?? null,
      hasAttachment: triRule(hasAttachment()) ?? null,
      hasOpenSubtask: triRule(hasOpenSubtask()) ?? null,
      dueFrom: dueFrom.value,
      dueUntil: dueUntil.value,
      createdFrom: createdFrom.value,
      doneFrom: doneFrom.value,
    });
    formError.set("");
    void saveSavedFilter({ id: editId() ?? undefined, name: name(), conditions });
    editorOpen.set(false);
  };

  const toggleLabel = (id: number) => {
    labelIds.update((list) =>
      list.includes(id) ? list.filter((row) => row !== id) : [...list, id],
    );
  };

  const toggleProject = (id: number) => {
    projectIds.update((list) =>
      list.includes(id) ? list.filter((row) => row !== id) : [...list, id],
    );
  };

  return (
    <View class="flex-col gap-[6px]">
      <View class="flex-row items-center justify-between">
        <SettingsTitle text="保存筛选器" />
        <Button size="sm" onPress={openCreate}>
          新建筛选器
        </Button>
      </View>
      <Card>
        <If when={savedFilters().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              还没有筛选器；保存一组条件后可在页头「筛选」里一键套用。
            </UiText>
          </View>
        </If>
        <Each of={savedFilters()} key={(filter) => filter.id}>
          {(filter) => (
            <View class="h-[48px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
              <View class="flex-1 min-w-0 flex-col">
                <Text class="text-[12px] text-foreground">{filter().name}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {filterSummary(filter().conditions)}
                </Text>
              </View>
              <Button size="sm" variant="primary" onPress={() => applySavedFilter(filter().id)}>
                套用
              </Button>
              <Button size="sm" onPress={() => openEdit(filter())}>
                编辑
              </Button>
              <IconButton
                icon="Delete"
                size="sm"
                accessibilityLabel={`删除筛选器 ${filter().name}`}
                onPress={() => void deleteSavedFilter(filter().id)}
              />
            </View>
          )}
        </Each>
      </Card>

      <Dialog
        open={editorOpen()}
        title={editId() == null ? "新建筛选器" : "编辑筛选器"}
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => {
          if (!e.open) formError.set("");
          editorOpen.set(e.open);
        }}
        onConfirm={submit}
      >
        <ScrollArea class="max-h-[420px] w-full">
        <View class="flex-col gap-[8px]">
          <If when={conditionsBroken()}>
            <Text class="px-[2px] text-[12px] text-destructive">
              该筛选器的条件数据已损坏。为避免用空条件覆盖原设置，已禁止保存；请删除后重新创建。
            </Text>
          </If>
          <TextField label="名称" value={name()} onChange={(e) => name.set(e.value)} />
          <DropdownMenu
            trigger={
              <Row
                title="状态"
                summary={
                  status() === ""
                    ? "不限"
                    : status() === "pending"
                      ? "待办"
                      : status() === "doing"
                        ? "进行中"
                        : "已完成"
                }
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <DropdownMenuItem checked={status() === ""} onSelect={() => status.set("")}>
              不限
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "pending"} onSelect={() => status.set("pending")}>
              待办
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "doing"} onSelect={() => status.set("doing")}>
              进行中
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "done"} onSelect={() => status.set("done")}>
              已完成
            </DropdownMenuItem>
          </DropdownMenu>
          <DropdownMenu
            trigger={<Row title="最低优先级" summary={PRIORITY_LABEL[priorityMin()]}><Icon name="ChevronRight" size="xs" /></Row>}
          >
            <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
              {(level) => (
                <DropdownMenuItem
                  checked={priorityMin() === level()}
                  onSelect={() => priorityMin.set(level())}
                >
                  {PRIORITY_LABEL[level()]}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={
              <Row
                title="截止范围"
                summary={dueWithin() === 0 ? "不限" : `${dueWithin()} 天内`}
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <Each of={[0, 1, 3, 7, 14, 30]} key={(days) => days}>
              {(days) => (
                <DropdownMenuItem
                  checked={dueWithin() === days()}
                  onSelect={() => {
                    dueWithin.set(days());
                    if (days() > 0) {
                      overdue.set(false);
                      dueFromText.set("");
                      dueUntilText.set("");
                    }
                  }}
                >
                  {days() === 0 ? "不限" : `${days()} 天内`}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <View class="flex-col gap-[4px]">
            <UiText textType="body2">项目（可多选）</UiText>
            <Each of={projects()} key={(project) => project.id}>
              {(project) => (
                <Checkbox
                  checked={projectIds().includes(project().id)}
                  accessibilityLabel={`筛选项目 ${project().title}`}
                  onChange={() => toggleProject(project().id)}
                >
                  {project().title}
                </Checkbox>
              )}
            </Each>
          </View>
          <PreferenceSwitch
            title="仅逾期"
            checked={overdue()}
            onChange={(e) => {
              overdue.set(e.checked);
              if (e.checked) {
                dueWithin.set(0);
                dueFromText.set("");
                dueUntilText.set("");
              }
            }}
          />
          <PreferenceSwitch
            title="仅收藏"
            checked={favoriteOnly()}
            onChange={(e) => favoriteOnly.set(e.checked)}
          />
          <Each
            of={[
              {
                title: "有提醒",
                value: hasReminder,
                set: (v: "" | "yes" | "no") => hasReminder.set(v),
              },
              {
                title: "有附件",
                value: hasAttachment,
                set: (v: "" | "yes" | "no") => hasAttachment.set(v),
              },
              {
                title: "有未完成子任务",
                value: hasOpenSubtask,
                set: (v: "" | "yes" | "no") => hasOpenSubtask.set(v),
              },
            ]}
            key={(item) => item.title}
          >
            {(item) => (
              <DropdownMenu
                trigger={
                  <Row
                    title={item().title}
                    summary={
                      item().value() === ""
                        ? "不限"
                        : item().value() === "yes"
                          ? "仅有"
                          : "仅无"
                    }
                  >
                    <Icon name="ChevronRight" size="xs" />
                  </Row>
                }
              >
                <DropdownMenuItem checked={item().value() === ""} onSelect={() => item().set("")}>
                  不限
                </DropdownMenuItem>
                <DropdownMenuItem checked={item().value() === "yes"} onSelect={() => item().set("yes")}>
                  仅有
                </DropdownMenuItem>
                <DropdownMenuItem checked={item().value() === "no"} onSelect={() => item().set("no")}>
                  仅无
                </DropdownMenuItem>
              </DropdownMenu>
            )}
          </Each>
          <View class="flex-row items-center justify-between px-[2px]">
            <UiText textType="body2">日期范围（YYYY-MM-DD，留空不限）</UiText>
            <If when={dueFromText().trim() !== "" || dueUntilText().trim() !== ""}>
              <Button
                size="xs"
                onPress={() => {
                  dueFromText.set("");
                  dueUntilText.set("");
                  formError.set("");
                }}
              >
                清除截止区间
              </Button>
            </If>
          </View>
          <View class="flex-row flex-wrap gap-[6px]">
            <View class="w-[48%]">
              <TextField
                label="截止起（YYYY-MM-DD）"
                size="sm"
                value={dueFromText()}
                onChange={(e) => {
                  dueFromText.set(e.value);
                  formError.set("");
                  if (e.value.trim() !== "") {
                    overdue.set(false);
                    dueWithin.set(0);
                  }
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="截止止（不含当日）"
                size="sm"
                value={dueUntilText()}
                onChange={(e) => {
                  dueUntilText.set(e.value);
                  formError.set("");
                  if (e.value.trim() !== "") {
                    overdue.set(false);
                    dueWithin.set(0);
                  }
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="创建起（YYYY-MM-DD）"
                size="sm"
                value={createdFromText()}
                onChange={(e) => {
                  createdFromText.set(e.value);
                  formError.set("");
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="完成起（YYYY-MM-DD）"
                size="sm"
                value={doneFromText()}
                onChange={(e) => {
                  doneFromText.set(e.value);
                  formError.set("");
                }}
              />
            </View>
          </View>
          <If when={dueRangeInvalid()}>
            <Text class="px-[2px] text-[12px] text-destructive">
              截止区间起始不早于结束，该维度恒无命中（左闭右开）
            </Text>
          </If>
          <If when={formError() !== ""}>
            <Text class="px-[2px] text-[12px] text-destructive">{formError()}</Text>
          </If>
          <View class="flex-col gap-[4px]">
            <UiText textType="body2">标签（可多选）</UiText>
            <Each of={labels()} key={(label) => label.id}>
              {(label) => (
                <Checkbox
                  checked={labelIds().includes(label().id)}
                  accessibilityLabel={`筛选标签 ${label().title}`}
                  onChange={() => toggleLabel(label().id)}
                >
                  {label().title}
                </Checkbox>
              )}
            </Each>
          </View>
        </View>
        </ScrollArea>
      </Dialog>
    </View>
  );
}

function filterSummary(conditionsJson: string): string {
  const cond = parseFilterConditionsSafe({ conditions: conditionsJson });
  if (cond == null) return "条件数据损坏（请编辑重建）";
  const parts: string[] = [];
  if (cond.status === "pending") parts.push("未完成");
  if (cond.status === "doing") parts.push("进行中");
  if (cond.status === "done") parts.push("已完成");
  if (cond.priority_min) parts.push(`优先级≥${PRIORITY_LABEL[cond.priority_min]}`);
  if (cond.due_within_days) parts.push(`${cond.due_within_days} 天内`);
  if (cond.due_overdue) parts.push("逾期");
  if (cond.favorite_only) parts.push("收藏");
  if (cond.has_reminder != null) parts.push(cond.has_reminder ? "有提醒" : "无提醒");
  if (cond.has_attachment != null) parts.push(cond.has_attachment ? "有附件" : "无附件");
  if (cond.has_open_subtask != null) parts.push(cond.has_open_subtask ? "有子任务" : "无子任务");
  if (cond.due_from != null) parts.push(`截止≥${formatDateTime(cond.due_from).slice(0, 10)}`);
  if (cond.due_until != null) parts.push(`截止<${formatDateTime(cond.due_until).slice(0, 10)}`);
  if (cond.created_from != null) parts.push(`创建≥${formatDateTime(cond.created_from).slice(0, 10)}`);
  if (cond.done_from != null) parts.push(`完成≥${formatDateTime(cond.done_from).slice(0, 10)}`);
  const projectsText = projectSummary(cond.project_ids, (id) => projectName(id));
  if (projectsText != null) parts.push(projectsText);
  if (cond.label_ids?.length) parts.push(`${cond.label_ids.length} 个标签`);
  return parts.length > 0 ? parts.join(" · ") : "无附加条件";
}

function projectName(id: number | null): string {
  if (id == null) return "不限";
  return projects().find((project) => project.id === id)?.title ?? "不限";
}

// ══════════════ 标签管理 ══════════════

function LabelSection() {
  const editorOpen = signal(false);
  const editLabel = signal<Label | null>(null);
  const title = signal("");
  const color = signal(PROJECT_COLORS[0]);
  const confirmDelete = signal<Label | null>(null);

  const openEdit = (label: Label) => {
    editLabel.set(label);
    title.set(label.title);
    color.set(label.hex_color);
    editorOpen.set(true);
  };

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="标签管理" />
      <Card>
        <If when={labels().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              还没有标签，可在侧栏「标签」旁点 + 新建。
            </UiText>
          </View>
        </If>
        <Each of={labels()} key={(label) => label.id}>
          {(label) => (
            <View class="h-[44px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
              <View class="w-[10px] h-[10px] rounded-full" style={{ backgroundColor: label().hex_color }} />
              <Text class="flex-1 text-[12px] text-foreground">{label().title}</Text>
              <Button size="sm" onPress={() => openEdit(label())}>
                编辑
              </Button>
              <IconButton
                icon="Delete"
                size="sm"
                accessibilityLabel={`删除标签 ${label().title}`}
                onPress={() => confirmDelete.set(label())}
              />
            </View>
          )}
        </Each>
      </Card>

      <Dialog
        open={editorOpen()}
        title="编辑标签"
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => editorOpen.set(e.open)}
        onConfirm={async () => {
          const target = editLabel();
          if (!target || !title().trim()) return;
          try {
            await request("label.update", {
              id: target.id,
              input: { title: title().trim(), hex_color: color() },
            });
            await refresh();
          } catch (err) {
            showToast(`保存标签失败：${String(err)}`);
          }
          editorOpen.set(false);
        }}
      >
        <View class="flex-col gap-[10px]">
          <TextField label="名称" value={title()} onChange={(e) => title.set(e.value)} />
          <ColorField color={color()} onPick={(hex) => color.set(hex)} />
        </View>
      </Dialog>

      <Dialog
        open={confirmDelete() != null}
        title="删除标签"
        summary={`「${confirmDelete()?.title ?? ""}」会从所有任务上移除。`}
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmDelete.set(null);
        }}
        onConfirm={async () => {
          const target = confirmDelete();
          confirmDelete.set(null);
          if (!target) return;
          try {
            await request("label.delete", { id: target.id });
            await refresh();
          } catch (err) {
            showToast(`删除标签失败：${String(err)}`);
          }
        }}
      />
    </View>
  );
}

/** 项目/标签改色：官方 `ColorPalette`（4×8 紧凑档 + HEX 输入），不再手搓圆点网格。 */
function ColorField(props: { color: string; onPick: (hex: string) => void }) {
  return (
    <ColorPalette
      value={props.color}
      rows={4}
      hueColumns={8}
      showHex
      accessibilityLabel="颜色"
      onChange={(e) => props.onPick(e.value.slice(0, 7))}
    />
  );
}

// ══════════════ 项目（含归档）══════════════

function ProjectSection() {
  const editorOpen = signal(false);
  const editProject = signal<Project | null>(null);
  const title = signal("");
  const color = signal(PROJECT_COLORS[0]);
  const parentUuid = signal<string | null>(null);
  const reviewDays = signal<number | null>(null);
  const confirmDelete = signal<Project | null>(null);

  const openEdit = (project: Project) => {
    editProject.set(project);
    title.set(project.title);
    color.set(project.hex_color);
    parentUuid.set(project.parent_uuid ?? null);
    reviewDays.set(project.review_interval_days ?? null);
    editorOpen.set(true);
  };

  const parentCandidates = () => {
    const editing = editProject();
    if (!editing) return projects().filter((p) => p.is_archived === 0);
    const scope = projectScopeMap().get(editing.id) ?? [editing.id];
    return projects().filter((p) => p.is_archived === 0 && !scope.includes(p.id));
  };
  const reviewLabel = (days: number | null) => {
    if (days == null || days <= 0) return "关闭";
    if (days === 1) return "每天";
    if (days === 7) return "每周";
    if (days === 14) return "每两周";
    if (days === 30) return "每月";
    return `每 ${days} 天`;
  };

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="项目" />
      <Card>
        <If when={projects().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              还没有项目。
            </UiText>
          </View>
        </If>
        <Each of={projects()} key={(project) => project.id}>
          {(project) => (
            <View class="h-[44px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
              <View class="w-[10px] h-[10px] rounded-full" style={{ backgroundColor: project().hex_color }} />
              <Text class="flex-1 text-[12px] text-foreground">{project().title}</Text>
              <Button size="sm" onPress={() => openEdit(project())}>
                编辑
              </Button>
              <IconButton
                icon="Delete"
                size="sm"
                accessibilityLabel={`删除项目 ${project().title}`}
                onPress={() => confirmDelete.set(project())}
              />
            </View>
          )}
        </Each>
      </Card>

      <If when={archivedProjects().length > 0}>
        <Card>
          <View class="p-[12px]">
            <UiText textType="body2">已归档项目</UiText>
          </View>
          <Each of={archivedProjects()} key={(project) => project.id}>
            {(project) => (
              <View class="h-[44px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
                <View class="w-[10px] h-[10px] rounded-full" style={{ backgroundColor: project().hex_color }} />
                <Text class="flex-1 text-[12px] text-muted-foreground">{project().title}</Text>
                <Button size="sm" onPress={() => void restoreProject(project())}>
                  恢复
                </Button>
              </View>
            )}
          </Each>
        </Card>
      </If>

      <Dialog
        open={editorOpen()}
        title="编辑项目"
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => editorOpen.set(e.open)}
        onConfirm={() => {
          const target = editProject();
          editorOpen.set(false);
          if (target && title().trim()) {
            void updateProject(target, {
              title: title().trim(),
              hex_color: color(),
              parent_uuid: parentUuid(),
              review_interval_days: reviewDays(),
            });
          }
        }}
      >
        <View class="flex-col gap-[10px]">
          <TextField label="名称" value={title()} onChange={(e) => title.set(e.value)} />
          <ColorField color={color()} onPick={(hex) => color.set(hex)} />
          <DropdownMenu
            trigger={
              <Row
                title="上级文件夹"
                summary={
                  parentUuid() == null
                    ? "顶层项目"
                    : (projects().find((p) => p.uuid === parentUuid())?.title ?? "顶层项目")
                }
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <DropdownMenuItem checked={parentUuid() == null} onSelect={() => parentUuid.set(null)}>
              顶层项目
            </DropdownMenuItem>
            <Each of={parentCandidates()} key={(project) => project.id}>
              {(project) => (
                <DropdownMenuItem
                  checked={parentUuid() === project().uuid}
                  onSelect={() => parentUuid.set(project().uuid)}
                >
                  {project().title}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={<Row title="回顾周期" summary={reviewLabel(reviewDays())}><Icon name="ChevronRight" size="xs" /></Row>}
          >
            <DropdownMenuItem checked={reviewDays() == null} onSelect={() => reviewDays.set(null)}>
              关闭
            </DropdownMenuItem>
            <Each of={[1, 7, 14, 30]} key={(days) => days}>
              {(days) => (
                <DropdownMenuItem
                  checked={reviewDays() === days()}
                  onSelect={() => reviewDays.set(days() ?? null)}
                >
                  {reviewLabel(days() ?? null)}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
        </View>
      </Dialog>

      <Dialog
        open={confirmDelete() != null}
        title="删除项目"
        summary="删除后 5 秒内可撤销；其下任务保留。"
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmDelete.set(null);
        }}
        onConfirm={async () => {
          const target = confirmDelete();
          confirmDelete.set(null);
          if (!target) return;
          await deleteProject(target);
        }}
      />
    </View>
  );
}

// ══════════════ 关于与更新 ══════════════

function AboutSection() {
  const info = appInfo();
  const checking = signal(false);
  const updateText = signal("");
  effect(() => {
    void loadChangelog();
    void loadOssComponents();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="关于" />
      <Card>
        <View class="p-[12px] flex-col gap-[4px]">
          <UiText textType="body2">
            {info.name ?? "Orbit"} · {info.version ?? ""} ({info.build ?? 0})
          </UiText>
          <Text class="text-[12px] text-muted-foreground">
            Native Shell 0.10 · 本地优先 · 无账号 · 无遥测
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            {info.development ? "开发构建" : "发布构建"}
          </Text>
        </View>
        <View class="h-[48px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
          <Button
            size="sm"
            disabled={checking()}
            onPress={async () => {
              checking.set(true);
              updateText.set("正在检查…");
              try {
                const update = await checkForUpdate();
                if (update) {
                  updateText.set(`发现新版本 ${update.version}`);
                  await promptForUpdate();
                } else {
                  updateText.set("已是最新版本（或当前构建未配置更新源）");
                }
              } catch (err) {
                updateText.set(`检查失败：${String(err)}`);
              } finally {
                checking.set(false);
              }
            }}
          >
            检查更新
          </Button>
          <Text class="text-[12px] text-muted-foreground">{updateText()}</Text>
        </View>
      </Card>
      <SettingsTitle text="开源组件" />
      <Card>
        <If when={ossComponents().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              开源组件清单加载中…
            </UiText>
          </View>
        </If>
        <ScrollArea class="max-h-[320px] w-full">
          <View class="flex-col">
            <Each of={ossComponents()} key={(item) => `${item.name}@${item.version}`}>
              {(item) => (
                <View class="px-[12px] py-[8px] flex-row items-center gap-[8px] border-b border-border">
                  <View class="flex-1 min-w-0 flex-col">
                    <Text class="text-[13px] text-foreground">
                      {item().name} {item().version}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground line-clamp-1">
                      {item().description}
                    </Text>
                  </View>
                  <Text class="text-[12px] text-muted-foreground">{item().license}</Text>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
      </Card>
      <SettingsTitle text="更新日志" />
      <Card>
        <If when={changelog().length === 0}>
          <View class="p-[12px]">
            <UiText textType="body2" tone="muted">
              更新日志加载中…
            </UiText>
          </View>
        </If>
        <Each of={changelog()} key={(entry) => entry.version}>
          {(entry) => (
            <View class="px-[12px] py-[10px] flex-col gap-[4px] border-b border-border">
              <View class="flex-row items-center gap-[8px]">
                <Text class="text-[15px] font-semibold text-foreground">
                  {`v${entry().version}`}
                </Text>
                <Text class="text-[12px] text-muted-foreground">{entry().date}</Text>
              </View>
              <Text class="text-[12px] text-muted-foreground">{entry().summary}</Text>
              <Each of={entry().changes} key={(change) => change.description}>
                {(change) => (
                  <Text class="text-[12px] text-foreground">{`· ${change().description}`}</Text>
                )}
              </Each>
            </View>
          )}
        </Each>
      </Card>
    </View>
  );
}

// ══════════════ 通用 / 系统集成 ══════════════

export function GeneralSection() {
  effect(() => {
    void loadAutoStart();
  });
  const hotkeyText = () => {
    const state = quickAddHotkeyRegistered();
    if (state === true) return "已注册（任意应用前台可用）";
    if (state === false) return "未注册（可能被其他应用占用）";
    return "桌面环境由 nsh 原生注册";
  };
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="通用" />
      <Card>
        <PreferenceSwitch
          title="开机自启"
          summary={
            autoStartSupported()
              ? "登录系统后自动运行（由系统启动项管理）"
              : "当前环境不支持开机自启"
          }
          checked={autoStartEnabled()}
          disabled={autoStartBusy() || !autoStartSupported()}
          onChange={(e) => void setAutoStart(e.checked)}
        />
        <Row title="单实例" summary="同一会话只运行一个实例，再次启动唤起已有主窗">
          <Text class="text-[12px] text-muted-foreground">已启用</Text>
        </Row>
        <Row title="全局热键" summary={hotkeyText()}>
          <Text class="text-[12px] text-muted-foreground">Alt+Shift+O</Text>
        </Row>
        <View class="px-[16px] pb-[12px] pt-[4px] flex-col gap-[2px]">
          <Text class="text-[12px] text-muted-foreground">
            关闭主窗时驻留系统托盘；托盘菜单可显示主窗、快速添加任务或退出。
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            全局热键由 nsh 原生注册；注册被占用/平台不支持时静默降级，托盘入口仍可用。
          </Text>
        </View>
      </Card>
    </View>
  );
}

// ══════════════ 快捷键 ══════════════

export function ShortcutsSection() {
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="快捷键" />
      <Card>
        <Each of={SHORTCUT_GROUPS} key={(group) => group.title}>
          {(group) => (
            <View class="flex-col">
              <View class="h-[30px] flex-row items-center px-[16px]">
                <Text class="text-[12px] font-semibold text-muted-foreground">
                  {group().title}
                </Text>
              </View>
              <Each of={group().items} key={(item) => item.keys}>
                {(item) => (
                  <View class="h-[38px] flex-row items-center gap-[12px] px-[16px] border-t border-border">
                    <View class="min-w-[132px] shrink-0 rounded-[10px] border border-border bg-muted px-[8px] py-[2px]">
                      <Text class="text-[12px] text-foreground">{item().keys}</Text>
                    </View>
                    <Text class="flex-1 text-[12px] text-foreground">{item().action}</Text>
                  </View>
                )}
              </Each>
            </View>
          )}
        </Each>
        <View class="px-[16px] py-[10px] border-t border-border">
          <Text class="text-[12px] text-muted-foreground">{SHORTCUT_PLATFORM_NOTE}</Text>
        </View>
      </Card>
    </View>
  );
}

// ══════════════ 设置页装配 ══════════════

/** 13 分区（顺序/中文名对齐 GPUI `SettingsSection::ALL`）。 */
const SETTINGS_SECTIONS: {
  key: SettingsSectionKey;
  label: string;
  icon: string;
}[] = [
  { key: "appearance", label: "外观", icon: "Palette" },
  { key: "data", label: "数据", icon: "Database" },
  { key: "todo", label: "待办", icon: "ListTodo" },
  { key: "calendar", label: "日历", icon: "Calendar" },
  { key: "security", label: "安全", icon: "Shield" },
  { key: "sync", label: "同步", icon: "Refresh" },
  { key: "backup", label: "备份", icon: "Archive" },
  { key: "shortcuts", label: "快捷键", icon: "Keyboard" },
  { key: "templates", label: "模板", icon: "FileText" },
  { key: "conflicts", label: "冲突记录", icon: "GitCompare" },
  { key: "notifications", label: "通知", icon: "Bell" },
  { key: "diagnostics", label: "诊断", icon: "Stethoscope" },
  { key: "about", label: "关于", icon: "Info" },
];

// 设置页数据按分区进入时刷新（通知历史/备份列表/冲突/同步状态等）。
export function SettingsView() {
  effect(() => {
    const section = settingsSection();
    if (section === "backup") {
      void loadBackups();
      void loadCloudBackups();
    } else if (section === "conflicts") {
      void loadConflicts();
    } else if (section === "notifications") {
      void loadNotifications();
      void loadDigestPrefs();
    } else if (section === "sync") {
      void loadSyncState();
    } else if (section === "calendar") {
      void loadHolidays();
    } else if (section === "diagnostics") {
      void loadDiagnostics();
    } else if (section === "about") {
      void loadChangelog();
    }
  });
  return (
    <View class="flex-1 min-h-0 flex-row">
      <View testID="settings-nav" class="w-[184px] h-full shrink-0 flex-col border-r border-border bg-background p-[8px]">
        <View class="px-[12px] pt-[8px] pb-[12px] shrink-0">
          <Text class="text-[15px] font-semibold text-foreground">设置</Text>
        </View>
        <ScrollArea class="flex-1 min-h-0" testID="settings-nav-scroll">
          <View class="flex-col gap-[2px]">
            <Each of={SETTINGS_SECTIONS} key={(section) => section.key}>
              {(section) => (
                <View
                  class={
                    settingsSection() === section().key
                      ? "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] bg-accent"
                      : "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] hover:bg-muted active:bg-accent focus-visible:ring-2 focus-visible:ring-primary/50"
                  }
                  testID={`settings-nav-${section().key}`}
                  role="button"
                  accessibilityLabel={section().label}
                  accessibilityState={{ selected: settingsSection() === section().key }}
                  onPress={() => settingsSection.set(section().key)}
                >
                  <View class="w-[18px] shrink-0 items-center justify-center">
                    <Icon name={section().icon} size="sm" />
                  </View>
                  <Text
                    class={
                      settingsSection() === section().key
                        ? "flex-1 min-w-0 text-[15px] font-medium text-primary"
                        : "flex-1 min-w-0 text-[15px] text-foreground"
                    }
                  >
                    {section().label}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
        <View class="shrink-0 px-[12px] py-[8px]">
          <Text class="text-[12px] text-muted-foreground">改动自动保存 · 本地优先</Text>
        </View>
      </View>
      <ScrollArea testID="settings-scroll" class="flex-1 min-h-0">
        <View class="w-full flex-col items-center py-[20px]">
          <View testID="settings-content" class="w-full max-w-[720px] px-[20px] flex-col gap-[16px]">
            <If when={settingsSection() === "appearance"}>
              <AppearanceSection />
            </If>
            <If when={settingsSection() === "data"}>
              <GeneralSection />
              <DataSection />
            </If>
            <If when={settingsSection() === "todo"}>
              <TodoSection />
            </If>
            <If when={settingsSection() === "calendar"}>
              <CalendarSection />
            </If>
            <If when={settingsSection() === "security"}>
              <SecuritySection />
            </If>
            <If when={settingsSection() === "sync"}>
              <SyncSection />
              <SyncRecoverySection />
            </If>
            <If when={settingsSection() === "backup"}>
              <BackupSection />
              <CloudBackupSection />
            </If>
            <If when={settingsSection() === "shortcuts"}>
              <ShortcutsSection />
            </If>
            <If when={settingsSection() === "templates"}>
              <TemplateSection />
              <FilterSection />
            </If>
            <If when={settingsSection() === "conflicts"}>
              <ConflictSection />
            </If>
            <If when={settingsSection() === "notifications"}>
              <NotificationSection />
              <DigestSection />
            </If>
            <If when={settingsSection() === "diagnostics"}>
              <DiagnosticsSection />
            </If>
            <If when={settingsSection() === "about"}>
              <AboutSection />
            </If>
          </View>
        </View>
      </ScrollArea>
    </View>
  );
}
