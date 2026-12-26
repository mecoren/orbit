// 批量操作条（列表/表格/看板/矩阵共用的选择态动作栏）：完成/状态/改期/优先级/移动/收藏/我的一天/删除。
import { signal, Text, View } from "nsh";
import { Button, Dialog, DropdownMenu, DropdownMenuItem, DropdownMenuSeparator } from "./kit";
import {
  batchComplete,
  batchDelete,
  batchMode,
  batchMoveToProject,
  batchSetDue,
  batchSetFavorite,
  batchSetMyDay,
  batchSetPriority,
  batchSetStatus,
  clearSelection,
  projectTree,
  selectAllVisible,
  selectedIds,
  selectedTasks,
  todayZero,
  visibleTaskIdSet,
  visibleTasks,
} from "./store";
import { hiddenSelectionCount } from "./batch_selection";
import { DAY, PRIORITY_LABEL } from "./format";

export function BatchActionBar() {
  const confirmDelete = signal(false);
  const visibleHint = () => {
    if (selectedIds().size === 0) return "";
    const visibleCount = visibleTasks().length;
    const hidden = hiddenSelectionCount(selectedIds(), visibleTaskIdSet());
    return hidden > 0
      ? `当前可见 ${visibleCount} 项 · 另有 ${hidden} 项不在可见集`
      : `当前可见 ${visibleCount} 项`;
  };
  const allFavorite = () => {
    const rows = selectedTasks();
    return rows.length > 0 && rows.every((task) => task.is_favorite !== 0);
  };
  const allMyDay = () => {
    const rows = selectedTasks();
    return rows.length > 0 && rows.every((task) => task.my_day_date != null);
  };
  return (
    <>
    <If when={batchMode()}>
    <View class="min-h-[40px] w-full shrink-0 flex-row items-center flex-wrap gap-[6px] px-[12px] py-[4px] bg-accent border-b border-border">
      <Text class="text-[13px] font-medium text-primary">已选 {selectedIds().size} 项</Text>
      <Text class="text-[12px] text-muted-foreground">{visibleHint()}</Text>
      <Button
        size="xs"
        accessibilityLabel="批量完成"
        disabled={selectedIds().size === 0}
        onPress={() => void batchComplete(true)}
      >
        完成
      </Button>
      <Button
        size="xs"
        accessibilityLabel="批量取消完成"
        disabled={selectedIds().size === 0}
        onPress={() => void batchComplete(false)}
      >
        取消完成
      </Button>
      <Button
        size="xs"
        accessibilityLabel="批量设为进行中"
        disabled={selectedIds().size === 0}
        onPress={() => void batchSetStatus("doing")}
      >
        进行中
      </Button>
      <Button
        size="xs"
        accessibilityLabel="批量移回待办"
        disabled={selectedIds().size === 0}
        onPress={() => void batchSetStatus("pending")}
      >
        待办
      </Button>
      <DropdownMenu trigger={<Button size="xs" disabled={selectedIds().size === 0}>改期</Button>}>
        <DropdownMenuItem
          onSelect={() => void batchSetDue(new Date(todayZero()).setHours(18, 0, 0, 0))}
        >
          今天 18:00
        </DropdownMenuItem>
        <DropdownMenuItem
          onSelect={() => void batchSetDue(new Date(todayZero() + DAY).setHours(18, 0, 0, 0))}
        >
          明天 18:00
        </DropdownMenuItem>
        <DropdownMenuItem
          onSelect={() => void batchSetDue(new Date(todayZero() + 7 * DAY).setHours(18, 0, 0, 0))}
        >
          下周 18:00
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => void batchSetDue(null)}>清除截止</DropdownMenuItem>
      </DropdownMenu>
      <DropdownMenu trigger={<Button size="xs" disabled={selectedIds().size === 0}>优先级</Button>}>
        <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
          {(level) => (
            <DropdownMenuItem onSelect={() => void batchSetPriority(level())}>
              {PRIORITY_LABEL[level()]}
            </DropdownMenuItem>
          )}
        </Each>
      </DropdownMenu>
      <DropdownMenu trigger={<Button size="xs" disabled={selectedIds().size === 0}>移动</Button>}>
        <DropdownMenuItem onSelect={() => void batchMoveToProject(null)}>收件箱</DropdownMenuItem>
        <DropdownMenuSeparator />
        <Each of={projectTree()} key={(node) => node.project.id}>
          {(node) => (
            <DropdownMenuItem onSelect={() => void batchMoveToProject(node().project.id)}>
              {node().project.title}
            </DropdownMenuItem>
          )}
        </Each>
      </DropdownMenu>
      <Button
        size="xs"
        disabled={selectedIds().size === 0}
        onPress={() => void batchSetFavorite(!allFavorite())}
      >
        {allFavorite() ? "取消收藏" : "收藏"}
      </Button>
      <Button
        size="xs"
        disabled={selectedIds().size === 0}
        onPress={() => void batchSetMyDay(!allMyDay())}
      >
        {allMyDay() ? "移出我的一天" : "我的一天"}
      </Button>
      <View class="flex-1" />
      <Button size="xs" accessibilityLabel="批量全选" onPress={selectAllVisible}>
        全选
      </Button>
      <Button
        size="xs"
        variant="destructive"
        disabled={selectedIds().size === 0}
        onPress={() => confirmDelete.set(true)}
      >
        删除
      </Button>
      <Button size="xs" accessibilityLabel="退出批量选择" onPress={clearSelection}>
        完成选择
      </Button>
    </View>
    </If>
    <Dialog
      open={confirmDelete()}
      title="批量删除任务"
      testID="batch-delete-dialog"
      summary={`确定要删除选中的 ${selectedIds().size} 条任务吗？删除后可在提示条点「撤销」恢复。`}
      cancelText="取消"
      confirmText="删除"
      destructive
      onOpenChange={(e) => confirmDelete.set(e.open)}
      onConfirm={() => {
        confirmDelete.set(false);
        void batchDelete();
      }}
    />
    </>
  );
}
