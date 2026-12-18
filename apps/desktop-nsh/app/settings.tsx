// 设置页：外观 / 通知 / 云同步 / 全量备份 / 数据导入导出 / 模板 / 筛选器 / 标签 / 归档项目 / 关于。
// 全部走 app/kit 的 nsh 原语，业务调用经 store 的 JSON 路由（不碰数据库）。
import { appInfo, effect, linkedSignal, signal, Text, View } from "nsh";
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
  UiText,
  ScrollArea,
  SmallTitle,
  PreferenceSwitch,
  Tab,
  TabRow,
  TextField,
} from "./kit";
import { checkForUpdate, promptForUpdate } from "nsh/updater";
import {
  accentColor,
  appearanceMode,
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
  loadAutoStart,
  layout,
  loadBackups,
  loadChangelog,
  loadNotifications,
  notifications,
  notifyEnabled,
  quickAddHotkeyRegistered,
  parseFilterConditions,
  parseTemplate,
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
  showDone,
  showToast,
  sidebarCollapsed,
  startCsvImport,
  statsYear,
  syncBusy,
  syncConfig,
  syncCrypto,
  syncHistory,
  templates,
  testSync,
  unlockSyncPassword,
  updateProject,
  projects,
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
    <View class="h-[68px] flex-row items-center gap-[10px] px-[16px]">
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
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="外观" />
      <Card>
        <View class="p-[12px] flex-col gap-[8px]">
          <TabRow
            variant="contour"
            value={appearanceMode()}
            accessibilityLabel="主题"
            onChange={(e) => setAppearance(e.value as "system" | "light" | "dark")}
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
      </Card>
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
      <SmallTitle text="待办" />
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
          onChange={(e) => sidebarCollapsed.set(e.checked)}
        />
        <PreferenceSwitch
          title="显示已完成任务"
          summary="列表底部显示已完成行"
          checked={showDone()}
          onChange={(e) => showDone.set(e.checked)}
        />
      </Card>
      <LabelSection />
      <ProjectSection />
      <ReviewSection />
    </View>
  );
}

// ══════════════ 通知 ══════════════

function NotificationSection() {
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="通知" />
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
            onPress={() => void clearNotifications()}
          >
            清空通知历史
          </Button>
        </View>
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
  const basePath = linkedSignal(() => syncConfig()?.base_path ?? "orbit");
  const interval = linkedSignal(() => syncConfig()?.interval_minutes ?? 0);
  const timeout = linkedSignal(() => syncConfig()?.timeout_seconds ?? 30);
  const autoSync = linkedSignal(() => syncConfig()?.auto_sync_enabled ?? true);
  const syncOnChange = linkedSignal(() => syncConfig()?.sync_on_change ?? false);
  const skipTls = linkedSignal(() => syncConfig()?.skip_tls_verify ?? false);
  const cryptoPassword = signal("");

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
  });

  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="云同步" />
      <Card>
        <View class="p-[12px] flex-col gap-[8px]">
          <View class="flex-row items-center gap-[8px]">
            <UiText textType="body2" class="flex-1">
              同步加密
            </UiText>
            <UiText textType="body2" tone={syncCrypto().unlocked ? "primary" : "muted"}>
              {syncCrypto().hasPassword
                ? syncCrypto().unlocked
                  ? "已解锁"
                  : "已设置，未解锁"
                : "未设置"}
            </UiText>
          </View>
          <If when={!syncCrypto().hasPassword}>
            <View class="flex-row items-center gap-[8px]">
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
            <View class="flex-row items-center gap-[8px]">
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
            </View>
          </If>

          <DropdownMenu
            trigger={
              <Row title="引擎" summary={engine() === "webdav" ? "WebDAV" : "S3 兼容存储"}>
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

          <TextField
            label="服务器地址"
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
          <TextField
            label="云端根路径"
            value={basePath()}
            onChange={(e) => basePath.set(e.value)}
          />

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

          <View class="flex-row flex-wrap items-center gap-[8px]">
            <Button size="sm" variant="primary" disabled={syncBusy()} onPress={() => void saveSync(draft())}>
              保存配置
            </Button>
            <Button size="sm" disabled={syncBusy()} onPress={() => void testSync(draft())}>
              测试连接
            </Button>
            <Button size="sm" disabled={syncBusy() || !syncConfig()} onPress={() => void runSyncNow()}>
              立即同步
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={syncBusy() || !syncConfig()}
              onPress={() => void disconnectSync()}
            >
              断开同步
            </Button>
          </View>
        </View>
      </Card>

      <If when={syncHistory().length > 0}>
        <Card>
          <View class="p-[12px] flex-col gap-[4px]">
            <UiText textType="body2">最近同步</UiText>
            <Each of={syncHistory()} key={(row) => row.id}>
              {(row) => (
                <View class="flex-row items-center gap-[8px]">
                  <Text class="flex-1 text-[12px] text-muted-foreground">
                    {formatDateTime(row().started_at)} · {row().status}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    推 {row().pushed_count} / 拉 {row().pulled_count}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </Card>
      </If>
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

  const openPreview = async (entry: BackupEntry) => {
    const result = await previewBackup(entry.file_path);
    if (!result) return;
    preview.set(result);
    previewPath.set(entry.file_path);
    restoreIgnore.set(false);
    previewOpen.set(true);
  };

  const prefs = backupPrefs();
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="备份与恢复" />
      <Card>
        <If when={prefs != null}>
          <PreferenceSwitch
            title="本地备份"
            summary="同步前自动写一份 .orfullsync 安全副本"
            checked={prefs?.local_backup_enabled ?? true}
            onChange={(e) => {
              const current = backupPrefs();
              if (current) void saveBackupPrefs({ ...current, local_backup_enabled: e.checked });
            }}
          />
          <PreferenceSwitch
            title="云端副本"
            summary="备份时同时上传到已配置的云同步"
            checked={prefs?.cloud_backup_enabled ?? true}
            onChange={(e) => {
              const current = backupPrefs();
              if (current) void saveBackupPrefs({ ...current, cloud_backup_enabled: e.checked });
            }}
          />
          <PreferenceSwitch
            title="仅保留最新备份"
            summary="新备份成功后删除旧备份"
            checked={prefs?.keep_latest ?? false}
            onChange={(e) => {
              const current = backupPrefs();
              if (current) void saveBackupPrefs({ ...current, keep_latest: e.checked });
            }}
          />
        </If>
        <If when={!syncCrypto().unlocked}>
          <View class="px-[12px] pb-[6px]">
            <UiText textType="footnote2" tone="muted">
              备份使用同步密码加密：请先在「云同步」区设置并解锁同步密码。
            </UiText>
          </View>
        </If>
        <View class="h-[48px] flex-row items-center gap-[8px] px-[12px]">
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
                onPress={() => void deleteBackup(entry().file_path)}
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
            <UiText textType="body2">
              创建于 {formatDateTime((preview()?.manifest?.created_at_ts ?? 0) * 1000)} · schema{" "}
              {preview()?.manifest?.schema_version}（当前 {preview()?.current_schema_version}）
            </UiText>
            <UiText textType="body2" tone="muted">
              任务：{preview()?.task_stats?.alive ?? 0} 个（已完成 {preview()?.task_stats?.done ?? 0}）
            </UiText>
            <If when={preview()?.schema_mismatch}>
              <Checkbox checked={restoreIgnore()} onChange={(e) => restoreIgnore.set(e.checked)}>
                忽略 schema 差异并继续恢复
              </Checkbox>
            </If>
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

function DataSection() {
  const importOpen = signal(false);
  const importPreset = signal("orbit");
  const importFileName = signal("");
  const importContent = signal("");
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
      <SmallTitle text="数据" />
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
          <Button size="sm" onPress={() => void exportPlaintext("json")}>
            导出明文 JSON
          </Button>
          <Button size="sm" onPress={() => void exportPlaintext("csv")}>
            导出明文 CSV
          </Button>
        </View>
        <View class="h-[48px] flex-row flex-wrap items-center gap-[8px] px-[12px] border-t border-border">
          <Button size="sm" variant="primary" disabled={importBusy()} onPress={() => void pickAndPreview()}>
            导入 CSV / ICS
          </Button>
          <Text class="text-[12px] text-muted-foreground">
            上限 50,000 行 · 导入前先预览
          </Text>
        </View>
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

  const openCreate = () => {
    editId.set(null);
    name.set("");
    taskTitle.set("");
    priority.set(0);
    dueOffset.set(0);
    subtasks.set("");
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
    editorOpen.set(true);
  };

  const submit = () => {
    const payload: TemplatePayload = {
      title: taskTitle().trim() || name().trim(),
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
        <SmallTitle text="任务模板" />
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
  const status = signal<"pending" | "done" | "">("");
  const priorityMin = signal(0);
  const dueWithin = signal(0);
  const overdue = signal(false);
  const favoriteOnly = signal(false);
  const projectId = signal<number | null>(null);
  const labelIds = signal<number[]>([]);

  const openCreate = () => {
    editId.set(null);
    name.set("");
    status.set("");
    priorityMin.set(0);
    dueWithin.set(0);
    overdue.set(false);
    favoriteOnly.set(false);
    projectId.set(null);
    labelIds.set([]);
    editorOpen.set(true);
  };

  const openEdit = (filter: SavedFilter) => {
    const cond = parseFilterConditions(filter);
    editId.set(filter.id);
    name.set(filter.name);
    status.set(cond.status ?? "");
    priorityMin.set(cond.priority_min ?? 0);
    dueWithin.set(cond.due_within_days ?? 0);
    overdue.set(cond.due_overdue ?? false);
    favoriteOnly.set(cond.favorite_only ?? false);
    projectId.set(cond.project_ids?.[0] ?? null);
    labelIds.set(cond.label_ids ?? []);
    editorOpen.set(true);
  };

  const submit = () => {
    const conditions: SavedFilterConditions = {};
    if (status() !== "") conditions.status = status();
    if (priorityMin() > 0) conditions.priority_min = priorityMin();
    if (dueWithin() > 0) conditions.due_within_days = dueWithin();
    if (overdue()) conditions.due_overdue = true;
    if (favoriteOnly()) conditions.favorite_only = true;
    if (projectId() != null) conditions.project_ids = [projectId()!];
    if (labelIds().length > 0) conditions.label_ids = labelIds();
    void saveSavedFilter({ id: editId() ?? undefined, name: name(), conditions });
    editorOpen.set(false);
  };

  const toggleLabel = (id: number) => {
    labelIds.update((list) =>
      list.includes(id) ? list.filter((row) => row !== id) : [...list, id],
    );
  };

  return (
    <View class="flex-col gap-[6px]">
      <View class="flex-row items-center justify-between">
        <SmallTitle text="保存筛选器" />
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
        onOpenChange={(e) => editorOpen.set(e.open)}
        onConfirm={submit}
      >
        <View class="flex-col gap-[8px]">
          <TextField label="名称" value={name()} onChange={(e) => name.set(e.value)} />
          <DropdownMenu
            trigger={
              <Row
                title="状态"
                summary={status() === "" ? "不限" : status() === "pending" ? "未完成" : "已完成"}
              >
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <DropdownMenuItem checked={status() === ""} onSelect={() => status.set("")}>
              不限
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "pending"} onSelect={() => status.set("pending")}>
              未完成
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
                <DropdownMenuItem checked={dueWithin() === days()} onSelect={() => dueWithin.set(days())}>
                  {days() === 0 ? "不限" : `${days()} 天内`}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={
              <Row title="项目" summary={projectId() == null ? "不限" : projectName(projectId())}>
                <Icon name="ChevronRight" size="xs" />
              </Row>
            }
          >
            <DropdownMenuItem checked={projectId() == null} onSelect={() => projectId.set(null)}>
              不限
            </DropdownMenuItem>
            <Each of={projects()} key={(project) => project.id}>
              {(project) => (
                <DropdownMenuItem
                  checked={projectId() === project().id}
                  onSelect={() => projectId.set(project().id)}
                >
                  {project().title}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <PreferenceSwitch
            title="仅逾期"
            checked={overdue()}
            onChange={(e) => overdue.set(e.checked)}
          />
          <PreferenceSwitch
            title="仅收藏"
            checked={favoriteOnly()}
            onChange={(e) => favoriteOnly.set(e.checked)}
          />
          <View class="flex-col gap-[4px]">
            <UiText textType="body2">标签（可多选）</UiText>
            <Each of={labels()} key={(label) => label.id}>
              {(label) => (
                <Checkbox
                  checked={labelIds().includes(label().id)}
                  onChange={() => toggleLabel(label().id)}
                >
                  {label().title}
                </Checkbox>
              )}
            </Each>
          </View>
        </View>
      </Dialog>
    </View>
  );
}

function filterSummary(conditionsJson: string): string {
  const cond = parseFilterConditions({ conditions: conditionsJson });
  const parts: string[] = [];
  if (cond.status === "pending") parts.push("未完成");
  if (cond.status === "done") parts.push("已完成");
  if (cond.priority_min) parts.push(`优先级≥${PRIORITY_LABEL[cond.priority_min]}`);
  if (cond.due_within_days) parts.push(`${cond.due_within_days} 天内`);
  if (cond.due_overdue) parts.push("逾期");
  if (cond.favorite_only) parts.push("收藏");
  if (cond.project_ids?.length) parts.push(`项目 ${projectName(cond.project_ids[0])}`);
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
      <SmallTitle text="标签管理" />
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
  const confirmDelete = signal<Project | null>(null);

  const openEdit = (project: Project) => {
    editProject.set(project);
    title.set(project.title);
    color.set(project.hex_color);
    editorOpen.set(true);
  };

  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="项目" />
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
            void updateProject(target, { title: title().trim(), hex_color: color() });
          }
        }}
      >
        <View class="flex-col gap-[10px]">
          <TextField label="名称" value={title()} onChange={(e) => title.set(e.value)} />
          <ColorField color={color()} onPick={(hex) => color.set(hex)} />
        </View>
      </Dialog>

      <Dialog
        open={confirmDelete() != null}
        title="删除项目"
        summary="项目会进入回收站；其下任务保留。"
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
            await request("project.delete", { id: target.id });
            await refresh();
          } catch (err) {
            showToast(`删除项目失败：${String(err)}`);
          }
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
  });
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="关于" />
      <Card>
        <View class="p-[12px] flex-col gap-[4px]">
          <UiText textType="body2">
            {info.name ?? "Orbit"} · {info.version ?? ""} ({info.build ?? 0})
          </UiText>
          <Text class="text-[12px] text-muted-foreground">
            Native Shell 0.9 · 本地优先 · 无账号 · 无遥测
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
      <SmallTitle text="更新日志" />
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
      <SmallTitle text="通用" />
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
      <SmallTitle text="快捷键" />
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

// 设置页数据只在首次进入时拉一次（通知历史/备份列表）；动作成功后各自刷新。
let settingsDataLoaded = false;

export function SettingsView() {
  effect(() => {
    if (settingsDataLoaded) return;
    settingsDataLoaded = true;
    void loadNotifications();
    void loadBackups();
  });
  return (
    <View class="flex-1 min-h-0 flex-row">
      <View testID="settings-nav" class="w-[184px] h-full shrink-0 flex-col border-r border-border bg-background p-[8px] gap-[2px]">
        <View class="px-[12px] pt-[8px] pb-[12px]">
          <Text class="text-[15px] font-semibold text-foreground">设置</Text>
        </View>
        <Each of={SETTINGS_SECTIONS} key={(section) => section.key}>
          {(section) => (
            <View
              class={
                settingsSection() === section().key
                  ? "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] bg-accent"
                  : "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] active:bg-muted"
              }
              testID={`settings-nav-${section().key}`}
              accessibilityLabel={section().label}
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
        <View class="flex-1" />
        <View class="px-[12px] py-[8px]">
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
