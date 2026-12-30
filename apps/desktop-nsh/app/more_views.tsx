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
import { BatchActionBar } from "./batch_bar";
import {
  BASE_SORT_DIR,
  batchMode,
  detailPaneOpen,
  dropTaskOnBoard,
  labelsByTask,
  newTaskOpen,
  projects,
  selectTask,
  selectedIds,
  setShowDone,
  setSortDir,
  setSortKey,
  showDone,
  sidebarCollapsed,
  sortDir,
  sortKey,
  taskContextMenu,
  tableRowHeight,
  tableRowHeightClass,
  taskReminders,
  todayZero,
  toggleSelectTask,
  toggleTask,
  visibleTasks,
} from "./store";
import { shortLayout, tableWide, workspaceWidth } from "./layout";
import type { SortKey } from "./store";
import type { Task } from "./types";
import { formatDateTime, formatDue, formatDueTime, isOverdue, localDayZero, priorityColor, PRIORITY_LABEL } from "./format";
import { formatMinutesShort } from "./capacity";
import {
  BOARD_GROUP_LABEL,
  boardColumnKey,
  DUE_BUCKET_LABEL,
  DUE_BUCKET_ORDER,
  dueBucketOf,
  parseTaskDrag,
  placementForY,
  primaryLabelId,
  type BoardGroup,
  type DropPlacement,
  type DueBucket,
} from "./drag";

/** 看板卡片拖拽落点提示（虚拟化/嵌套卡共享的瞬态信号）。 */
const boardDropHint = signal<{ taskId: number; placement: DropPlacement } | null>(null);

const projectNameMap = computed(() => {
  const map = new Map<number, string>();
  for (const project of projects()) map.set(project.id, project.title);
  return map;
});

/** 看板项目列序缓存：中文拼音序只在项目列表变化时重排，切分组/滚动不再重复排序。 */
const sortedProjects = computed(() =>
  projects()
    .slice()
    .sort((a, b) => a.title.localeCompare(b.title, "zh-Hans-CN")),
);

function projectNameFast(task: Task): string {
  if (task.project_id == null) return "收件箱";
  return projectNameMap().get(task.project_id) ?? "收件箱";
}

function statusLabel(task: Task): string {
  if (task.done !== 0) return "已完成";
  return task.status === "doing" ? "进行中" : "待办";
}

function DueText(props: { task: Task }) {
  const full = () =>
    props.task.due_date == null ? "未设置截止日期" : formatDateTime(props.task.due_date);
  return (
    <View tooltip={<Text class="text-[12px] text-foreground">{full()}</Text>} class="min-w-0">
      <Text
        class={
          isOverdue(props.task.due_date, todayZero())
            ? "text-[12px] text-destructive line-clamp-1"
            : "text-[12px] text-muted-foreground line-clamp-1"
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
    </View>
  );
}

/** 表格：任务 / 项目 / 状态 / 开始 / 截止 / 标签 / 时长 / 优先级；表头点击切换排序方向；虚拟化 List 行高 30。 */
export function TableView() {
  const wide = () => {
    const width = windowSize().width;
    return tableWide(
      workspaceWidth(width, width >= 840, width >= 1200, sidebarCollapsed(), detailPaneOpen()),
    );
  };
  const toggleSort = (key: SortKey) => {
    if (sortKey() === key) setSortDir(sortDir() === "asc" ? "desc" : "asc");
    else setSortKey(key);
  };
  const arrow = (key: SortKey) =>
    sortKey() === key ? (sortDir() === "asc" ? " ↑" : " ↓") : "";
  return (
    <View class="flex-1 min-h-0 flex-col px-[16px] py-[12px]">
      <View class="flex-1 min-h-0 flex-col rounded-[26px] bg-card border border-border overflow-hidden">
        <View class="h-[36px] shrink-0 flex-row items-center gap-[8px] px-[16px] border-b border-border">
          <Text class="text-[13px] font-medium text-muted-foreground">表格视图</Text>
          <If when={!batchMode()}>
            <Button size="xs" accessibilityLabel="批量选择表格" onPress={() => batchMode.set(true)}>
              批量
            </Button>
          </If>
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">{visibleTasks().length} 项</Text>
        </View>
        <BatchActionBar />
        <View class="h-[30px] shrink-0 flex-row items-center gap-[8px] px-[22px] border-b border-border">
          <View class="w-[18px] shrink-0" />
          <View
            class="flex-1 min-w-0 rounded-[6px] focus-visible:ring-2 focus-visible:ring-primary/50"
            role="button"
            accessibilityLabel="按任务标题排序"
            onPress={() => toggleSort("title")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              任务{arrow("title")}
            </Text>
          </View>
          <If when={wide()}>
            <Text class="w-[100px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              项目
            </Text>
            <Text class="w-[56px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              状态
            </Text>
            <View
              class="w-[88px] shrink-0 rounded-[6px] focus-visible:ring-2 focus-visible:ring-primary/50"
              role="button"
              accessibilityLabel="按开始日期排序"
              onPress={() => toggleSort("start")}
            >
              <Text class="text-[12px] font-semibold text-muted-foreground">
                开始{arrow("start")}
              </Text>
            </View>
          </If>
          <View
            class="w-[116px] shrink-0 rounded-[6px] focus-visible:ring-2 focus-visible:ring-primary/50"
            role="button"
            accessibilityLabel="按截止日期排序"
            onPress={() => toggleSort("due")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              截止{arrow("due")}
            </Text>
          </View>
          <If when={wide()}>
            <Text class="w-[90px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              标签
            </Text>
            <Text class="w-[48px] shrink-0 text-[12px] font-semibold text-muted-foreground">
              时长
            </Text>
          </If>
          <View
            class="w-[52px] shrink-0 rounded-[6px] focus-visible:ring-2 focus-visible:ring-primary/50"
            role="button"
            accessibilityLabel="按优先级排序"
            onPress={() => toggleSort("priority")}
          >
            <Text class="text-[12px] font-semibold text-muted-foreground">
              优先级{arrow("priority")}
            </Text>
          </View>
        </View>
        <List
          testID="table-list"
          class="flex-1 min-h-0"
          contentClass="px-[12px]"
          each={visibleTasks()}
          keyExtractor={(task) => String(task.id)}
          estimatedItemSize={tableRowHeight()}
        >
          {(task) => (
            <View
              testID={`table-row-${task().id}`}
              role="button"
              accessibilityLabel={task().title}
              accessibilityState={{ selected: selectedIds().has(task().id) && batchMode() }}
              class={
                `${tableRowHeightClass()} flex-row items-center gap-[8px] px-[10px] border-b border-border ` +
                (selectedIds().has(task().id) && batchMode()
                  ? "bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
                  : "hover:bg-muted/60 active:bg-muted transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50")
              }
              onPress={(event) => {
                if (batchMode()) toggleSelectTask(task().id, event.modifiers.shift);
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
                <Text class="w-[100px] shrink-0 text-[12px] text-muted-foreground line-clamp-1">
                  {projectNameFast(task())}
                </Text>
                <Text class="w-[56px] shrink-0 text-[12px] text-muted-foreground">
                  {statusLabel(task())}
                </Text>
                <Text class="w-[88px] shrink-0 text-[12px] text-muted-foreground line-clamp-1">
                  {task().start_date != null ? formatDue(task().start_date, todayZero()) : "—"}
                </Text>
              </If>
              <View class="w-[116px] shrink-0">
                <DueText task={task()} />
              </View>
              <If when={wide()}>
                <View class="w-[90px] shrink-0 flex-row items-center gap-[4px]">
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
                <Text class="w-[48px] shrink-0 text-[12px] text-muted-foreground">
                  {task().duration_minutes != null && task().duration_minutes! > 0
                    ? formatMinutesShort(task().duration_minutes!)
                    : "—"}
                </Text>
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

function boardTasks(group: BoardGroup): { key: string; label: string; tasks: Task[] }[] {
  const list = visibleTasks();
  const now = Date.now();
  if (group === "project") {
    const sorted = sortedProjects();
    const activeIds = new Set(sorted.map((project) => project.id));
    // 单遍分桶：归档/已删项目的任务回落「未分组」（对齐 Tauri kanban-project 口径）。
    const buckets = new Map<number | null, Task[]>();
    for (const task of list) {
      const key =
        task.project_id != null && activeIds.has(task.project_id) ? task.project_id : null;
      const bucket = buckets.get(key);
      if (bucket) bucket.push(task);
      else buckets.set(key, [task]);
    }
    const columns = sorted.map((project) => ({
      key: String(project.id),
      label: project.title,
      tasks: buckets.get(project.id) ?? [],
    }));
    columns.push({
      key: "none",
      label: "未分组",
      tasks: buckets.get(null) ?? [],
    });
    return columns;
  }
  if (group === "priority") {
    // 与 Tauri 看板同口径：0-5 六档精确分列（最高 → 无优先级）。
    const buckets: Task[][] = [[], [], [], [], [], []];
    for (const task of list) {
      const level = task.priority >= 0 && task.priority <= 5 ? task.priority : 0;
      buckets[level].push(task);
    }
    return [5, 4, 3, 2, 1, 0].map((level) => ({
      key: `pri:${level}`,
      label: PRIORITY_LABEL[level] ?? `P${level}`,
      tasks: buckets[level],
    }));
  }
  if (group === "label") {
    // 有任务的标签各一列（中文拼音序）+ 末列未贴标签；多标签按最小 label id 单归属。
    const byTask = labelsByTask();
    const seen = new Map<number, { id: number; title: string; hex_color: string }>();
    const buckets = new Map<string, Task[]>();
    for (const task of list) {
      const taskLabels = byTask[task.id] ?? [];
      const primary = primaryLabelId(taskLabels);
      const key = primary == null ? "lbl:none" : `lbl:${primary}`;
      if (primary != null && !seen.has(primary)) {
        const label = taskLabels.find((row) => row.id === primary);
        if (label) seen.set(primary, label);
      }
      const bucket = buckets.get(key);
      if (bucket) bucket.push(task);
      else buckets.set(key, [task]);
    }
    const columns = [...seen.values()]
      .sort((a, b) => a.title.localeCompare(b.title, "zh-Hans-CN"))
      .map((label) => ({
        key: `lbl:${label.id}`,
        label: label.title,
        tasks: buckets.get(`lbl:${label.id}`) ?? [],
      }));
    columns.push({
      key: "lbl:none",
      label: "未贴标签",
      tasks: buckets.get("lbl:none") ?? [],
    });
    return columns;
  }
  if (group === "due") {
    // 逾期 / 今天 / 本周 / 以后 / 无截止日期五桶（含空桶，固定顺序）。
    const buckets: Record<DueBucket, Task[]> = {
      overdue: [],
      today: [],
      week: [],
      later: [],
      none: [],
    };
    for (const task of list) buckets[dueBucketOf(task.due_date, now)].push(task);
    return DUE_BUCKET_ORDER.map((bucket) => ({
      key: `due:${bucket}`,
      label: DUE_BUCKET_LABEL[bucket],
      tasks: buckets[bucket],
    }));
  }
  const pending: Task[] = [];
  const doing: Task[] = [];
  const done: Task[] = [];
  for (const task of list) {
    if (task.done !== 0) done.push(task);
    else if (task.status === "doing") doing.push(task);
    else pending.push(task);
  }
  const columns = [
    { key: "pending", label: "未开始", tasks: pending },
    { key: "doing", label: "进行中", tasks: doing },
  ];
  if (showDone() || done.length > 0) {
    columns.push({ key: "done", label: "已完成", tasks: done });
  }
  return columns;
}

function BoardCard(props: { task: Task; boardGroup?: BoardGroup }) {
  const dragGroup = props.boardGroup;
  const draggable = () => dragGroup != null && !batchMode();
  const dropPlacement = () => {
    const hint = boardDropHint();
    return hint != null && hint.taskId === props.task.id ? hint.placement : null;
  };
  const cardStyle = () => {
    const placement = dropPlacement();
    if (placement == null) return undefined;
    return {
      boxShadow:
        placement === "before"
          ? `inset 0 2px 0 0 ${token("primary")}`
          : `inset 0 -2px 0 0 ${token("primary")}`,
    };
  };
  const acceptsTask = (value: unknown) => {
    const payload = parseTaskDrag(value);
    return draggable() && payload != null && payload.id !== props.task.id;
  };
  const taskLabels = () => labelsByTask()[props.task.id] ?? [];
  const reminders = () => taskReminders(props.task.id);
  return (
    <View
      testID={`board-card-${props.task.id}`}
      dragValue={draggable() ? { kind: "task", id: props.task.id, from: "board" } : undefined}
      dragPreview={
        draggable() ? (
          <View class="max-w-[240px] flex-col gap-[2px] p-[10px] rounded-[8px] bg-card border border-border shadow-[0_12px_28px_rgba(17,17,20,0.18)]">
            <Text class="text-[13px] text-foreground line-clamp-2">{props.task.title}</Text>
            <Text class="text-[12px] text-muted-foreground">{projectNameFast(props.task)}</Text>
          </View>
        ) : undefined
      }
      canDrop={draggable() ? acceptsTask : undefined}
      onDragOver={
        draggable()
          ? (event) => {
              const placement = placementForY(event.y, event.height);
              const previous = boardDropHint();
              if (previous?.taskId !== props.task.id || previous.placement !== placement) {
                boardDropHint.set({ taskId: props.task.id, placement });
              }
            }
          : undefined
      }
      onDragLeave={
        draggable()
          ? () => {
              if (boardDropHint()?.taskId === props.task.id) boardDropHint.set(null);
            }
          : undefined
      }
      onDrop={
        draggable()
          ? (event) => {
              const payload = parseTaskDrag(event.value);
              boardDropHint.set(null);
              if (payload == null || payload.id === props.task.id) return;
              void dropTaskOnBoard(
                dragGroup!,
                payload.id,
                boardColumnKey(dragGroup!, props.task, labelsByTask()[props.task.id]),
                {
                  taskId: props.task.id,
                  placement: placementForY(event.y, event.height),
                },
              );
            }
          : undefined
      }
      role="button"
      accessibilityLabel={props.task.title}
      accessibilityState={{ selected: batchMode() && selectedIds().has(props.task.id) }}
      class={
        batchMode() && selectedIds().has(props.task.id)
          ? "w-full flex-col gap-[6px] p-[10px] rounded-[8px] bg-accent border border-primary hover:bg-accent active:bg-accent data-dragging:opacity-45 data-drag-over:border-primary transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
          : "w-full flex-col gap-[6px] p-[10px] rounded-[8px] bg-card border border-border hover:bg-muted/40 active:bg-muted data-dragging:opacity-45 data-drag-over:border-primary transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      }
      style={cardStyle()}
      onPress={(event) => {
        if (batchMode()) toggleSelectTask(props.task.id, event.modifiers.shift);
        else void selectTask(props.task.id);
      }}
      onContextMenu={(event) =>
        taskContextMenu.set({
          x: event.pagePosition.x,
          y: event.pagePosition.y,
          taskId: props.task.id,
        })
      }
    >
      <View class="flex-row items-start gap-[6px]">
        <If
          when={batchMode()}
          else={
            <Checkbox
              checked={props.task.done !== 0}
              testID={`board-complete-${props.task.id}`}
              accessibilityLabel={props.task.done !== 0 ? "标记未完成" : "标记完成"}
              onChange={() => void toggleTask(props.task)}
            />
          }
        >
          <Checkbox
            checked={selectedIds().has(props.task.id)}
            testID={`board-select-${props.task.id}`}
            accessibilityLabel={`选择 ${props.task.title}`}
            onChange={() => toggleSelectTask(props.task.id)}
          />
        </If>
        <Text
          class={
            props.task.done !== 0
              ? "flex-1 min-w-0 text-[12px] text-muted-foreground line-through line-clamp-2"
              : "flex-1 min-w-0 text-[12px] text-foreground line-clamp-2"
          }
        >
          {props.task.title}
        </Text>
        <If when={props.task.is_favorite !== 0}>
          <Icon name="Star" size="xs" />
        </If>
      </View>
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
        <If when={reminders().length > 0}>
          <View class="flex-row items-center gap-[2px]">
            <Icon name="Schedule" size="xs" />
            <Text class="text-[12px] text-muted-foreground">
              {formatDueTime(reminders()[0].remind_at)}
            </Text>
          </View>
        </If>
        <If when={(props.task.percent_done ?? 0) > 0 && (props.task.percent_done ?? 0) < 100}>
          <Text class="shrink-0 text-[12px] text-muted-foreground tabular-nums">
            {Math.round(props.task.percent_done ?? 0)}%
          </Text>
        </If>
        <If when={(props.task.duration_minutes ?? 0) > 0}>
          <Text class="shrink-0 text-[12px] text-muted-foreground tabular-nums">
            {formatMinutesShort(props.task.duration_minutes!)}
          </Text>
        </If>
      </View>
      <If when={taskLabels().length > 0}>
        <View class="flex-row items-center flex-wrap gap-[6px]">
          <Each of={taskLabels().slice(0, 2)} key={(label) => label.id}>
            {(label) => (
              <View class="flex-row items-center gap-[3px]">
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
    </View>
  );
}

/** 看板：支持按状态 / 优先级 / 项目分组；卡片可跨列拖拽改归属与列内重排。 */
export function BoardView() {
  const group = signal<BoardGroup>("status");
  const columns = computed(() => boardTasks(group()));
  // 列内走 List 虚拟化（与任务列表/表格同口径）：大库不一次挂载全部卡片。
  const acceptsTask = (value: unknown) => parseTaskDrag(value) != null;
  return (
    <View class="flex-1 min-h-0 flex-col">
      <BatchActionBar />
      <View class="h-[36px] shrink-0 flex-row items-center gap-[8px] px-[16px]">
        <Text class="text-[13px] font-medium text-muted-foreground">
          分组：{BOARD_GROUP_LABEL[group()]}
        </Text>
        <DropdownMenu trigger={<Button size="xs">切换分组</Button>}>
          <Each
            of={[
              { key: "status", label: "按状态" },
              { key: "priority", label: "按优先级" },
              { key: "project", label: "按项目" },
              { key: "label", label: "按标签" },
              { key: "due", label: "按截止日期" },
            ]}
            key={(item) => item.key}
          >
            {(item) => (
              <DropdownMenuItem
                checked={group() === item().key}
                onSelect={() => group.set(item().key as BoardGroup)}
              >
                {item().label}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <Button
          size="xs"
          variant={showDone() ? "primary" : "default"}
          onPress={() => setShowDone(!showDone())}
        >
          显示已完成
        </Button>
        <If when={!batchMode()}>
          <Button size="xs" accessibilityLabel="批量选择卡片" onPress={() => batchMode.set(true)}>
            批量
          </Button>
        </If>
        <View class="flex-1" />
        <Text class="text-[12px] text-muted-foreground">{visibleTasks().length} 项</Text>
      </View>
      <If when={visibleTasks().length === 0}>
        <View class="mx-[16px] mb-[8px] flex-row items-center gap-[8px] rounded-[16px] border border-border bg-card px-[12px] py-[8px]">
          <Icon name="Tasks" size="sm" />
          <View class="flex-1 min-w-0 flex-col">
            <Text class="text-[13px] font-medium text-foreground">没有可展示的任务</Text>
            <Text class="text-[12px] text-muted-foreground line-clamp-1">
              新建第一条任务后，可按状态、优先级、项目、标签或截止日期分列查看
            </Text>
          </View>
          <Button size="sm" variant="primary" onPress={() => newTaskOpen.set(true)}>
            新建任务
          </Button>
        </View>
      </If>
      <ScrollArea orientation="horizontal" class="flex-1 min-h-0" testID="board-scroll">
        <View class="flex-row items-start gap-[10px] px-[16px] pb-[12px]">
          <Each of={columns()} key={(column) => column.key}>
            {(column) => (
              <View
                testID={`board-col-${column().key}`}
                accessibilityLabel={`看板列 ${column().label}`}
                canDrop={acceptsTask}
                onDrop={(event) => {
                  const payload = parseTaskDrag(event.value);
                  if (payload == null) return;
                  boardDropHint.set(null);
                  void dropTaskOnBoard(group(), payload.id, column().key, null);
                }}
                class="w-[248px] shrink-0 flex-col gap-[8px] data-drag-over:bg-accent/60 rounded-[8px] transition-colors duration-150 motion-reduce:transition-none"
                style={{
                  height: shortLayout(windowSize().height)
                    ? Math.max(72, windowSize().height - 300)
                    : Math.max(260, windowSize().height - 250),
                }}
              >
                <View class="shrink-0 flex-row items-center gap-[6px]">
                  <View class="w-[7px] h-[7px] rounded-full bg-primary" />
                  <Text class="flex-1 min-w-0 text-[12px] font-semibold text-foreground line-clamp-1">
                    {column().label}
                  </Text>
                  <Text class="text-[11px] text-muted-foreground">{column().tasks.length}</Text>
                </View>
                <If when={column().tasks.length === 0}>
                  <Text class="px-[4px] py-[12px] text-[12px] text-muted-foreground">暂无任务</Text>
                </If>
                <If when={column().tasks.length > 0}>
                  <List
                    testID={`board-list-${column().key}`}
                    class="flex-1 min-h-0"
                    each={column().tasks}
                    keyExtractor={(task) => String(task.id)}
                    estimatedItemSize={76}
                  >
                    {(task) => (
                      <View class="pb-[6px]">
                        <BoardCard task={task()} boardGroup={group()} />
                      </View>
                    )}
                  </List>
                </If>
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
  // 四象限走 List 虚拟化：每格按可用高度定高滚动，大库不一次挂载全部卡片。
  const listHeight = (count: number) =>
    Math.min(Math.max(140, count * 76), Math.max(220, Math.floor((windowSize().height - 360) / 2)));
  return (
    <View class="flex-1 min-h-0 flex-col">
    <View class="h-[36px] shrink-0 flex-row items-center gap-[8px] px-[16px]">
      <Text class="text-[13px] font-medium text-muted-foreground">四象限</Text>
      <If when={!batchMode()}>
        <Button size="xs" accessibilityLabel="批量选择四象限" onPress={() => batchMode.set(true)}>
          批量
        </Button>
      </If>
      <View class="flex-1" />
      <Text class="text-[12px] text-muted-foreground">
        {quadrants().reduce((sum, rows) => sum + rows.length, 0)} 项
      </Text>
    </View>
    <BatchActionBar />
    <ScrollArea class="flex-1 min-h-0">
      <View class="flex-row flex-wrap gap-[10px] p-[16px]">
        <Each of={meta} key={(item) => item.title}>
          {(item, index) => (
            <View class="flex-1 min-w-[280px] flex-col rounded-[8px] bg-card border border-border overflow-hidden">
              <View class="w-full h-[3px] shrink-0" style={{ backgroundColor: item().color }} />
              <View class="flex-row items-center gap-[8px] px-[12px] pt-[8px] pb-[4px]">
                <View
                  class="w-[18px] h-[18px] shrink-0 rounded-full items-center justify-center"
                  style={{ backgroundColor: token("muted") }}
                >
                  <Text class="text-[11px] font-bold" style={{ color: item().color }}>
                    {["Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ"][index()]}
                  </Text>
                </View>
                <Text class="flex-1 text-[14px] font-semibold text-foreground">
                  {item().title}
                </Text>
                <Text class="text-[12px] font-semibold text-muted-foreground">
                  {quadrants()[index()]?.length ?? 0}
                </Text>
              </View>
              <View class="flex-1 flex-col gap-[6px] px-[12px] pb-[12px]">
              <If when={(quadrants()[index()]?.length ?? 0) === 0}>
                <Text class="text-[12px] text-[var(--on-surface-variant-actions)]">暂无任务</Text>
              </If>
              <If when={(quadrants()[index()]?.length ?? 0) > 0}>
                <View
                  class="min-h-0"
                  style={{ height: listHeight(quadrants()[index()]?.length ?? 0) }}
                >
                  <List
                    testID={`matrix-list-${index()}`}
                    class="flex-1 min-h-0"
                    each={quadrants()[index()] ?? []}
                    keyExtractor={(task) => String(task.id)}
                    estimatedItemSize={76}
                  >
                    {(task) => (
                      <View class="pb-[6px]">
                        <BoardCard task={task()} />
                      </View>
                    )}
                  </List>
                </View>
              </If>
              </View>
            </View>
          )}
        </Each>
      </View>
    </ScrollArea>
    </View>
  );
}
