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
import { priorityColor } from "./format";
import { trashExpiresLabel, trashRetentionLabel } from "./trash";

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

/** 任务行：标题 + 保留期文案（永久档显示删除日期；有档位显示 N 天后自动清除）。 */
function TrashRow(props: {
  task: Task;
  onRestore: (task: Task) => void;
  onPurge: (task: Task) => void;
}) {
  return (
    <View class="flex-row items-center gap-[8px] h-[40px] px-[12px] rounded-[18px] bg-card border border-border hover:bg-muted/60">
      <View
        class="w-[3px] h-[16px] rounded-full"
        style={{ backgroundColor: priorityColor(props.task.priority) }}
      />
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[12px] text-foreground line-clamp-1">{props.task.title}</Text>
        <Text class="text-[12px] text-muted-foreground">
          {trashExpiresLabel(props.task, trashRetentionDays())}
        </Text>
      </View>
      <Button
        size="xs"
        accessibilityLabel={`恢复到任务列表 ${props.task.title}`}
        onPress={() => props.onRestore(props.task)}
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
  const pendingAction = signal<{ task: Task; kind: "restore" | "purge" } | null>(null);
  const emptyStage = signal<"read" | "final" | null>(null);
  const expiredStage = signal<"read" | "final" | null>(null);
  return (
    <View class="flex-1 min-h-0 flex-col px-[16px] py-[12px]">
      <View class="w-full flex-row items-center justify-between pb-[8px]">
        <DropdownMenu
          trigger={
            <View class="h-[28px] flex-row items-center gap-[4px] px-[10px] rounded-full border border-border active:bg-muted">
              <Text class="text-[12px] text-muted-foreground">
                保留 {trashRetentionLabel(trashRetentionDays())} · {trash().length} 项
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
                {trashRetentionLabel(days())}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <View class="flex-row items-center gap-[8px]">
          <Button
            size="sm"
            disabled={trash().length === 0 || trashRetentionDays() === 0}
            onPress={() => expiredStage.set("read")}
          >
            清理过期
          </Button>
          <Button
            variant="destructive"
            size="sm"
            disabled={trash().length === 0}
            onPress={() => emptyStage.set("read")}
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
            删除的任务会先进入这里，过期后自动清除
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
            <TrashRow
              task={task()}
              onRestore={(target) => pendingAction.set({ task: target, kind: "restore" })}
              onPurge={(target) => pendingAction.set({ task: target, kind: "purge" })}
            />
          )}
        </List>
      </If>

      <Dialog
        open={pendingAction()?.kind === "restore"}
        testID="trash-restore-dialog"
        title="恢复任务"
        summary={
          pendingAction() != null
            ? `确定要把「${pendingAction()!.task.title}」恢复到任务列表吗？`
            : ""
        }
        cancelText="取消"
        confirmText="恢复"
        onOpenChange={(e) => {
          if (!e.open) pendingAction.set(null);
        }}
        onConfirm={() => {
          const action = pendingAction();
          pendingAction.set(null);
          if (action) void restoreTask(action.task);
        }}
      />
      <Dialog
        open={pendingAction()?.kind === "purge"}
        testID="trash-purge-dialog"
        title="彻底删除任务"
        summary={
          pendingAction() != null
            ? `确定要彻底删除「${pendingAction()!.task.title}」吗？任务及其子任务、评论、提醒将一并被清除，删除后 5 秒内可撤销。`
            : ""
        }
        cancelText="取消"
        confirmText="彻底删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) pendingAction.set(null);
        }}
        onConfirm={() => {
          const action = pendingAction();
          pendingAction.set(null);
          if (action) void purgeTask(action.task);
        }}
      />
      <Dialog
        open={expiredStage() === "read"}
        testID="trash-expired-read-dialog"
        title="清理过期任务"
        summary={`立即执行一次保留期清理（等价于后台守护每 60 秒的一轮）。只物理删除已超过 ${trashRetentionDays()} 天保留期的任务，删除尚未同步到云端的会跳过。确认后还需再确认一次才会真正执行。`}
        cancelText="取消"
        confirmText="继续"
        destructive
        onOpenChange={(e) => {
          if (!e.open) expiredStage.set(null);
        }}
        onConfirm={() => expiredStage.set("final")}
      />
      <Dialog
        open={expiredStage() === "final"}
        testID="trash-expired-final-dialog"
        title="再次确认：清理过期任务"
        summary={`确认后将物理删除已超过 ${trashRetentionDays()} 天保留期的任务（删除尚未同步到云端的会跳过），该操作不可撤销。`}
        cancelText="取消"
        confirmText="立即清理"
        destructive
        onOpenChange={(e) => {
          if (!e.open) expiredStage.set(null);
        }}
        onConfirm={() => {
          expiredStage.set(null);
          void purgeExpiredTrash();
        }}
      />
      <Dialog
        open={emptyStage() === "read"}
        testID="trash-empty-read-dialog"
        title="清空回收站"
        summary={`确定要清空回收站中的 ${trash().length} 个任务吗？任务及其子任务、评论、提醒将一并被清除。确认后还需再确认一次才会真正执行。`}
        cancelText="取消"
        confirmText="继续"
        destructive
        onOpenChange={(e) => {
          if (!e.open) emptyStage.set(null);
        }}
        onConfirm={() => emptyStage.set("final")}
      />
      <Dialog
        open={emptyStage() === "final"}
        testID="trash-empty-final-dialog"
        title="再次确认：清空回收站"
        summary={`即将永久删除 ${trash().length} 个任务及其子任务、评论、提醒。执行后仅剩 5 秒撤销窗口（提示条上点撤销可整批恢复）。`}
        cancelText="取消"
        confirmText="清空回收站"
        destructive
        onOpenChange={(e) => {
          if (!e.open) emptyStage.set(null);
        }}
        onConfirm={() => {
          emptyStage.set(null);
          void emptyTrash();
        }}
      />
    </View>
  );
}
