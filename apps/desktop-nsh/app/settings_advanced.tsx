// 设置页高级分区：主密码、同步密钥恢复、冲突留档、云端备份、日历、摘要、回顾、诊断维护。
// 业务全部经 store 的 JSON 路由；本文件只做表单与列表呈现。
import {
  appInfo,
  Clipboard,
  computed,
  effect,
  fpsEnabled,
  linkedSignal,
  perfStats,
  platform,
  setFpsEnabled,
  setFpsMode,
  signal,
  Text,
  View,
} from "nsh";
import {
  testDataConfirmCopy,
  type TestDataAction,
  type TestDataConfirmStep,
} from "./testdata";
import {
  Button,
  Card,
  Checkbox,
  Dialog,
  ProgressIndicator,
  Spinner,
  ScrollArea,
  UiText,
  SettingsTitle,
  PreferenceSwitch,
  TextField,
} from "./kit";
import {
  cancelHolidayUpdate,
  changelog,
  changeMasterPassword,
  changeSyncPassword,
  cleanupCloudUnused,
  cleanupUnusedAttachments,
  clearConflicts,
  clearHolidayProgress,
  clearMasterPassword,
  cloudBackups,
  cloudUnused,
  conflicts,
  dataDir,
  devSeedBusy,
  devSeedClear,
  devSeedDemo,
  devSeedResult,
  diagnostics,
  digestPrefs,
  digestPreview,
  dismissConflict,
  exportSyncBundle,
  fetchHolidayRange,
  fetchHolidayYear,
  formatBytes,
  forgetSyncPasswordCache,
  gcCloudOrphanChunks,
  holidayMeta,
  holidayProgress,
  holidayUpdating,
  holidays,
  importSyncBundle,
  initMasterPassword,
  loadChangelog,
  loadCloudBackups,
  loadConflicts,
  loadDiagnostics,
  loadDigestPrefs,
  loadDigestSummary,
  loadHolidays,
  loadReviewDue,
  loadRuntimeInfo,
  loadUnusedAttachments,
  lockSyncCrypto,
  maintenanceResult,
  markReviewed,
  previewCloudBackup,
  pruneLogs,
  rekeyCloud,
  request,
  restoreCloudBackup,
  restoreConflict,
  reviewDue,
  runMaintenance,
  runtimeInfo,
  saveDigestPrefs,
  scanCloudUnused,
  setHolidayAuto,
  showToast,
  snoozeReview,
  syncBusy,
  syncCrypto,
  unlockSyncPassword,
  updateHolidays,
  upgradeSyncV2,
  unusedAttachments,
} from "./store";
import { formatDateTime } from "./format";
import {
  groupHolidaysByYear,
  HOLIDAY_FETCH_YEAR_MIN,
  holidayFetchYearMax,
  holidayMdLabel,
  holidayMetaLines,
  holidayProgressLabel,
  holidayProgressPercent,
  summarizeHolidayCache,
  validateHolidayYearRange,
} from "./holiday_settings";
import {
  databaseModeDetail,
  databaseModeLabel,
  logPathSummary,
  NSH_SHELL_LABEL,
  perfStatsSummary,
  platformArchLabel,
} from "./about";
import {
  BACKUP_TABLE_LABELS,
  orderedTableCounts,
  sampleTaskTitles,
} from "./backuppreview";
import {
  conflictDecisionText,
  conflictFieldLabel,
  conflictOutcomeText,
  conflictSideLabel,
  conflictTableLabel,
  diffConflictFields,
  formatConflictTime,
  formatConflictValue,
  parseConflictPayload,
} from "./conflict";
import type { BackupPreview, CloudBackupEntry, SyncConflict } from "./types";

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

// ══════════════ 主密码（数据库加密）══════════════

export function SecuritySection() {
  const hasPassword = signal(false);
  const password = signal("");
  const passwordConfirm = signal("");
  const oldPassword = signal("");
  const newPassword = signal("");
  const newPasswordConfirm = signal("");
  const clearPassword = signal("");
  const clearError = signal("");
  const statusError = signal("");
  const confirmClear = signal(false);
  const busy = signal(false);

  const refreshStatus = async () => {
    try {
      const result = await request<{ hasPassword: boolean }>("master.has");
      hasPassword.set(result.hasPassword);
      statusError.set("");
    } catch (error) {
      // 读取失败不降级为「未设置」（避免误开加密迁移），保留错误态与重试。
      statusError.set(`读取主密码状态失败：${String((error as { message?: string })?.message ?? error)}`);
    }
  };
  effect(() => {
    void refreshStatus();
  });

  const mismatchEnable = () =>
    passwordConfirm() !== "" && passwordConfirm() !== password();
  const mismatchChange = () =>
    newPasswordConfirm() !== "" && newPasswordConfirm() !== newPassword();

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="安全" />
      <Card>
        <If when={statusError() !== ""}>
          <Row title="主密码状态读取失败" summary={statusError()}>
            <Button size="sm" onPress={() => void refreshStatus()}>
              重试
            </Button>
          </Row>
        </If>
        <If when={statusError() === ""}>
          <Row
            title="主密码"
            summary={
              hasPassword() ? "数据库已加密，启动时需解锁" : "设置后数据库加密，启动需输入密码"
            }
          >
            <If when={hasPassword()}>
              <Button
                size="sm"
                variant="destructive"
                onPress={() => {
                  clearPassword.set("");
                  clearError.set("");
                  confirmClear.set(true);
                }}
              >
                清除主密码
              </Button>
            </If>
          </Row>
          <If when={!hasPassword()}>
            <View class="px-[16px] pb-[12px] flex-col gap-[8px]">
              <TextField
                label="主密码"
                masked
                size="sm"
                value={password()}
                onChange={(e) => password.set(e.value)}
              />
              <TextField
                label="确认主密码"
                masked
                size="sm"
                value={passwordConfirm()}
                error={mismatchEnable() ? "两次输入不一致" : undefined}
                onChange={(e) => passwordConfirm.set(e.value)}
              />
              <Button
                size="sm"
                disabled={
                  busy() ||
                  password().trim().length < 4 ||
                  passwordConfirm() !== password()
                }
                onPress={async () => {
                  busy.set(true);
                  try {
                    if (await initMasterPassword(password())) {
                      password.set("");
                      passwordConfirm.set("");
                      await refreshStatus();
                    }
                  } finally {
                    busy.set(false);
                  }
                }}
              >
                启用主密码
              </Button>
            </View>
          </If>
          <If when={hasPassword()}>
            <View class="px-[16px] pb-[12px] flex-col gap-[8px]">
              <TextField
                label="当前主密码"
                masked
                size="sm"
                value={oldPassword()}
                onChange={(e) => oldPassword.set(e.value)}
              />
              <TextField
                label="新主密码"
                masked
                size="sm"
                value={newPassword()}
                onChange={(e) => newPassword.set(e.value)}
              />
              <TextField
                label="确认新主密码"
                masked
                size="sm"
                value={newPasswordConfirm()}
                error={mismatchChange() ? "两次输入不一致" : undefined}
                onChange={(e) => newPasswordConfirm.set(e.value)}
              />
              <View class="flex-row items-center gap-[8px]">
                <Button
                  size="sm"
                  disabled={
                    busy() ||
                    newPassword().trim().length < 4 ||
                    newPasswordConfirm() !== newPassword()
                  }
                  onPress={async () => {
                    busy.set(true);
                    try {
                      if (await changeMasterPassword(oldPassword(), newPassword())) {
                        oldPassword.set("");
                        newPassword.set("");
                        newPasswordConfirm.set("");
                      }
                    } finally {
                      busy.set(false);
                    }
                  }}
                >
                  修改主密码
                </Button>
              </View>
            </View>
          </If>
        </If>
        <Dialog
          open={confirmClear()}
          title="清除主密码"
          summary="数据库将迁移回明文；请确认本机磁盘安全。此操作不可撤销。"
          cancelText="取消"
          confirmText="清除"
          destructive
          onOpenChange={(e) => {
            confirmClear.set(e.open);
            if (!e.open) {
              clearPassword.set("");
              clearError.set("");
            }
          }}
          onConfirm={async () => {
            const pwd = clearPassword();
            if (!pwd.trim()) {
              clearError.set("请输入当前主密码");
              return;
            }
            try {
              const verify = await request<{ valid: boolean }>("master.verify", {
                password: pwd,
              });
              if (!verify.valid) {
                clearError.set("当前主密码不正确");
                return;
              }
            } catch (error) {
              clearError.set(
                `验证失败：${String((error as { message?: string })?.message ?? error)}`,
              );
              return;
            }
            clearError.set("");
            if (await clearMasterPassword()) {
              clearPassword.set("");
              confirmClear.set(false);
              await refreshStatus();
            }
          }}
        >
          <TextField
            label="当前主密码"
            masked
            size="sm"
            accessibilityLabel="清除前验证主密码"
            value={clearPassword()}
            error={clearError() !== "" ? clearError() : undefined}
            onChange={(e) => {
              clearPassword.set(e.value);
              clearError.set("");
            }}
          />
        </Dialog>
      </Card>
    </View>
  );
}

// ══════════════ 同步密钥恢复 ══════════════

export function SyncRecoverySection() {
  const oldPassword = signal("");
  const newPassword = signal("");
  const bundleText = signal("");
  const bundlePassword = signal("");
  const bundleForce = signal(false);
  const unlockPw = signal("");
  const upgradePw = signal("");
  const confirmRekey = signal(false);
  const confirmUpgrade = signal(false);
  const confirmImport = signal(false);
  const confirmForget = signal(false);
  const canUpgradeV2 = () => syncCrypto().hasPassword && syncCrypto().version !== "v2";
  const doImportBundle = async () => {
    try {
      await importSyncBundle(JSON.parse(bundleText()), bundlePassword(), bundleForce());
    } catch {
      showToast("密钥包 JSON 非法");
    }
  };

  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="同步密钥" />
      <Card>
        <Row
          title="密钥状态"
          summary={
            syncCrypto().unlocked
              ? `已解锁（${syncCrypto().version ?? "v1"}）`
              : syncCrypto().hasPassword
                ? "已设置但未解锁"
                : "尚未设置同步密码"
          }
        >
          <If when={syncCrypto().unlocked}>
            <Button size="sm" onPress={() => lockSyncCrypto()}>
              锁定
            </Button>
          </If>
        </Row>
        <Row
          title="本机密码缓存"
          summary="系统钥匙串记住的同步密码；清除后下次启动需重新输入（当前会话保持解锁）"
        >
          <Button
            size="sm"
            disabled={!syncCrypto().hasPassword}
            onPress={() => confirmForget.set(true)}
          >
            忘记本机密码缓存
          </Button>
        </Row>
        <If when={syncCrypto().hasPassword && !syncCrypto().unlocked}>
          <View class="px-[16px] pb-[12px] flex-col gap-[8px]">
            <UiText textType="footnote2" tone="muted">
              路径一：输入云同步密码解锁。若此密码正是加密云端的密码，解锁后回到同步设置点「立即同步」完成对账。
            </UiText>
            <TextField
              label="云同步密码"
              masked
              size="sm"
              value={unlockPw()}
              onChange={(e) => unlockPw.set(e.value)}
            />
            <Button
              size="sm"
              disabled={syncBusy() || unlockPw().trim() === ""}
              onPress={async () => {
                const pw = unlockPw();
                await unlockSyncPassword(pw);
                unlockPw.set("");
              }}
            >
              解锁密钥
            </Button>
          </View>
        </If>
        <View class="px-[16px] pb-[12px] flex-col gap-[8px]">
          <TextField
            label="当前同步密码"
            masked
            size="sm"
            value={oldPassword()}
            onChange={(e) => oldPassword.set(e.value)}
          />
          <TextField
            label="新同步密码"
            masked
            size="sm"
            value={newPassword()}
            onChange={(e) => newPassword.set(e.value)}
          />
          <View class="flex-row items-center gap-[8px] flex-wrap">
            <Button
              size="sm"
              disabled={syncBusy() || newPassword().trim().length < 6}
              onPress={async () => {
                await changeSyncPassword(oldPassword(), newPassword());
                oldPassword.set("");
                newPassword.set("");
              }}
            >
              修改同步密码
            </Button>
            <Button size="sm" onPress={() => void exportSyncBundle().then((bundle) => {
              if (bundle != null) bundleText.set(JSON.stringify(bundle, null, 2));
            })}>
              导出密钥包
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={syncBusy()}
              onPress={() => confirmRekey.set(true)}
            >
              重加密云端（KeyMismatch 恢复）
            </Button>
          </View>
          <If when={canUpgradeV2()}>
            <UiText textType="footnote2" tone="muted">
              路径二：v1 密钥方案升级到 v2（密码确定性派生，云端全量重传）。
            </UiText>
            <TextField
              label="同步密码（升级 v2）"
              masked
              size="sm"
              value={upgradePw()}
              onChange={(e) => upgradePw.set(e.value)}
            />
            <Button
              size="sm"
              disabled={syncBusy() || upgradePw().trim().length < 6}
              onPress={() => confirmUpgrade.set(true)}
            >
              升级密钥方案到 v2
            </Button>
          </If>
          <If when={bundleText() !== ""}>
            <UiText textType="footnote2" tone="muted">
              密钥包已导出到下方文本框，可复制到另一设备导入：
            </UiText>
            <TextField
              label="密钥包 JSON"
              size="sm"
              value={bundleText()}
              onChange={(e) => bundleText.set(e.value)}
            />
          </If>
          <TextField
            label="导入密钥包（粘贴 JSON）"
            size="sm"
            value={bundleText()}
            onChange={(e) => bundleText.set(e.value)}
          />
          <TextField
            label="密钥包密码"
            masked
            size="sm"
            value={bundlePassword()}
            onChange={(e) => bundlePassword.set(e.value)}
          />
          <PreferenceSwitch
            title="强制覆盖本地密钥"
            summary="本地已有不同密钥时需开启"
            checked={bundleForce()}
            onChange={(e) => bundleForce.set(e.checked)}
          />
          <Button
            size="sm"
            disabled={bundleText().trim() === "" || bundlePassword().trim() === ""}
            onPress={() => {
              if (bundleForce()) confirmImport.set(true);
              else void doImportBundle();
            }}
          >
            导入密钥包
          </Button>
        </View>
      </Card>
      <Dialog
        open={confirmRekey()}
        title="以本机为准重置云端"
        summary="将以本机同步密钥重加密云端全部数据（模块与附件），当前云端内容会被覆盖且不可恢复。确认后其他设备需重新同步。"
        cancelText="取消"
        confirmText="确认重置云端"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmRekey.set(false);
        }}
        onConfirm={() => {
          confirmRekey.set(false);
          void rekeyCloud();
        }}
      />
      <Dialog
        open={confirmUpgrade()}
        title="升级密钥方案到 v2"
        summary="将把本机密钥方案升级为 v2（密码确定性派生）并全量重传云端；其他设备输入相同密码即可同步。"
        cancelText="取消"
        confirmText="确认升级"
        onOpenChange={(e) => {
          if (!e.open) confirmUpgrade.set(false);
        }}
        onConfirm={() => {
          const pw = upgradePw();
          confirmUpgrade.set(false);
          upgradePw.set("");
          void upgradeSyncV2(pw);
        }}
      />
      <Dialog
        open={confirmImport()}
        title="本机已存在同步密钥"
        summary="强制覆盖会替换本机同步密钥，若未先导出旧密钥包将无法恢复旧云端内容。"
        cancelText="取消"
        confirmText="仍然导入"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmImport.set(false);
        }}
        onConfirm={() => {
          confirmImport.set(false);
          void doImportBundle();
        }}
      />
      <Dialog
        open={confirmForget()}
        title="忘记本机密码缓存"
        testID="forget-sync-cache-dialog"
        summary="将清除系统钥匙串里的同步密码缓存；当前会话仍保持解锁，下次启动需要重新输入同步密码。"
        cancelText="取消"
        confirmText="清除缓存"
        destructive
        onOpenChange={(e) => confirmForget.set(e.open)}
        onConfirm={() => {
          confirmForget.set(false);
          void forgetSyncPasswordCache();
        }}
      />
    </View>
  );
}

// ══════════════ 冲突留档 ══════════════

export function ConflictSection() {
  const onlyPending = signal(true);
  const expandedId = signal<number | null>(null);
  const restoreTarget = signal<SyncConflict | null>(null);
  const clearOpen = signal(false);
  effect(() => {
    void loadConflicts(onlyPending());
  });
  const pendingCount = () => conflicts().filter((row) => row.resolution === "unresolved").length;
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="冲突记录" />
      <UiText textType="body2" tone="muted">
        多端同时改同一条数据时，本端会保留被覆盖的那一版。在此查看差异并恢复到该版本。本表仅存本机，不随云同步。
      </UiText>
      <Card>
        <Row
          title="冲突列表"
          summary={onlyPending() ? `待处理 ${pendingCount()} 条` : `共 ${conflicts().length} 条`}
        />
        <View class="px-[16px] pb-[10px] flex-row items-center gap-[6px] flex-wrap">
          <Button
            size="sm"
            variant={onlyPending() ? "primary" : "default"}
            onPress={() => {
              expandedId.set(null);
              onlyPending.set(true);
            }}
          >
            待处理
          </Button>
          <Button
            size="sm"
            variant={!onlyPending() ? "primary" : "default"}
            onPress={() => {
              expandedId.set(null);
              onlyPending.set(false);
            }}
          >
            全部
          </Button>
          <Button size="sm" onPress={() => void loadConflicts(onlyPending())}>
            刷新
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={conflicts().length === 0}
            onPress={() => clearOpen.set(true)}
          >
            清空记录
          </Button>
        </View>
        <If when={conflicts().length === 0}>
          <View class="px-[16px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              暂无冲突；多端并发修改同一记录后会在这里留档。
            </UiText>
          </View>
        </If>
        <Each of={conflicts()} key={(row) => row.id}>
          {(row) => {
            const loser = computed(() => parseConflictPayload(row().loser_payload));
            const winner = computed(() => parseConflictPayload(row().winner_payload));
            const broken = computed(() => loser() === null || winner() === null);
            const diffs = computed(() => {
              const l = loser();
              const w = winner();
              return l != null && w != null ? diffConflictFields(l, w) : [];
            });
            const open = computed(() => expandedId() === row().id && !broken());
            return (
              <View class="px-[16px] py-[10px] flex-col gap-[6px] border-t border-border">
                <View class="flex-row items-start gap-[8px]">
                  <View class="flex-1 min-w-0 flex-col gap-[2px]">
                    <Text class="text-[13px] text-foreground line-clamp-1">
                      {row().record_title || row().record_uuid}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground">
                      {conflictTableLabel(row().table_name)} ·{" "}
                      {conflictOutcomeText(row().loser_side)} ·{" "}
                      {conflictDecisionText(row().decision)} ·{" "}
                      {formatConflictTime(row().created_at)}
                      {row().resolution === "restored" ? " · 已恢复" : ""}
                      {row().resolution === "dismissed" ? " · 已忽略" : ""}
                    </Text>
                    <If when={broken()}>
                      <Text class="text-[12px] text-destructive">
                        冲突载荷解析失败，无法比较字段差异或恢复；请保留此记录并联系支持。
                      </Text>
                    </If>
                  </View>
                  <View class="flex-row items-center gap-[6px]">
                    <Button
                      size="sm"
                      disabled={broken()}
                      onPress={() => expandedId.set(open() ? null : row().id)}
                    >
                      {broken()
                        ? "载荷损坏"
                        : open()
                          ? "收起"
                          : `查看差异（${diffs().length}）`}
                    </Button>
                    <If when={row().resolution === "unresolved"}>
                      <Button
                        size="sm"
                        disabled={broken()}
                        onPress={() => restoreTarget.set(row())}
                      >
                        恢复
                      </Button>
                      <Button size="sm" onPress={() => void dismissConflict(row().id)}>
                        忽略
                      </Button>
                    </If>
                  </View>
                </View>
                <If when={open()}>
                  <ScrollArea class="max-h-[260px] w-full">
                    <View class="rounded-[12px] border border-border overflow-hidden">
                      <View class="flex-row bg-muted/40 px-[10px] py-[6px] gap-[8px]">
                        <Text class="w-[100px] shrink-0 text-[12px] text-muted-foreground">
                          字段
                        </Text>
                        <Text class="flex-1 text-[12px] text-muted-foreground">
                          当前（胜方 · {conflictSideLabel(row().winner_side)}）
                        </Text>
                        <Text class="flex-1 text-[12px] text-muted-foreground">
                          被覆盖（败方 · {conflictSideLabel(row().loser_side)}）
                        </Text>
                      </View>
                      <If when={diffs().length === 0}>
                        <Text class="px-[10px] py-[8px] text-[12px] text-muted-foreground">
                          两侧业务字段无可见差异（差异可能只存在于记录元数据）。
                        </Text>
                      </If>
                      <Each of={diffs()} key={(d) => d.key}>
                        {(d) => (
                          <View class="flex-row px-[10px] py-[6px] gap-[8px] border-t border-border">
                            <Text class="w-[100px] shrink-0 text-[12px] text-muted-foreground line-clamp-1">
                              {conflictFieldLabel(d().key)}
                            </Text>
                            <Text class="flex-1 text-[12px] text-foreground">
                              {formatConflictValue(d().key, d().after)}
                            </Text>
                            <Text class="flex-1 text-[12px] text-destructive">
                              {formatConflictValue(d().key, d().before)}
                            </Text>
                          </View>
                        )}
                      </Each>
                    </View>
                  </ScrollArea>
                </If>
              </View>
            );
          }}
        </Each>
      </Card>
      <Dialog
        open={clearOpen()}
        title="清空冲突记录"
        summary={`将删除全部 ${conflicts().length} 条本地冲突记录，此操作不可撤销。记录仅存于本机，不影响任务数据与云同步。`}
        cancelText="取消"
        confirmText="确认清空"
        destructive
        onOpenChange={(e) => {
          if (!e.open) clearOpen.set(false);
        }}
        onConfirm={() => {
          clearOpen.set(false);
          void clearConflicts();
        }}
      />
      <Dialog
        open={restoreTarget() != null}
        title="恢复为败方版本"
        summary={`将把「${restoreTarget()?.record_title || restoreTarget()?.record_uuid || ""}」的内容回放为被覆盖的那一版，并作为一次新的本端修改参与同步。当前内容会被覆盖，且不会另存副本。`}
        cancelText="取消"
        confirmText="确认恢复"
        onOpenChange={(e) => {
          if (!e.open) restoreTarget.set(null);
        }}
        onConfirm={() => {
          const target = restoreTarget();
          restoreTarget.set(null);
          if (target) void restoreConflict(target.id);
        }}
      />
    </View>
  );
}

// ══════════════ 云端备份 ══════════════

export function CloudBackupSection() {
  const confirmCloudRestore = signal<{ entry: CloudBackupEntry; schemaMismatch: boolean } | null>(
    null,
  );
  const cloudRestoreIgnore = signal(false);
  const previewTarget = signal<{ entry: CloudBackupEntry; preview: BackupPreview } | null>(null);
  effect(() => {
    void loadCloudBackups();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="云端备份" />
      <Card>
        <Row title="云端 backups/" summary="与本地备份同源，恢复前先预览">
          <Button size="sm" onPress={() => void loadCloudBackups()}>
            刷新
          </Button>
        </Row>
        <If when={cloudBackups().length === 0}>
          <View class="px-[16px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              暂无云端备份（需先配置并解锁同步）
            </UiText>
          </View>
        </If>
        <Each of={cloudBackups()} key={(entry) => entry.cloud_path}>
          {(entry) => (
            <View class="h-[52px] flex-row items-center gap-[8px] px-[16px] border-t border-border">
              <View class="flex-1 min-w-0 flex-col">
                <Text class="text-[12px] text-foreground">{entry().name}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {formatBytes(entry().size_bytes)} · {formatDateTime(entry().modified_at)}
                </Text>
              </View>
              <Button
                size="sm"
                accessibilityLabel={`预览云端备份 ${entry().name}`}
                onPress={async () => {
                  const preview = await previewCloudBackup(entry());
                  if (preview) previewTarget.set({ entry: entry(), preview });
                }}
              >
                预览
              </Button>
              <Button
                size="sm"
                variant="destructive"
                accessibilityLabel={`恢复云端备份 ${entry().name}`}
                onPress={async () => {
                  const cached =
                    previewTarget()?.entry.cloud_path === entry().cloud_path
                      ? previewTarget()!.preview
                      : await previewCloudBackup(entry());
                  if (!cached) return;
                  cloudRestoreIgnore.set(false);
                  confirmCloudRestore.set({
                    entry: entry(),
                    schemaMismatch: cached.schema_mismatch,
                  });
                }}
              >
                恢复
              </Button>
            </View>
          )}
        </Each>
      </Card>
      <Dialog
        open={previewTarget() != null}
        title="云端备份预览"
        summary={previewTarget()?.entry.name ?? ""}
        cancelText="关闭"
        onOpenChange={(e) => {
          if (!e.open) previewTarget.set(null);
        }}
      >
        <If when={previewTarget() != null}>
          <ScrollArea class="max-h-[380px] w-full">
            <View class="flex-col gap-[6px]">
              <Text class="text-[12px] text-muted-foreground">
                备份时间：
                {formatDateTime(previewTarget()!.preview.manifest.created_at_ts * 1000)}
                {previewTarget()!.preview.manifest.device_name
                  ? ` · 来自 ${previewTarget()!.preview.manifest.device_name}`
                  : ""}
                {previewTarget()!.preview.manifest.app_version
                  ? ` · v${previewTarget()!.preview.manifest.app_version}`
                  : ""}
              </Text>
              <If when={previewTarget()!.preview.schema_mismatch}>
                <Text class="text-[12px] text-destructive">
                  schema（{previewTarget()!.preview.manifest.schema_version}）与当前应用（
                  {previewTarget()!.preview.current_schema_version}）不一致，恢复时需二次确认强制继续
                </Text>
              </If>
              <Text class="text-[13px] text-foreground">
                任务 {previewTarget()!.preview.task_stats.total}（存活{" "}
                {previewTarget()!.preview.task_stats.alive} · 已完成{" "}
                {previewTarget()!.preview.task_stats.done} · 已删{" "}
                {previewTarget()!.preview.task_stats.deleted}）
              </Text>
              <Each
                of={orderedTableCounts(previewTarget()!.preview.manifest.table_counts)}
                key={(row) => row[0]}
              >
                {(row) => (
                  <Text class="text-[12px] text-muted-foreground">
                    {BACKUP_TABLE_LABELS[row()[0]] ?? row()[0]}：{row()[1]}
                  </Text>
                )}
              </Each>
              <If when={sampleTaskTitles(previewTarget()!.preview.sample_tasks).length > 0}>
                <Text class="text-[12px] font-medium text-foreground">样例任务</Text>
                <Each
                  of={sampleTaskTitles(previewTarget()!.preview.sample_tasks)}
                  key={(title) => title}
                >
                  {(title) => (
                    <Text class="text-[12px] text-muted-foreground line-clamp-1">
                      · {title()}
                    </Text>
                  )}
                </Each>
              </If>
            </View>
          </ScrollArea>
        </If>
      </Dialog>
      <Dialog
        open={confirmCloudRestore() != null}
        title="从云端备份恢复"
        testID="cloud-restore-dialog"
        summary={
          confirmCloudRestore()?.schemaMismatch
            ? "当前数据库内容将被云端备份替换，建议先导出本地备份。此备份 schema 与当前应用不一致，需勾选强制继续。"
            : "当前数据库内容将被云端备份替换，建议先导出本地备份。"
        }
        cancelText="取消"
        confirmText="恢复"
        destructive
        onOpenChange={(e) => {
          if (!e.open) {
            confirmCloudRestore.set(null);
            cloudRestoreIgnore.set(false);
          }
        }}
        onConfirm={() => {
          const target = confirmCloudRestore();
          if (!target) return;
          if (target.schemaMismatch && !cloudRestoreIgnore()) {
            showToast("schema 不一致：请先勾选「忽略 schema 差异」");
            return;
          }
          confirmCloudRestore.set(null);
          const ignore = target.schemaMismatch && cloudRestoreIgnore();
          cloudRestoreIgnore.set(false);
          void restoreCloudBackup(target.entry, ignore);
        }}
      >
        <If when={confirmCloudRestore()?.schemaMismatch}>
          <Checkbox
            checked={cloudRestoreIgnore()}
            onChange={(e) => cloudRestoreIgnore.set(e.checked)}
          >
            忽略 schema 差异并继续恢复
          </Checkbox>
        </If>
      </Dialog>
    </View>
  );
}

// ══════════════ 日历 / 摘要 / 回顾 ══════════════

export function CalendarSection() {
  const startYear = linkedSignal(() => String(new Date().getFullYear()));
  const endYear = linkedSignal(() => String(new Date().getFullYear() + 1));
  // null = 默认展开最新年份；用户点选后写死可见年份集合。
  const openYears = signal<number[] | null>(null);
  const fetchingYear = signal<number | null>(null);
  effect(() => {
    void loadHolidays();
  });
  const cache = () => summarizeHolidayCache(holidays());
  const groups = () => groupHolidaysByYear(holidays());
  const expandedYears = () => openYears() ?? (cache().years.length > 0 ? [cache().years[0]] : []);
  const toggleYear = (year: number) => {
    const current = expandedYears();
    openYears.set(
      current.includes(year) ? current.filter((y) => y !== year) : [...current, year],
    );
  };
  const refreshYear = async (year: number) => {
    fetchingYear.set(year);
    try {
      await fetchHolidayYear(year);
    } finally {
      fetchingYear.set(null);
    }
  };
  const metaLines = () => holidayMetaLines(holidayMeta());
  const progress = () => holidayProgress().progress;
  const progressPct = () => holidayProgressPercent(progress());
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="日历" />
      <Card>
        <PreferenceSwitch
          title="每月自动更新"
          summary="节假日放假/调休数据每月联网更新一次（跨月后首次启动即拉取），也可在日历页手动更新"
          checked={holidayMeta()?.auto_enabled ?? true}
          onChange={(e) => void setHolidayAuto(e.checked)}
        />
        <View class="px-[16px] pb-[12px] flex-col gap-[4px]">
          <Text class="text-[12px] text-muted-foreground">{metaLines().lastUpdate}</Text>
          <If when={metaLines().lastAttempt != null}>
            <Text class="text-[12px] text-muted-foreground">{metaLines().lastAttempt}</Text>
          </If>
          <If when={metaLines().failure != null}>
            <Text class="text-[12px] text-destructive">{metaLines().failure}</Text>
          </If>
          <Text class="text-[12px] text-muted-foreground">
            提示：关闭自动更新后仍可手动更新与按年份补写；本机设置，不随云同步。
          </Text>
        </View>
      </Card>

      <Card>
        <Row
          title="数据缓存"
          summary={
            cache().total === 0
              ? "暂无节假日缓存（未缓存的年份回落内置表，日历照常显示徽标）"
              : `共 ${cache().total} 条（放假 ${cache().offDays} · 补班 ${cache().workdays}）· 覆盖年份 ${cache().years.join("、")}`
          }
        >
          <If when={holidayUpdating()}>
            <Button size="sm" variant="destructive" onPress={() => void cancelHolidayUpdate()}>
              取消
            </Button>
          </If>
          <If when={!holidayUpdating()}>
            <Button size="sm" onPress={() => void updateHolidays()}>
              立即更新
            </Button>
          </If>
        </Row>
        <Row
          title="按年份范围获取"
          summary={`联网拉取整年数据（${HOLIDAY_FETCH_YEAR_MIN} ~ 明年），单年失败自动跳过、连续失败即中止；失败时旧缓存保留`}
        >
          <View class="w-[64px]">
            <TextField
              size="sm"
              accessibilityLabel="起始年份"
              value={startYear()}
              onChange={(e) => startYear.set(e.value.replace(/[^0-9]/g, ""))}
            />
          </View>
          <Text class="text-[12px] text-muted-foreground">–</Text>
          <View class="w-[64px]">
            <TextField
              size="sm"
              accessibilityLabel="结束年份"
              value={endYear()}
              onChange={(e) => endYear.set(e.value.replace(/[^0-9]/g, ""))}
            />
          </View>
          <Button
            size="sm"
            disabled={holidayUpdating()}
            onPress={() => {
              const range = validateHolidayYearRange(startYear(), endYear());
              if (!range.ok) {
                showToast(range.message);
                return;
              }
              if (range.start === range.end) void refreshYear(range.start);
              else void fetchHolidayRange(range.start, range.end);
            }}
          >
            拉取区间
          </Button>
        </Row>
        <If when={holidayUpdating() || progress() != null}>
          <View testID="holiday-progress" class="px-[16px] pb-[12px] flex-col gap-[6px]">
            <View class="flex-row items-center gap-[8px]">
              <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground line-clamp-1">
                {holidayProgressLabel(progress()) || "准备更新…"}
              </Text>
              <If when={holidayUpdating()}>
                <Button
                  size="xs"
                  variant="destructive"
                  onPress={() => void cancelHolidayUpdate()}
                >
                  取消
                </Button>
              </If>
              <If when={!holidayUpdating()}>
                <Button size="xs" onPress={clearHolidayProgress}>
                  收起
                </Button>
              </If>
            </View>
            <If when={progressPct() == null}>
              <Spinner size={14} />
            </If>
            <If when={progressPct() != null}>
              <ProgressIndicator variant="linear" value={(progressPct() ?? 0) / 100} />
            </If>
          </View>
        </If>
        <Each of={groups()} key={(group) => group.year}>
          {(group) => (
            <View class="border-t border-border">
              <View class="min-h-[48px] flex-row items-center gap-[8px] px-[16px]">
                <View
                  class="flex-1 min-w-0 flex-row items-center gap-[8px] h-[48px]"
                  role="button"
                  accessibilityLabel={`${expandedYears().includes(group().year) ? "收起" : "展开"} ${group().year} 年节假日`}
                  onPress={() => toggleYear(group().year)}
                >
                  <Text class="text-[13px] font-medium text-foreground">
                    {group().year} 年（{group().items.length} 条）
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    {expandedYears().includes(group().year) ? "收起" : "展开"}
                  </Text>
                </View>
                <Button
                  size="xs"
                  accessibilityLabel={`更新 ${group().year} 年`}
                  disabled={holidayUpdating()}
                  onPress={() => void refreshYear(group().year)}
                >
                  {fetchingYear() === group().year ? "更新中…" : "更新该年"}
                </Button>
              </View>
              <If when={expandedYears().includes(group().year)}>
                <View class="px-[16px] pb-[10px] flex-col gap-[4px]">
                  <Each of={group().items} key={(item) => item.date}>
                    {(item) => (
                      <View class="min-h-[24px] flex-row items-center gap-[8px]">
                        <Text class="w-[56px] shrink-0 text-[12px] text-muted-foreground tabular-nums">
                          {holidayMdLabel(item().date)}
                        </Text>
                        <View
                          class={
                            item().is_holiday
                              ? "w-[18px] h-[18px] shrink-0 items-center justify-center rounded-[4px] bg-primary"
                              : "w-[18px] h-[18px] shrink-0 items-center justify-center rounded-[4px] bg-destructive"
                          }
                        >
                          <Text
                            class={
                              item().is_holiday
                                ? "text-[10px] font-semibold text-primary-foreground"
                                : "text-[10px] font-semibold text-destructive-foreground"
                            }
                          >
                            {item().is_holiday ? "休" : "班"}
                          </Text>
                        </View>
                        <Text class="flex-1 min-w-0 text-[12px] text-foreground line-clamp-1">
                          {item().name}
                        </Text>
                      </View>
                    )}
                  </Each>
                </View>
              </If>
            </View>
          )}
        </Each>
      </Card>
    </View>
  );
}

export function DigestSection() {
  // 时间草稿跟随已保存偏好重算；用户输入后保持到偏好再次更新。
  const hour = linkedSignal(() => String(digestPrefs()?.hour ?? 9));
  const minute = linkedSignal(() => String(digestPrefs()?.minute ?? 0));
  effect(() => {
    void loadDigestPrefs();
    void loadDigestSummary();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="每日摘要" />
      <Card>
        <PreferenceSwitch
          title="启用每日摘要"
          summary="到点弹系统通知：今日待办 / 逾期 / 已完成"
          checked={digestPrefs()?.enabled ?? false}
          onChange={(e) =>
            void saveDigestPrefs(
              e.checked,
              Number(hour()) || 9,
              Number(minute()) || 0,
            )
          }
        />
        <Row title="触发时刻" summary={`${hour()}:${minute().padStart(2, "0")}`}>
          <View class="w-[56px]">
            <TextField size="sm" value={hour()} onChange={(e) => hour.set(e.value)} />
          </View>
          <View class="w-[56px]">
            <TextField size="sm" value={minute()} onChange={(e) => minute.set(e.value)} />
          </View>
          <Button
            size="sm"
            onPress={() =>
              void saveDigestPrefs(
                digestPrefs()?.enabled ?? false,
                Number(hour()) || 9,
                Number(minute()) || 0,
              )
            }
          >
            保存
          </Button>
        </Row>
        <If when={digestPreview() != null}>
          <View class="px-[16px] pb-[12px] flex-col gap-[4px]">
            <Text class="text-[13px] text-muted-foreground">
              今日待办 {digestPreview()!.due_today} · 逾期 {digestPreview()!.overdue} · 已完成{" "}
              {digestPreview()!.done_today}
            </Text>
            <Text class="text-[13px] text-foreground">{digestPreview()!.body ?? ""}</Text>
          </View>
        </If>
      </Card>
    </View>
  );
}

export function ReviewSection() {
  effect(() => {
    void loadReviewDue();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="项目回顾" />
      <Card>
        <Row title="到期回顾" summary="按项目回顾周期计算；可标记或暂缓 7 天">
          <Button size="sm" onPress={() => void loadReviewDue()}>
            刷新
          </Button>
        </Row>
        <If when={reviewDue().length === 0}>
          <View class="px-[16px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              暂无到期项目
            </UiText>
          </View>
        </If>
        <Each of={reviewDue()} key={(row) => row.project.id}>
          {(row) => (
            <View class="h-[48px] flex-row items-center gap-[8px] px-[16px] border-t border-border">
              <View
                class="w-[8px] h-[8px] rounded-full"
                style={{ backgroundColor: row().project.hex_color }}
              />
              <Text class="flex-1 text-[12px] text-foreground">{row().project.title}</Text>
              <Text class="text-[12px] text-muted-foreground">
                {row().overdue_days > 0 ? `逾期 ${row().overdue_days} 天` : "今天"} ·{" "}
                {row().open_task_count} 项
              </Text>
              <Button size="sm" onPress={() => void markReviewed(row().project.id)}>
                已回顾
              </Button>
              <Button size="sm" onPress={() => void snoozeReview(row().project.id, 7)}>
                7 天后
              </Button>
            </View>
          )}
        </Each>
      </Card>
    </View>
  );
}

// ══════════════ 诊断 / 维护 ══════════════

export function DiagnosticsSection() {
  effect(() => {
    void loadDiagnostics();
    void loadUnusedAttachments();
    void loadChangelog();
    void loadRuntimeInfo();
  });
  const info = appInfo();
  const toggleRuntimeSampling = () => {
    try {
      if (fpsEnabled()) {
        setFpsEnabled(false);
        return;
      }
      setFpsMode("hidden");
      setFpsEnabled(true);
      if (!fpsEnabled()) showToast("当前平台不支持运行时采样");
    } catch (err) {
      showToast(`运行时采样不可用：${String(err)}`);
    }
  };
  const copyRuntimePath = async (path: string, label: string) => {
    if (!path.trim()) {
      showToast(`没有可复制的${label}`);
      return;
    }
    try {
      await Clipboard.writeText(path);
      showToast(`已复制${label}`);
    } catch (err) {
      showToast(`复制失败：${String(err)}`);
    }
  };
  const cloudCleanupOpen = signal(false);
  const cloudSelected = signal<Set<string>>(new Set());
  const cloudItems = () => cloudUnused()?.items ?? [];
  const toggleCloudItem = (hash: string) => {
    const next = new Set(cloudSelected());
    if (next.has(hash)) next.delete(hash);
    else next.add(hash);
    cloudSelected.set(next);
  };
  const allCloudSelected = () =>
    cloudItems().length > 0 && cloudItems().every((item) => cloudSelected().has(item.hash));
  const toggleAllCloud = () => {
    cloudSelected.set(
      allCloudSelected() ? new Set() : new Set(cloudItems().map((item) => item.hash)),
    );
  };
  const selectedCloudBytes = () =>
    cloudItems()
      .filter((item) => cloudSelected().has(item.hash))
      .reduce((sum, item) => sum + Math.max(item.size_bytes ?? 0, item.cipher_bytes ?? 0), 0);

  // 本地孤儿附件选择清理（只动本机文件 + 账本行；云端对象保留，对齐 Tauri 口径）
  const localCleanupOpen = signal(false);
  const localSelected = signal<Set<string>>(new Set());
  const localItems = () => unusedAttachments();
  const toggleLocalItem = (hash: string) => {
    const next = new Set(localSelected());
    if (next.has(hash)) next.delete(hash);
    else next.add(hash);
    localSelected.set(next);
  };
  const allLocalSelected = () =>
    localItems().length > 0 && localItems().every((item) => localSelected().has(item.hash));
  const toggleAllLocal = () => {
    localSelected.set(
      allLocalSelected() ? new Set() : new Set(localItems().map((item) => item.hash)),
    );
  };
  const selectedLocalBytes = () =>
    localItems()
      .filter((item) => localSelected().has(item.hash))
      .reduce((sum, item) => sum + (item.size_bytes ?? 0), 0);
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="诊断与维护" />
      <Card>
        <View class="px-[16px] pt-[10px]">
          <Text class="text-[12px] font-semibold text-muted-foreground">运行时与日志</Text>
        </View>
        <Row
          title="运行时"
          summary={`${platformArchLabel(runtimeInfo()?.platform ?? platform.name, runtimeInfo()?.arch)} · ${NSH_SHELL_LABEL}`}
        />
        <Row title="数据库模式" summary={databaseModeDetail(runtimeInfo()?.encrypted)}>
          <Text class="text-[12px] text-muted-foreground">
            {databaseModeLabel(runtimeInfo()?.encrypted)}
          </Text>
        </Row>
        <Row title="数据目录" summary={dataDir() || runtimeInfo()?.dataDir || "—"}>
          <Button
            size="sm"
            accessibilityLabel="复制数据目录路径"
            disabled={!(dataDir() || runtimeInfo()?.dataDir)}
            onPress={() => void copyRuntimePath(dataDir() || runtimeInfo()?.dataDir || "", "数据目录路径")}
          >
            复制路径
          </Button>
        </Row>
        <Row title="日志文件" summary={logPathSummary(process.logFile)}>
          <If when={Boolean(process.logFile)}>
            <Button
              size="sm"
              accessibilityLabel="复制日志路径"
              onPress={() => void copyRuntimePath(process.logFile ?? "", "日志路径")}
            >
              复制路径
            </Button>
          </If>
        </Row>
        <Row title="运行时采样" summary={perfStatsSummary(perfStats(), fpsEnabled())}>
          <Button size="sm" accessibilityLabel="切换运行时采样" onPress={toggleRuntimeSampling}>
            {fpsEnabled() ? "停止采样" : "开始采样"}
          </Button>
        </Row>
        <View class="px-[16px] py-[10px] border-t border-border">
          <Text class="text-[12px] text-muted-foreground">
            NSH 无 DOM / JS 堆等价 API；运行时以帧率、掉帧比例与进程内存采样替代，无头或不支持平台明确显示暂不可用。
          </Text>
        </View>
      </Card>
      <Card>
        <View class="px-[16px] pt-[10px]">
          <Text class="text-[12px] font-semibold text-muted-foreground">本地存储与维护</Text>
        </View>
        <Row
          title="数据库"
          summary={
            diagnostics()
              ? `DB ${formatBytes(diagnostics()!.db_size_bytes)} · 墓碑 ${
                  diagnostics()!.tombstone_rows
                } · 附件缓存 ${formatBytes(diagnostics()!.attachment_cache_bytes)}/${
                  diagnostics()!.attachment_cache_files
                } 文件`
              : "加载中…"
          }
        >
          <Button size="sm" onPress={() => void loadDiagnostics()}>
            刷新
          </Button>
        </Row>
        <Row
          title="维护"
          summary={
            maintenanceResult()
              ? `回收 ${maintenanceResult()!.pages_reclaimed} 页 · WAL ${formatBytes(
                  maintenanceResult()!.wal_bytes_after_checkpoint,
                )} · 日志 ${maintenanceResult()!.log_rows_pruned} 行`
              : "WAL checkpoint / GC / ANALYZE / VACUUM"
          }
        >
          <Button size="sm" onPress={() => void runMaintenance()}>
            立即维护
          </Button>
        </Row>
        <Row title="日志清理" summary="活动与通知日志保留 90 天">
          <Button size="sm" onPress={() => void pruneLogs()}>
            清理日志
          </Button>
        </Row>
        <Row
          title="孤儿附件"
          summary={
            unusedAttachments().length > 0
              ? `${unusedAttachments().length} 个未引用对象`
              : "没有未引用附件"
          }
        >
          <Button size="sm" accessibilityLabel="扫描孤儿附件" onPress={() => void loadUnusedAttachments()}>
            扫描
          </Button>
          <Button
            size="sm"
            variant="destructive"
            accessibilityLabel="清理孤儿附件"
            disabled={unusedAttachments().length === 0}
            onPress={() => {
              localSelected.set(new Set());
              localCleanupOpen.set(true);
            }}
          >
            清理
          </Button>
        </Row>
        <Row
          title="云端孤儿附件"
          summary={
            cloudUnused() == null
              ? "需配置并解锁同步后扫描"
              : cloudUnused()!.items.length > 0
                ? `${cloudUnused()!.items.length} 个未引用云端对象`
                : "没有未引用云端对象"
          }
        >
          <Button size="sm" accessibilityLabel="扫描云端孤儿" onPress={() => void scanCloudUnused()}>
            扫描
          </Button>
          <Button
            size="sm"
            variant="destructive"
            accessibilityLabel="清理云端孤儿"
            disabled={cloudUnused() == null || cloudUnused()!.items.length === 0}
            onPress={() => {
              cloudSelected.set(new Set());
              cloudCleanupOpen.set(true);
            }}
          >
            清理
          </Button>
        </Row>
        <Row title="云端孤儿分桶" summary="清单无引用且超过 24 小时的数据分桶">
          <Button size="sm" accessibilityLabel="回收云端孤儿分桶" onPress={() => void gcCloudOrphanChunks()}>
            回收分桶
          </Button>
        </Row>
        <View class="px-[16px] py-[10px] flex-col gap-[2px] border-t border-border">
          <Text class="text-[12px] text-muted-foreground">
            数据目录：{dataDir() || "—"}
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            版本：{info.version ?? ""}（{info.development ? "开发构建" : "发布构建"}）· 更新日志{" "}
            {changelog().length} 版
          </Text>
        </View>
      </Card>
      <Dialog
        open={localCleanupOpen()}
        title="清理孤儿附件"
        summary="以下附件已无任何存活任务引用；仅删除本机文件与账本行，云端对象保留（多设备引用计数不可靠，宁可留孤儿也不误删）。"
        cancelText="取消"
        confirmText={`清理选中（${localSelected().size}）`}
        destructive
        onOpenChange={(e) => {
          if (!e.open) {
            localCleanupOpen.set(false);
            localSelected.set(new Set());
          }
        }}
        onConfirm={() => {
          const hashes = Array.from(localSelected());
          if (hashes.length === 0) return;
          localCleanupOpen.set(false);
          localSelected.set(new Set());
          void cleanupUnusedAttachments(hashes);
        }}
      >
        <View class="flex-row items-center justify-between gap-[8px]">
          <Text class="text-[12px] text-muted-foreground">
            已选 {localSelected().size} / {localItems().length} 项 ·{" "}
            {formatBytes(selectedLocalBytes())}
          </Text>
          <Button size="xs" accessibilityLabel="全选孤儿附件" onPress={toggleAllLocal}>
            {allLocalSelected() ? "取消全选" : "全选"}
          </Button>
        </View>
        <ScrollArea class="max-h-[300px] w-full">
          <View class="flex-col gap-[4px]">
            <Each of={localItems()} key={(item) => item.hash}>
              {(item) => (
                <View class="min-h-[44px] flex-row items-center gap-[8px] px-[8px] rounded-[10px] hover:bg-muted">
                  <Checkbox
                    checked={localSelected().has(item().hash)}
                    accessibilityLabel={`选择孤儿附件 ${item().original_name || item().hash.slice(0, 8)}`}
                    onChange={() => toggleLocalItem(item().hash)}
                  />
                  <View class="flex-1 min-w-0 flex-col">
                    <Text class="text-[13px] text-foreground line-clamp-1">
                      {item().original_name || item().hash.slice(0, 12)}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground">
                      {item().mime_type} · {formatBytes(item().size_bytes)} ·{" "}
                      {formatDateTime(item().created_at)}
                    </Text>
                  </View>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
      </Dialog>
      <Dialog
        open={cloudCleanupOpen()}
        title="清理云端孤儿附件"
        summary={`仅列出 ${
          Math.round((cloudUnused()?.min_age_secs ?? 0) / 86400) || 30
        } 天前上传且无任何设备引用的对象；删除的是云端密文副本，其他设备若仍持有本地文件会在下次同步自动重传。`}
        cancelText="取消"
        confirmText={`清理选中（${cloudSelected().size}）`}
        destructive
        onOpenChange={(e) => {
          if (!e.open) {
            cloudCleanupOpen.set(false);
            cloudSelected.set(new Set());
          }
        }}
        onConfirm={() => {
          const scan = cloudUnused();
          const hashes = Array.from(cloudSelected());
          if (scan == null || hashes.length === 0) return;
          cloudCleanupOpen.set(false);
          cloudSelected.set(new Set());
          void cleanupCloudUnused(hashes, scan.epoch);
        }}
      >
        <View class="flex-row items-center justify-between gap-[8px]">
          <Text class="text-[12px] text-muted-foreground">
            已选 {cloudSelected().size} / {cloudItems().length} 项 ·{" "}
            {formatBytes(selectedCloudBytes())}
          </Text>
          <Button size="xs" accessibilityLabel="全选云端孤儿" onPress={toggleAllCloud}>
            {allCloudSelected() ? "取消全选" : "全选"}
          </Button>
        </View>
        <ScrollArea class="max-h-[300px] w-full">
          <View class="flex-col gap-[4px]">
            <Each of={cloudItems()} key={(item) => item.hash}>
              {(item) => (
                <View class="min-h-[44px] flex-row items-center gap-[8px] px-[8px] rounded-[10px] hover:bg-muted">
                  <Checkbox
                    checked={cloudSelected().has(item().hash)}
                    accessibilityLabel={`选择云端孤儿 ${item().original_name || item().hash.slice(0, 8)}`}
                    onChange={() => toggleCloudItem(item().hash)}
                  />
                  <View class="flex-1 min-w-0 flex-col">
                    <Text class="text-[13px] text-foreground line-clamp-1">
                      {item().original_name || item().hash.slice(0, 12)}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground">
                      {item().kind} · {formatBytes(Math.max(item().size_bytes, item().cipher_bytes))}{" "}
                      · {formatDateTime(item().last_modified)}
                    </Text>
                  </View>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
      </Dialog>
    </View>
  );
}


// ══════════════ 测试数据（GPUI 14 分区同口径；仅开发构建可用） ══════════════

export function TestDataSection() {
  const info = appInfo();
  // DEV-only 测试数据：规模档 + 生成/清除两步确认（信息来自 appInfo().development）。
  const devSeedTasks = signal(1200);
  const devSeedConfirm = signal<{ action: TestDataAction; step: TestDataConfirmStep } | null>(
    null,
  );
  // 第 2 步冷静期：3 秒倒计时内确认钮禁用（GPUI `DEV_SEED_HOLD_SECONDS` 同口径）。
  const devSeedHold = signal(0);
  let devSeedHoldTimer: ReturnType<typeof setInterval> | null = null;
  const stopDevSeedHold = () => {
    if (devSeedHoldTimer != null) {
      clearInterval(devSeedHoldTimer);
      devSeedHoldTimer = null;
    }
    devSeedHold.set(0);
  };
  const startDevSeedHold = () => {
    if (devSeedHoldTimer != null) clearInterval(devSeedHoldTimer);
    devSeedHold.set(3);
    devSeedHoldTimer = setInterval(() => {
      const next = devSeedHold() - 1;
      if (next <= 0) {
        stopDevSeedHold();
      } else {
        devSeedHold.set(next);
      }
    }, 1000);
  };
  effect(() => () => {
    if (devSeedHoldTimer != null) clearInterval(devSeedHoldTimer);
  });
  const devSeedCopy = () => {
    const confirm = devSeedConfirm();
    return confirm ? testDataConfirmCopy(confirm.action, confirm.step, devSeedTasks()) : null;
  };
  const openDevSeedConfirm = (action: TestDataAction) => {
    stopDevSeedHold();
    devSeedConfirm.set({ action, step: 1 });
  };
  return (
    <View class="flex-col gap-[6px]">
      <SettingsTitle text="测试数据" />
      <If when={info.development}>
        <Card>
          <Row
            title="测试数据"
            summary="写入覆盖项目/标签/子任务/提醒/评论/关联的示例任务（dev-seed- 前缀，不碰手工数据）"
          />
          <View class="px-[16px] pb-[12px] flex-row flex-wrap items-center gap-[6px]">
            <Each of={[300, 1200, 5000]} key={(n) => n}>
              {(n) => (
                <Button
                  size="sm"
                  variant={devSeedTasks() === n() ? "primary" : "default"}
                  selected={devSeedTasks() === n()}
                  accessibilityLabel={`测试数据规模 ${n()}`}
                  onPress={() => devSeedTasks.set(n())}
                >
                  {`${n()} 条`}
                </Button>
              )}
            </Each>
            <View class="flex-1" />
            <Button
              size="sm"
              busy={devSeedBusy()}
              accessibilityLabel="生成测试数据"
              onPress={() => openDevSeedConfirm("seed")}
            >
              生成示例数据
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={devSeedBusy()}
              accessibilityLabel="清除测试数据"
              onPress={() => openDevSeedConfirm("clear")}
            >
              清除示例数据
            </Button>
          </View>
          <If when={devSeedResult() != null}>
            <View class="px-[16px] py-[10px] border-t border-border">
              <Text class="text-[12px] text-muted-foreground">
                上次生成 {devSeedResult()!.created.tasks} 条任务 ·{" "}
                {devSeedResult()!.created.projects} 个项目 · {devSeedResult()!.created.labels}{" "}
                个标签 · {devSeedResult()!.created.subtasks} 个子任务 ·{" "}
                {devSeedResult()!.created.reminders} 个提醒 · 耗时{" "}
                {devSeedResult()!.elapsed_ms}ms
              </Text>
            </View>
          </If>
        </Card>
      </If>
      <Dialog
        open={devSeedConfirm() != null}
        title={devSeedCopy()?.title}
        summary={devSeedCopy()?.description}
        cancelText="取消"
        confirmText={
          devSeedConfirm()?.step === 2 && devSeedHold() > 0
            ? `请阅读后果（${devSeedHold()}s）`
            : (devSeedCopy()?.confirmLabel ?? "继续")
        }
        confirmDisabled={devSeedConfirm()?.step === 2 && devSeedHold() > 0}
        destructive={devSeedConfirm()?.action === "clear" && devSeedConfirm()?.step === 2}
        onOpenChange={(e) => {
          if (!e.open) {
            stopDevSeedHold();
            devSeedConfirm.set(null);
          }
        }}
        onConfirm={() => {
          const confirm = devSeedConfirm();
          if (!confirm) return;
          if (confirm.step === 1) {
            devSeedConfirm.set({ action: confirm.action, step: 2 });
            startDevSeedHold();
            return;
          }
          if (devSeedHold() > 0) return;
          stopDevSeedHold();
          devSeedConfirm.set(null);
          if (confirm.action === "seed") void devSeedDemo(devSeedTasks());
          else void devSeedClear();
        }}
      />
      <If when={!info.development}>
        <Card>
          <Row title="测试数据" summary="生产构建不提供测试数据播种入口" />
        </Card>
      </If>
    </View>
  );
}