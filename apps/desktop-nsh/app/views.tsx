// 设置 / 统计 / 回收站 / 解锁 / 错误页。
import { appInfo, signal, Text, View } from "nsh";
import {
  Button,
  Card,
  Dialog,
  Icon,
  IconButton,
  MiuixText,
  ProgressIndicator,
  ScrollArea,
  SmallTitle,
  SwitchPreference,
  TextField,
} from "nsh-miuix";
import {
  boot,
  bootError,
  counts,
  dataDir,
  emptyTrash,
  projects,
  purgeTask,
  restoreTask,
  showDone,
  sidebarCollapsed,
  trash,
  trashRetentionDays,
  unlock,
  unlockError,
  unlockPassword,
} from "./store";
import { formatDateTime, PRIORITY_COLOR } from "./format";

export function UnlockScreen() {
  return (
    <View class="flex-1 items-center justify-center bg-background">
      <Card class="w-[340px]" padded>
        <View class="flex-col gap-[12px] items-stretch">
          <View class="flex-row items-center gap-[8px]">
            <View class="w-[24px] h-[24px] rounded-[8px] bg-primary items-center justify-center">
              <Text class="text-[12px] font-bold text-primary-foreground">O</Text>
            </View>
            <MiuixText textType="title3">Orbit 已加密</MiuixText>
          </View>
          <MiuixText textType="body2" tone="secondary">
            输入主密码解锁本地数据库。
          </MiuixText>
          <TextField
            label="主密码"
            accessibilityLabel="主密码"
            masked
            value={unlockPassword()}
            onChange={(e) => unlockPassword.set(e.value)}
            onSubmit={() => void unlock()}
            error={unlockError() ? unlockError() : undefined}
          />
          <Button variant="primary" onPress={() => void unlock()}>
            解锁
          </Button>
          <If when={unlockError() !== ""}>
            <Text class="text-[11px] text-destructive">{unlockError()}</Text>
          </If>
        </View>
      </Card>
    </View>
  );
}

export function BootErrorScreen() {
  return (
    <View class="flex-1 items-center justify-center bg-background gap-[10px]">
      <Icon name="Info" size="lg" />
      <MiuixText textType="title3">启动失败</MiuixText>
      <Text class="text-[12px] text-muted-foreground max-w-[560px]">{bootError()}</Text>
      <Button variant="primary" onPress={() => void boot()}>
        重试
      </Button>
    </View>
  );
}

export function SettingsView() {
  const info = appInfo();
  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="p-[16px] flex-col gap-[10px] max-w-[720px]">
        <SmallTitle text="外观" />
        <Card>
          <SwitchPreference
            title="折叠侧栏"
            summary="只保留 48 宽的图标栏"
            checked={sidebarCollapsed()}
            onChange={(e) => sidebarCollapsed.set(e.checked)}
          />
          <SwitchPreference
            title="显示已完成任务"
            summary="列表底部显示已完成行"
            checked={showDone()}
            onChange={(e) => showDone.set(e.checked)}
          />
        </Card>

        <SmallTitle text="数据" />
        <Card>
          <View class="p-[12px] flex-col gap-[4px]">
            <MiuixText textType="body2">数据目录</MiuixText>
            <Text class="text-[11px] text-muted-foreground">{dataDir()}</Text>
            <MiuixText textType="footnote2" tone="muted">
              与 Tauri / GPUI / Rune 壳共用同一 SQLCipher 数据库与备份目录。
            </MiuixText>
          </View>
        </Card>

        <SmallTitle text="关于" />
        <Card>
          <View class="p-[12px] flex-col gap-[4px]">
            <MiuixText textType="body2">
              {info.name ?? "Orbit"} · {info.version ?? ""} ({info.build ?? 0})
            </MiuixText>
            <Text class="text-[11px] text-muted-foreground">
              Native Shell 0.9 · nsh-miuix 0.1.5
            </Text>
            <Text class="text-[11px] text-muted-foreground">
              {info.development ? "开发构建" : "发布构建"} · 本地优先 · 无账号 · 无遥测
            </Text>
          </View>
        </Card>
      </View>
    </ScrollArea>
  );
}

function StatCard(props: { label: string; value: number; tint?: string }) {
  return (
    <View class="flex-1 min-w-[110px] flex-col gap-[2px] p-[12px] rounded-[14px] bg-card border border-border">
      <Text class="text-[11px] text-muted-foreground">{props.label}</Text>
      <Text
        class="text-[24px] font-semibold"
        style={{ color: props.tint ?? "inherit" }}
      >
        {props.value}
      </Text>
    </View>
  );
}

export function StatsView() {
  const doneRatio = () => {
    const all = counts().all;
    return all === 0 ? 0 : Math.round((counts().done / all) * 100);
  };
  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="p-[16px] flex-col gap-[12px] max-w-[860px]">
        <SmallTitle text="总览" />
        <View class="flex-row gap-[8px] flex-wrap">
          <StatCard label="全部任务" value={counts().all} />
          <StatCard label="未完成" value={counts().undone} />
          <StatCard label="已完成" value={counts().done} tint="#1f9d55" />
          <StatCard label="今天" value={counts().today} />
          <StatCard label="最近 7 天" value={counts().week} />
          <StatCard label="收藏" value={counts().favorite} />
        </View>

        <SmallTitle text="完成率" />
        <Card>
          <View class="p-[12px] flex-col gap-[8px]">
            <View class="flex-row items-center justify-between">
              <MiuixText textType="body2">全部任务</MiuixText>
              <Text class="text-[12px] text-muted-foreground">{doneRatio()}%</Text>
            </View>
            <ProgressIndicator variant="linear" value={doneRatio()} />
          </View>
        </Card>

        <SmallTitle text="项目分布" />
        <Card>
          <View class="flex-col gap-[8px] p-[12px]">
            <If when={projects().length === 0}>
              <MiuixText textType="body2" tone="muted">
                还没有项目
              </MiuixText>
            </If>
            <Each of={projects()} key={(project) => project.id}>
              {(project) => (
                <View class="flex-row items-center gap-[8px]">
                  <View
                    class="w-[8px] h-[8px] rounded-full"
                    style={{ backgroundColor: project().hex_color }}
                  />
                  <Text class="flex-1 text-[12px] text-foreground">{project().title}</Text>
                </View>
              )}
            </Each>
          </View>
        </Card>
        <Text class="text-[10px] text-muted-foreground">
          统计口径与 Tauri 统计页同源（orbit-core 聚合为后续批次接入）。
        </Text>
      </View>
    </ScrollArea>
  );
}

export function TrashView() {
  const confirmEmpty = signal(false);
  return (
    <View class="flex-1 min-h-0 flex-col">
      <ScrollArea class="flex-1 min-h-0">
        <View class="p-[16px] flex-col gap-[6px] max-w-[860px]">
          <View class="flex-row items-center justify-between">
            <MiuixText textType="body2" tone="secondary">
              保留 {trashRetentionDays()} 天 · {trash().length} 项
            </MiuixText>
            <Button
              variant="destructive"
              size="sm"
              disabled={trash().length === 0}
              onPress={() => confirmEmpty.set(true)}
            >
              清空回收站
            </Button>
          </View>

          <If when={trash().length === 0}>
            <View class="items-center justify-center gap-[6px] py-[72px]">
              <Icon name="Delete" size="lg" />
              <MiuixText textType="title4">回收站是空的</MiuixText>
              <MiuixText textType="body2" tone="muted">
                删除的任务会先到这里
              </MiuixText>
            </View>
          </If>

          <Each of={trash()} key={(task) => task.id}>
            {(task) => (
              <View class="flex-row items-center gap-[8px] h-[40px] px-[10px] rounded-[10px] bg-card border border-border">
                <View
                  class="w-[3px] h-[16px] rounded-full"
                  style={{ backgroundColor: PRIORITY_COLOR[task().priority] }}
                />
                <View class="flex-1 min-w-0 flex-col">
                  <Text class="text-[12px] text-foreground">{task().title}</Text>
                  <Text class="text-[10px] text-muted-foreground">
                    删除于 {task().deleted_at ? formatDateTime(task().deleted_at!) : "未知"}
                  </Text>
                </View>
                <IconButton
                  icon="Undo"
                  size="sm"
                  accessibilityLabel="恢复"
                  onPress={() => void restoreTask(task())}
                />
                <IconButton
                  icon="Delete"
                  size="sm"
                  accessibilityLabel="彻底删除"
                  onPress={() => void purgeTask(task())}
                />
              </View>
            )}
          </Each>
        </View>
      </ScrollArea>

      <Dialog
        open={confirmEmpty()}
        title="清空回收站"
        summary="彻底删除全部任务，无法恢复。"
        cancelText="取消"
        confirmText="清空"
        destructive
        onOpenChange={(e) => confirmEmpty.set(e.open)}
        onConfirm={() => {
          confirmEmpty.set(false);
          void emptyTrash();
        }}
      />
    </View>
  );
}
