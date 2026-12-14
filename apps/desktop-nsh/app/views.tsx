// 回收站 / 解锁 / 错误页（设置与统计分别在 settings.tsx / stats.tsx）。
import { signal, Text, View } from "nsh";
import {
  Button,
  Card,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  Icon,
  IconButton,
  MiuixText,
  ScrollArea,
  TextField,
} from "nsh-miuix";
import {
  boot,
  bootError,
  emptyTrash,
  purgeTask,
  restoreTask,
  setTrashRetention,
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

export function TrashView() {
  const confirmEmpty = signal(false);
  return (
    <View class="flex-1 min-h-0 flex-col">
      <ScrollArea class="flex-1 min-h-0">
        <View class="p-[16px] flex-col gap-[6px] max-w-[860px]">
          <View class="flex-row items-center justify-between">
            <DropdownMenu
              trigger={
                <View class="h-[28px] flex-row items-center gap-[4px] px-[6px] rounded-[4px] active:bg-muted">
                  <Text class="text-[11px] text-muted-foreground">
                    保留 {trashRetentionDays()} 天 · {trash().length} 项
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
