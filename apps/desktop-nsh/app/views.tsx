// 回收站 / 解锁 / 错误页（设置与统计分别在 settings.tsx / stats.tsx）。
import { List, signal, Text, View } from "nsh";
import {
  Button,
  Card,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  Icon,
  UiText,
  TextField,
} from "./kit";
import {
  boot,
  bootError,
  emptyTrash,
  purgeExpiredTrash,
  purgeTask,
  restoreTask,
  setTrashRetention,
  trash,
  trashRetentionDays,
  unlock,
  unlockBusy,
  unlockError,
  unlockPassword,
} from "./store";
import type { Task } from "./types";
import { DAY, formatDateTime, priorityColor } from "./format";

export function UnlockScreen() {
  return (
    <View class="flex-1 items-center justify-center bg-background">
      <Card class="w-[340px]" padded>
        <View class="flex-col gap-[12px] items-stretch">
          <View class="flex-row items-center gap-[8px]">
            <View class="w-[24px] h-[24px] rounded-[10px] bg-primary items-center justify-center">
              <Text class="text-[12px] font-bold text-primary-foreground">O</Text>
            </View>
            <UiText textType="title3">Orbit 已加密</UiText>
          </View>
          <UiText textType="body2" tone="secondary">
            输入主密码解锁本地数据库。
          </UiText>
          <TextField
            label="主密码"
            accessibilityLabel="主密码"
            masked
            autoFocus
            value={unlockPassword()}
            onChange={(e) => unlockPassword.set(e.value)}
            onSubmit={() => void unlock()}
            error={unlockError() ? unlockError() : undefined}
          />
          <Button
            variant="primary"
            disabled={unlockBusy()}
            busy={unlockBusy()}
            onPress={() => void unlock()}
          >
            {unlockBusy() ? "解锁中…" : "解锁"}
          </Button>
        </View>
      </Card>
    </View>
  );
}

export function BootErrorScreen() {
  return (
    <View class="flex-1 items-center justify-center bg-background gap-[10px]">
      <Icon name="Info" size="lg" />
      <UiText textType="title3">启动失败</UiText>
      <Text class="text-[12px] text-muted-foreground max-w-[560px]">{bootError()}</Text>
      <Button variant="primary" onPress={() => void boot()}>
        重试
      </Button>
    </View>
  );
}

/** 删除到此刻的剩余保留文案。 */
function remainingLabel(task: Task): string {
  if (trashRetentionDays() === 0) return "永久保留";
  if (task.deleted_at == null) return "到期时间未知";
  const expireAt = task.deleted_at + trashRetentionDays() * DAY;
  const remain = Math.ceil((expireAt - Date.now()) / DAY);
  if (remain <= 0) return "已到期";
  if (remain === 1) return "今天到期";
  return `剩余 ${remain} 天`;
}

function TrashRow(props: { task: Task; onPurge: (task: Task) => void }) {
  return (
    <View class="flex-row items-center gap-[8px] h-[40px] px-[12px] rounded-[18px] bg-card border border-border hover:bg-muted/60">
      <View
        class="w-[3px] h-[16px] rounded-full"
        style={{ backgroundColor: priorityColor(props.task.priority) }}
      />
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[12px] text-foreground line-clamp-1">{props.task.title}</Text>
        <Text class="text-[12px] text-muted-foreground">
          删除于 {props.task.deleted_at ? formatDateTime(props.task.deleted_at) : "未知"} ·{" "}
          {remainingLabel(props.task)}
        </Text>
      </View>
      <Button
        size="xs"
        onPress={() => {
          void restoreTask(props.task);
        }}
      >
        恢复
      </Button>
      <Button
        size="xs"
        variant="destructive"
        accessibilityLabel={`彻底删除 ${props.task.title}`}
        onPress={() => props.onPurge(props.task)}
      >
        彻底删除
      </Button>
    </View>
  );
}

export function TrashView() {
  const confirmEmpty = signal(false);
  const pendingPurge = signal<Task | null>(null);
  return (
    <View class="flex-1 min-h-0 flex-col px-[16px] py-[12px]">
      <View class="w-full flex-row items-center justify-between pb-[8px]">
        <DropdownMenu
          trigger={
            <View class="h-[28px] flex-row items-center gap-[4px] px-[10px] rounded-full border border-border active:bg-muted">
              <Text class="text-[12px] text-muted-foreground">
                保留 {trashRetentionDays() === 0 ? "永久" : `${trashRetentionDays()} 天`} ·{" "}
                {trash().length} 项
              </Text>
              <Icon name="ChevronRight" size="xs" />
            </View>
          }
        >
          <Each of={[0, 7, 30, 90]} key={(days) => days}>
            {(days) => (
              <DropdownMenuItem
                checked={trashRetentionDays() === days()}
                onSelect={() => void setTrashRetention(days())}
              >
                {days() === 0 ? "永久保留" : `${days()} 天`}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <View class="flex-row items-center gap-[8px]">
          <Button
            size="sm"
            disabled={trash().length === 0}
            onPress={async () => {
              await purgeExpiredTrash();
            }}
          >
            清理过期
          </Button>
          <Button
            variant="destructive"
            size="sm"
            disabled={trash().length === 0}
            onPress={() => confirmEmpty.set(true)}
          >
            清空回收站
          </Button>
        </View>
      </View>

      <If when={trash().length === 0}>
        <View class="flex-1 items-center justify-center gap-[6px]">
          <Icon name="Delete" size="lg" />
          <UiText textType="title4">回收站是空的</UiText>
          <UiText textType="body2" tone="muted">
            删除的任务会先到这里
          </UiText>
        </View>
      </If>

      <If when={trash().length > 0}>
        <List
          testID="trash-list"
          class="flex-1 min-h-0"
          each={trash()}
          keyExtractor={(task) => String(task.id)}
          estimatedItemSize={44}
          contentClass="gap-[6px]"
        >
          {(task) => (
            <TrashRow task={task()} onPurge={(target) => pendingPurge.set(target)} />
          )}
        </List>
      </If>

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
      <Dialog
        open={pendingPurge() != null}
        title="彻底删除任务"
        summary={pendingPurge() != null ? `「${pendingPurge()!.title}」将被永久删除，无法恢复。` : ""}
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) pendingPurge.set(null);
        }}
        onConfirm={() => {
          const target = pendingPurge();
          pendingPurge.set(null);
          if (target) void purgeTask(target);
        }}
      />
    </View>
  );
}
