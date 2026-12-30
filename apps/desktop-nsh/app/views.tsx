// 回收站 / 解锁 / 错误页（设置与统计分别在 settings.tsx / stats.tsx）。
import { List, signal, Text, token, View } from "nsh";
import {
  Button,
  Card,
  Checkbox,
  Dialog,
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
  purgeTasks,
  refreshTrash,
  restoreTask,
  restoreTasks,
  trash,
  trashRetentionDays,
  unlock,
  unlockBusy,
  unlockError,
  unlockPassword,
} from "./store";
import type { Task } from "./types";
import { trashExpiresLabel, trashRetentionSummary } from "./trash";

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

/** 任务行：对齐 GPUI 回收站行（44 高、勾选 24 槽、标题 14 muted、保留期 150 宽 11px）。 */
function TrashRow(props: {
  task: Task;
  selected: boolean;
  onToggle: (task: Task) => void;
  onRestore: (task: Task) => void;
  onPurge: (task: Task) => void;
}) {
  const retention = trashRetentionDays();
  const now = Date.now();
  const expired =
    retention > 0 &&
    props.task.deleted_at != null &&
    props.task.deleted_at < now - retention * 86_400_000;
  return (
    <View
      class={
        props.selected
          ? "w-full flex-row items-center gap-[10px] h-[44px] px-[12px] border-b border-border bg-accent"
          : "w-full flex-row items-center gap-[10px] h-[44px] px-[12px] border-b border-border hover:bg-muted/60"
      }
    >
      <View class="w-[24px] shrink-0 items-center justify-center">
        <Checkbox
          checked={props.selected}
          onChange={() => props.onToggle(props.task)}
          accessibilityLabel={`选择 ${props.task.title}`}
        />
      </View>
      <Text class="flex-1 min-w-0 text-[14px] text-muted-foreground line-clamp-1">
        {props.task.title}
      </Text>
      <Text
        class={
          expired
            ? "w-[150px] shrink-0 text-[11px] text-destructive"
            : "w-[150px] shrink-0 text-[11px] text-[var(--on-surface-variant-actions)]"
        }
      >
        {trashExpiresLabel(props.task, retention)}
      </Text>
      <Button
        variant="ghost"
        size="row"
        accessibilityLabel={`恢复到任务列表 ${props.task.title}`}
        onPress={() => props.onRestore(props.task)}
      >
        恢复
      </Button>
      <Button
        variant="danger-ghost"
        size="row"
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
  const selectedIds = signal<Set<number>>(new Set());
  const anchorId = signal<number | null>(null);
  const batchAction = signal<"restore" | "purge" | null>(null);
  const selectedNow = () => trash().filter((task) => selectedIds().has(task.id));
  const clearSelection = () => {
    selectedIds.set(new Set());
    anchorId.set(null);
  };
  const toggleSelected = (id: number, shift = false) => {
    const next = new Set(selectedIds());
    const anchor = anchorId();
    if (shift && anchor != null) {
      const rows = trash();
      const from = rows.findIndex((task) => task.id === anchor);
      const to = rows.findIndex((task) => task.id === id);
      if (from >= 0 && to >= 0) {
        const [lo, hi] = from <= to ? [from, to] : [to, from];
        for (let i = lo; i <= hi; i += 1) next.add(rows[i].id);
        selectedIds.set(next);
        return;
      }
    }
    if (next.has(id)) next.delete(id);
    else next.add(id);
    anchorId.set(id);
    selectedIds.set(next);
  };
  return (
    <View class="flex-1 min-h-0 flex-col px-[12px] py-[12px]">
      <View class="flex-1 min-h-0 flex-col rounded-[8px] border border-border bg-card overflow-hidden">
        <View class="w-full h-[40px] shrink-0 flex-row items-center gap-[8px] px-[12px] border-b border-border">
          <Icon name="Trash" size="md" color={token("destructive")} />
          <Text class="text-[14px] font-semibold text-foreground">回收站</Text>
          <View class="h-[20px] px-[6px] rounded-[4px] bg-accent items-center justify-center">
            <Text class="text-[11px] font-medium text-primary">{trash().length}</Text>
          </View>
          <Text class="text-[11px] text-[var(--on-surface-variant-actions)]">
            {trashRetentionSummary(trashRetentionDays())}
          </Text>
          <View class="flex-1" />
          <Button variant="ghost" onPress={() => void refreshTrash()}>
            刷新
          </Button>
          <If when={trashRetentionDays() > 0}>
            <Button variant="ghost" onPress={() => expiredStage.set("read")}>
              清理已过期
            </Button>
          </If>
          <If when={trash().length > 0}>
            <Button variant="danger-ghost" onPress={() => emptyStage.set("read")}>
              清空回收站
            </Button>
          </If>
        </View>

        <If when={selectedNow().length > 0}>
          <View class="w-full shrink-0 flex-row items-center gap-[8px] px-[12px] py-[6px] border-b border-border bg-accent">
            <Text class="text-[12px] text-foreground">已选 {selectedNow().length} 项</Text>
            <View class="flex-1" />
            <Button variant="ghost" size="sm" onPress={() => batchAction.set("restore")}>
              恢复选中
            </Button>
            <Button variant="danger-ghost" size="sm" onPress={() => batchAction.set("purge")}>
              彻底删除
            </Button>
            <Button variant="ghost" size="sm" onPress={clearSelection}>
              取消
            </Button>
          </View>
        </If>

        <If when={trash().length === 0}>
          <View class="flex-1 items-center justify-center gap-[8px] py-[48px]">
            <Icon name="Trash" size="xl" color={token("on-surface-variant-actions")} />
            <Text class="text-[15px] font-medium text-muted-foreground">回收站是空的</Text>
            <Text class="max-w-[320px] text-center text-[12px] text-[var(--on-surface-variant-actions)]">
              删除的任务会先来到这里，保留期内可以随时恢复。
            </Text>
          </View>
        </If>

        <If when={trash().length > 0}>
          <List
            testID="trash-list"
            class="flex-1 min-h-0"
            each={trash()}
            keyExtractor={(task) => String(task.id)}
            estimatedItemSize={44}
          >
            {(task) => (
              <TrashRow
                task={task()}
                selected={selectedIds().has(task().id)}
                onToggle={(target) => toggleSelected(target.id)}
                onRestore={(target) => pendingAction.set({ task: target, kind: "restore" })}
                onPurge={(target) => pendingAction.set({ task: target, kind: "purge" })}
              />
            )}
          </List>
        </If>
      </View>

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
        open={batchAction() === "restore"}
        testID="trash-restore-selected-dialog"
        title="恢复所选任务"
        summary={`${selectedNow().length} 个任务会回到列表。确定恢复？`}
        cancelText="取消"
        confirmText="恢复"
        onOpenChange={(e) => {
          if (!e.open) batchAction.set(null);
        }}
        onConfirm={() => {
          const targets = selectedNow();
          batchAction.set(null);
          clearSelection();
          void restoreTasks(targets);
        }}
      />
      <Dialog
        open={batchAction() === "purge"}
        testID="trash-purge-selected-dialog"
        title="彻底删除任务"
        summary="选中条目将被彻底删除，5 秒内可撤销。确定继续？"
        cancelText="取消"
        confirmText="彻底删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) batchAction.set(null);
        }}
        onConfirm={() => {
          const targets = selectedNow();
          batchAction.set(null);
          clearSelection();
          void purgeTasks(targets);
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
