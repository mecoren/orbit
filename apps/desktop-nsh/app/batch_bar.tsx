// 批量操作条（列表/表格/看板共用的选择态动作栏）：完成/改期/优先级/移动/收藏/我的一天/删除。
import { Text, View } from "nsh";
import { Button, DropdownMenu, DropdownMenuItem, DropdownMenuSeparator } from "./kit";
import {
  batchComplete,
  batchDelete,
  batchMode,
  batchMoveToProject,
  batchSetDue,
  batchSetFavorite,
  batchSetMyDay,
  batchSetPriority,
  clearSelection,
  projectTree,
  selectAllVisible,
  selectedIds,
  todayZero,
} from "./store";
import { DAY, PRIORITY_LABEL } from "./format";

export function BatchActionBar() {
  return (
    <If when={batchMode()}>
    <View class="min-h-[40px] w-full shrink-0 flex-row items-center flex-wrap gap-[6px] px-[12px] py-[4px] bg-accent border-b border-border">
      <Text class="text-[13px] font-medium text-primary">已选 {selectedIds().size} 项</Text>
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
      <Button size="xs" disabled={selectedIds().size === 0} onPress={() => void batchSetFavorite(true)}>
        收藏
      </Button>
      <Button size="xs" disabled={selectedIds().size === 0} onPress={() => void batchSetMyDay(true)}>
        我的一天
      </Button>
      <View class="flex-1" />
      <Button size="xs" accessibilityLabel="批量全选" onPress={selectAllVisible}>
        全选
      </Button>
      <Button
        size="xs"
        variant="destructive"
        disabled={selectedIds().size === 0}
        onPress={() => void batchDelete()}
      >
        删除
      </Button>
      <Button size="xs" accessibilityLabel="退出批量选择" onPress={clearSelection}>
        完成选择
      </Button>
    </View>
    </If>
  );
}
