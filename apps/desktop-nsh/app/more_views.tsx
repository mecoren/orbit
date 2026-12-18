// 表格 / 看板 / 四象限三个替代视图（数据同源，只换呈现；日历已拆至 app/calendar.tsx）。
import { computed, List, signal, Text, token, View, windowSize } from "nsh";
import {
  Button,
  Checkbox,
  DropdownMenu,
  DropdownMenuItem,
  Icon,
  ScrollArea,
} from "./kit";
import {
  batchMode,
  labelsByTask,
  projects,
  selectTask,
  selectedIds,
  showDone,
  sortKey,
  taskContextMenu,
  todayZero,
  toggleSelectTask,
  toggleTask,
  visibleTasks,
} from "./store";
import type { Task } from "./types";
import { formatDue, formatDueTime, isOverdue, localDayZero, priorityColor, PRIORITY_LABEL } from "./format";

const projectNameMap = computed(() => {
  const map = new Map<number, string>();
  for (const project of projects()) map.set(project.id, project.title);
  return map;
});

function projectNameFast(task: Task): string {
  if (task.project_id == null) return "收件箱";
  return projectNameMap().get(task.project_id) ?? "收件箱";
}

function statusLabel(task: Task): string {
  if (task.done !== 0) return "已完成";
  return task.status === "doing" ? "进行中" : "待办";
}

function DueText(props: { task: Task }) {
  return (
    <Text
      class={
        isOverdue(props.task.due_date, todayZero())
          ? "text-[12px] text-destructive"
          : "text-[12px] text-muted-foreground"
      }
    >
      {props.task.due_date == null
        ? "—"
        : `${formatDue(props.task.due_date, todayZero())}${
            formatDueTime(props.task.due_date) === "00:00"
              ? ""
              : ` ${formatDueTime(props.task.due_date)}`
          }`}
    </Text>
  );
}

/** 表格：任务 / 项目 / 状态 / 截止 / 标签 / 优先级；表头点击切换排序；虚拟化 List 行高 30。 */
export function TableView() {
  const wide = () => windowSize().width >= 1100;
  return (
    <View class="flex-1 min-h-0 flex-col px-[16px] py-[12px]">
      <View class="flex-1 min-h-0 flex-col rounded-[26px] bg-card border border-border overflow-hidden">
        <View class="h-[34px] shrink-0 flex-row items-center gap-[8px] px-[22px] border-b border-border">
          <View class="w-[18px] shrink-0" />
          <View
            class="flex-1 min-w-0"
            role="button"
            accessibilityLabel="按任务标题排序"
            onPress={() => sortKey.set("title")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              任务{sortKey() === "title" ? " ↕" : ""}
            </Text>
          </View>
          <If when={wide()}>
            <Text class="w-[110px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              项目
            </Text>
            <Text class="w-[64px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              状态
            </Text>
          </If>
          <View
            class="w-[92px] shrink-0"
            role="button"
            accessibilityLabel="按截止日期排序"
            onPress={() => sortKey.set("due")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              截止{sortKey() === "due" ? " ↕" : ""}
            </Text>
          </View>
          <If when={wide()}>
            <Text class="w-[100px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              标签
            </Text>
          </If>
          <View
            class="w-[52px] shrink-0"
            role="button"
            accessibilityLabel="按优先级排序"
            onPress={() => sortKey.set("priority")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              优先级{sortKey() === "priority" ? " ↕" : ""}
            </Text>
          </View>
        </View>
        <List
          testID="table-list"
          class="flex-1 min-h-0"
          contentClass="px-[12px]"
          each={visibleTasks()}
          keyExtractor={(task) => String(task.id)}
          estimatedItemSize={30}
        >
          {(task) => (
            <View
              class={
                selectedIds().has(task().id) && batchMode()
                  ? "h-[30px] flex-row items-center gap-[8px] px-[10px] bg-accent border-b border-border"
                  : "h-[30px] flex-row items-center gap-[8px] px-[10px] border-b border-border hover:bg-muted/60 active:bg-muted"
              }
              onPress={() => {
                if (batchMode()) toggleSelectTask(task().id);
                else void selectTask(task().id);
              }}
              onContextMenu={(event) =>
                taskContextMenu.set({
                  x: event.pagePosition.x,
                  y: event.pagePosition.y,
                  taskId: task().id,
                })
              }
            >
              <If
                when={batchMode()}
                else={
                  <Checkbox
                    checked={task().done !== 0}
                    onChange={() => void toggleTask(task())}
                    accessibilityLabel={`完成 ${task().title}`}
                  />
                }
              >
                <Checkbox
                  checked={selectedIds().has(task().id)}
                  onChange={() => toggleSelectTask(task().id)}
                  accessibilityLabel={`选择 ${task().title}`}
                />
              </If>
              <View class="flex-1 min-w-0 flex-row items-center gap-[6px]">
                <Text
                  class={
                    task().done !== 0
                      ? "text-[12px] text-muted-foreground line-through line-clamp-1"
                      : "text-[12px] text-foreground line-clamp-1"
                  }
                >
                  {task().title}
                </Text>
              </View>
              <If when={wide()}>
                <Text class="w-[110px] shrink-0 text-[12px] text-muted-foreground line-clamp-1">
                  {projectNameFast(task())}
                </Text>
                <Text class="w-[64px] shrink-0 text-[12px] text-muted-foreground">
                  {statusLabel(task())}
                </Text>
              </If>
              <View class="w-[92px] shrink-0">
                <DueText task={task()} />
              </View>
              <If when={wide()}>
                <View class="w-[100px] shrink-0 flex-row items-center gap-[4px]">
                  <Each of={(labelsByTask()[task().id] ?? []).slice(0, 2)} key={(label) => label.id}>
                    {(label) => (
                      <View class="flex-row items-center gap-[2px]">
                        <View
                          class="w-[5px] h-[5px] rounded-full"
                          style={{ backgroundColor: label().hex_color }}
                        />
                        <Text class="text-[12px] text-muted-foreground line-clamp-1">
                          {label().title}
                        </Text>
                      </View>
                    )}
                  </Each>
                </View>
              </If>
              <View class="w-[52px] shrink-0 flex-row items-center gap-[4px]">
                <If when={task().priority > 0}>
                  <View
                    class="w-[3px] h-[12px] rounded-full"
                    style={{ backgroundColor: priorityColor(task().priority) }}
                  />
                </If>
                <Text class="text-[12px] text-muted-foreground">
                  {PRIORITY_LABEL[task().priority]}
                </Text>
              </View>
            </View>
          )}
        </List>
        <If when={visibleTasks().length === 0}>
          <View class="py-[36px] items-center gap-[4px]">
            <Icon name="Tasks" size="lg" />
            <Text class="text-[13px] text-muted-foreground">没有可展示的任务</Text>
          </View>
        </If>
      </View>
    </View>
  );
}

type BoardGroup = "status" | "priority" | "project";

function boardTasks(group: BoardGroup): { key: string; label: string; tasks: Task[] }[] {
  const list = visibleTasks();
  if (group === "project") {
    const map = new Map<string, { key: string; label: string; tasks: Task[] }>();
    for (const task of list) {
      const key = task.project_id == null ? "none" : String(task.project_id);
      if (!map.has(key)) {
        map.set(key, { key, label: projectNameFast(task), tasks: [] });
      }
      map.get(key)!.tasks.push(task);
    }
    return [...map.values()];
  }
  if (group === "priority") {
    const buckets = [
      { key: "p0", label: "无优先级", match: (t: Task) => t.priority === 0 },
      { key: "p12", label: "低 / 中", match: (t: Task) => t.priority === 1 || t.priority === 2 },
      { key: "p3", label: "高", match: (t: Task) => t.priority === 3 },
      { key: "p45", label: "紧急 / 最高", match: (t: Task) => t.priority >= 4 },
    ];
    return buckets.map((bucket) => ({
      key: bucket.key,
      label: bucket.label,
      tasks: list.filter(bucket.match),
    }));
  }
  const columns = [
    { key: "pending", label: "未开始", match: (t: Task) => t.done === 0 && t.status !== "doing" },
    { key: "doing", label: "进行中", match: (t: Task) => t.done === 0 && t.status === "doing" },
  ];
  if (showDone() || list.some((task) => task.done !== 0)) {
    columns.push({ key: "done", label: "已完成", match: (t: Task) => t.done !== 0 });
  }
  return columns.map((column) => ({
    key: column.key,
    label: column.label,
    tasks: list.filter(column.match),
  }));
}

function BoardCard(props: { task: Task }) {
  return (
    <View
      class="w-full flex-col gap-[3px] p-[10px] rounded-[18px] bg-card border border-border hover:bg-muted/40 active:bg-muted"
      onPress={() => void selectTask(props.task.id)}
      onContextMenu={(event) =>
        taskContextMenu.set({
          x: event.pagePosition.x,
          y: event.pagePosition.y,
          taskId: props.task.id,
        })
      }
    >
      <Text
        class={
          props.task.done !== 0
            ? "text-[13px] text-muted-foreground line-through line-clamp-2"
            : "text-[13px] text-foreground line-clamp-2"
        }
      >
        {props.task.title}
      </Text>
      <View class="flex-row items-center gap-[6px]">
        <If when={props.task.priority > 0}>
          <View
            class="w-[3px] h-[10px] rounded-full"
            style={{ backgroundColor: priorityColor(props.task.priority) }}
          />
        </If>
        <DueText task={props.task} />
        <Text class="flex-1 text-[12px] text-muted-foreground line-clamp-1">
          {projectNameFast(props.task)}
        </Text>
      </View>
    </View>
  );
}

/** 看板：支持按状态 / 优先级 / 项目分组。 */
export function BoardView() {
  const group = signal<BoardGroup>("status");
  const columns = () => boardTasks(group());
  return (
    <View class="flex-1 min-h-0 flex-col">
      <View class="h-[36px] shrink-0 flex-row items-center gap-[8px] px-[16px]">
        <Text class="text-[13px] font-medium text-muted-foreground">
          分组：{group() === "status" ? "状态" : group() === "priority" ? "优先级" : "项目"}
        </Text>
        <DropdownMenu trigger={<Button size="xs">切换分组</Button>}>
          <DropdownMenuItem checked={group() === "status"} onSelect={() => group.set("status")}>
            按状态
          </DropdownMenuItem>
          <DropdownMenuItem checked={group() === "priority"} onSelect={() => group.set("priority")}>
            按优先级
          </DropdownMenuItem>
          <DropdownMenuItem checked={group() === "project"} onSelect={() => group.set("project")}>
            按项目
          </DropdownMenuItem>
        </DropdownMenu>
        <Button
          size="xs"
          variant={showDone() ? "primary" : "default"}
          onPress={() => showDone.update((value) => !value)}
        >
          显示已完成
        </Button>
        <View class="flex-1" />
        <Text class="text-[12px] text-muted-foreground">{visibleTasks().length} 项</Text>
      </View>
      <ScrollArea orientation="horizontal" class="flex-1 min-h-0">
        <View class="flex-row items-start gap-[10px] px-[16px] pb-[12px]">
          <Each of={columns()} key={(column) => column.key}>
            {(column) => (
              <View class="w-[260px] shrink-0 flex-col gap-[6px] p-[10px] rounded-[22px] bg-muted">
                <View class="flex-row items-center justify-between px-[4px]">
                  <Text class="text-[13px] font-semibold text-foreground">{column().label}</Text>
                  <Text class="text-[12px] text-muted-foreground">{column().tasks.length}</Text>
                </View>
                <If when={column().tasks.length === 0}>
                  <Text class="px-[4px] py-[12px] text-[12px] text-muted-foreground">暂无任务</Text>
                </If>
                <Each of={column().tasks} key={(task) => task.id}>
                  {(task) => <BoardCard task={task()} />}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </ScrollArea>
    </View>
  );
}

/** 四象限：重要×紧急 2×2；每格独立分组与计数。 */
export function MatrixView() {
  const quadrants = computed(() => {
    const today = todayZero();
    const groups: Task[][] = [[], [], [], []];
    for (const task of visibleTasks()) {
      if (task.done !== 0) continue;
      const urgent = task.due_date != null && localDayZero(task.due_date) <= today;
      const important = task.priority >= 3;
      const index = important ? (urgent ? 0 : 1) : urgent ? 2 : 3;
      groups[index].push(task);
    }
    return groups;
  });
  const meta = [
    { title: "重要且紧急", color: token("ink") },
    { title: "重要不紧急", color: token("titanium") },
    { title: "不重要但紧急", color: token("ember") },
    { title: "不重要不紧急", color: token("titanium-2") },
  ];
  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="flex-row flex-wrap gap-[10px] p-[16px]">
        <Each of={meta} key={(item) => item.title}>
          {(item, index) => (
            <View class="flex-1 min-w-[280px] flex-col gap-[6px] p-[12px] rounded-[26px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.05)]">
              <View class="flex-row items-center gap-[6px] px-[4px]">
                <View
                  class="w-[8px] h-[8px] rounded-full"
                  style={{ backgroundColor: item().color }}
                />
                <Text class="flex-1 text-[13px] font-semibold text-foreground">
                  {item().title}
                </Text>
                <Text class="text-[12px] text-muted-foreground">
                  {quadrants()[index()]?.length ?? 0}
                </Text>
              </View>
              <If when={(quadrants()[index()]?.length ?? 0) === 0}>
                <Text class="px-[4px] py-[10px] text-[12px] text-muted-foreground">暂无任务</Text>
              </If>
              <Each of={quadrants()[index()] ?? []} key={(task) => task.id}>
                {(task) => <BoardCard task={task()} />}
              </Each>
            </View>
          )}
        </Each>
      </View>
    </ScrollArea>
  );
}
