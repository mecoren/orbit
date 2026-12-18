// 设置页高级分区：主密码、同步密钥恢复、冲突留档、云端备份、日历、摘要、回顾、诊断维护。
// 业务全部经 store 的 JSON 路由；本文件只做表单与列表呈现。
import { appInfo, effect, linkedSignal, signal, Text, View } from "nsh";
import {
  Button,
  Card,
  Dialog,
  UiText,
  SmallTitle,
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
  clearMasterPassword,
  cloudBackups,
  cloudUnused,
  conflicts,
  dataDir,
  diagnostics,
  digestPrefs,
  digestPreview,
  dismissConflict,
  exportSyncBundle,
  fetchHolidayRange,
  fetchHolidayYear,
  formatBytes,
  gcCloudOrphanChunks,
  holidayMeta,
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
  saveDigestPrefs,
  scanCloudUnused,
  setHolidayAuto,
  showToast,
  snoozeReview,
  syncBusy,
  syncCrypto,
  updateHolidays,
  unusedAttachments,
} from "./store";
import { formatDateTime } from "./format";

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
      <SmallTitle text="安全" />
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
                    await initMasterPassword(password());
                    password.set("");
                    passwordConfirm.set("");
                    await refreshStatus();
                  } catch {
                    // store 已弹 toast；这里只解除忙碌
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
                      await changeMasterPassword(oldPassword(), newPassword());
                      oldPassword.set("");
                      newPassword.set("");
                      newPasswordConfirm.set("");
                    } catch {
                      // toast 已在 store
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
            clearPassword.set("");
            confirmClear.set(false);
            await clearMasterPassword();
            await refreshStatus();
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

  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="同步密钥" />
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
              onPress={() => void rekeyCloud()}
            >
              重加密云端（KeyMismatch 恢复）
            </Button>
          </View>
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
            onPress={async () => {
              try {
                await importSyncBundle(JSON.parse(bundleText()), bundlePassword(), bundleForce());
              } catch {
                showToast("密钥包 JSON 非法");
              }
            }}
          >
            导入密钥包
          </Button>
        </View>
      </Card>
    </View>
  );
}

// ══════════════ 冲突留档 ══════════════

export function ConflictSection() {
  effect(() => {
    void loadConflicts();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="同步冲突" />
      <Card>
        <Row
          title="未处理冲突"
          summary="败方副本留档；可覆盖恢复或忽略"
        >
          <View class="flex-row items-center gap-[6px]">
            <Button size="sm" onPress={() => void loadConflicts()}>
              刷新
            </Button>
            <Button
              size="sm"
              variant="destructive"
              disabled={conflicts().length === 0}
              onPress={() => void clearConflicts()}
            >
              清空
            </Button>
          </View>
        </Row>
        <If when={conflicts().length === 0}>
          <View class="px-[16px] pb-[12px]">
            <UiText textType="body2" tone="muted">
              没有未处理的冲突
            </UiText>
          </View>
        </If>
        <Each of={conflicts()} key={(row) => row.id}>
          {(row) => (
            <View class="px-[16px] py-[8px] flex-col gap-[4px] border-t border-border">
              <View class="flex-row items-center gap-[6px]">
                <Text class="flex-1 text-[12px] text-foreground">
                  {row().record_title || row().record_uuid}
                </Text>
                <Text class="text-[12px] text-muted-foreground">{row().table_name}</Text>
              </View>
              <Text class="text-[12px] text-muted-foreground">
                保留 {row().winner_side} · 败方 {row().loser_side} · {row().decision}
              </Text>
              <View class="flex-row items-center gap-[6px]">
                <Button size="sm" onPress={() => void restoreConflict(row().id)}>
                  恢复败方
                </Button>
                <Button size="sm" onPress={() => void dismissConflict(row().id)}>
                  忽略
                </Button>
              </View>
            </View>
          )}
        </Each>
      </Card>
    </View>
  );
}

// ══════════════ 云端备份 ══════════════

export function CloudBackupSection() {
  const confirmCloudRestore = signal<string | null>(null);
  effect(() => {
    void loadCloudBackups();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="云端备份" />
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
                onPress={async () => {
                  const preview = await previewCloudBackup(entry());
                  if (preview) {
                    showToast(
                      `${entry().name}：${preview.task_stats.total} 个任务（存活 ${preview.task_stats.alive}）`,
                    );
                  }
                }}
              >
                预览
              </Button>
              <Button
                size="sm"
                variant="destructive"
                onPress={() => confirmCloudRestore.set(entry().cloud_path)}
              >
                恢复
              </Button>
            </View>
          )}
        </Each>
      </Card>
      <Dialog
        open={confirmCloudRestore() != null}
        title="从云端备份恢复"
        summary="当前数据库内容将被云端备份替换，建议先导出本地备份。"
        cancelText="取消"
        confirmText="恢复"
        destructive
        onOpenChange={(e) => {
          if (!e.open) confirmCloudRestore.set(null);
        }}
        onConfirm={() => {
          const target = cloudBackups().find((entry) => entry.cloud_path === confirmCloudRestore());
          confirmCloudRestore.set(null);
          if (target) void restoreCloudBackup(target, false);
        }}
      />
    </View>
  );
}

// ══════════════ 日历 / 摘要 / 回顾 ══════════════

export function CalendarSection() {
  const startYear = linkedSignal(() => String(new Date().getFullYear()));
  const endYear = linkedSignal(() => String(new Date().getFullYear() + 1));
  effect(() => {
    void loadHolidays();
  });
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="日历" />
      <Card>
        <Row
          title="节假日数据"
          summary={
            holidayUpdating()
              ? "正在更新节假日数据…"
              : holidayMeta()?.last_update_ms
                ? `${holidays().length} 天 · 上次 ${formatDateTime(holidayMeta()!.last_update_ms)}`
                : "尚未拉取，日历不显示休/班标记"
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
        <Row title="按年份拉取" summary="指定年份区间缓存（可取消）">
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
              const start = Number(startYear());
              const end = Number(endYear());
              if (!Number.isFinite(start) || !Number.isFinite(end)) {
                showToast("请输入有效年份");
                return;
              }
              if (start === end) void fetchHolidayYear(start);
              else void fetchHolidayRange(Math.min(start, end), Math.max(start, end));
            }}
          >
            拉取区间
          </Button>
        </Row>
        <PreferenceSwitch
          title="自动更新节假日"
          summary="启动后按需从数据源刷新"
          checked={holidayMeta()?.auto_enabled ?? true}
          onChange={(e) => void setHolidayAuto(e.checked)}
        />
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
      <SmallTitle text="每日摘要" />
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
      <SmallTitle text="项目回顾" />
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
  });
  const info = appInfo();
  return (
    <View class="flex-col gap-[6px]">
      <SmallTitle text="诊断与维护" />
      <Card>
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
          <Button size="sm" onPress={() => void loadUnusedAttachments()}>
            扫描
          </Button>
          <Button
            size="sm"
            variant="destructive"
            disabled={unusedAttachments().length === 0}
            onPress={() =>
              void cleanupUnusedAttachments(unusedAttachments().map((row) => row.hash))
            }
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
              const scan = cloudUnused();
              if (scan != null) {
                void cleanupCloudUnused(
                  scan.items.map((item) => item.hash),
                  scan.epoch,
                );
              }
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
    </View>
  );
}
