// 表格 / 看板 / 四象限 / 日历四个替代视图（数据同源，只换呈现）。
import { effect, List, signal, Text, View } from "nsh";
import {
  Checkbox,
  IconButton,
  UiText,
  ScrollArea,
} from "./kit";
import {
  holidayOn,
  loadHolidays,
  projects,
  selectTask,
  todayZero,
  toggleTask,
  visibleTasks,
} from "./store";
import type { Task, HolidayInfo } from "./types";
import { DAY, formatDue, isOverdue, localDayZero, PRIORITY_LABEL } from "./format";

function projectName(task: Task): string {
  if (task.project_id == null) return "收件箱";
  return projects().find((project) => project.id === task.project_id)?.title ?? "收件箱";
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
      {formatDue(props.task.due_date, todayZero())}
    </Text>
  );
}

/** 表格：任务 / 项目 / 截止 / 优先级 四列（虚拟化 List，行高 30）。 */
export function TableView() {
  return (
    <View class="flex-1 min-h-0 flex-col">
      <View class="h-[34px] mt-[8px] flex-row items-center gap-[8px] px-[22px] border-b border-border">
        <View class="w-[22px]" />
        <Text class="flex-1 text-[12px] font-semibold text-muted-foreground">任务</Text>
        <Text class="w-[110px] text-[12px] font-semibold text-muted-foreground">项目</Text>
        <Text class="w-[80px] text-[12px] font-semibold text-muted-foreground">截止</Text>
        <Text class="w-[52px] text-[12px] font-semibold text-muted-foreground">优先级</Text>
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
          <View class="h-[30px] flex-row items-center gap-[8px] px-[10px] border-b border-border active:bg-muted">
            <Checkbox
              checked={task().done !== 0}
              onChange={() => toggleTask(task())}
              accessibilityLabel={`完成 ${task().title}`}
            />
            <View class="flex-1 min-w-0 flex-row items-center gap-[6px]" onPress={() => selectTask(task().id)}>
              <Text
                class={
                  task().done !== 0
                    ? "text-[12px] text-muted-foreground line-through"
                    : "text-[12px] text-foreground"
                }
              >
                {task().title}
              </Text>
            </View>
            <View class="w-[110px] flex-row items-center gap-[5px]">
              <View class="w-[6px] h-[6px] rounded-full bg-muted-foreground" />
              <Text class="text-[12px] text-muted-foreground">{projectName(task())}</Text>
            </View>
            <View class="w-[80px]">
              <DueText task={task()} />
            </View>
            <Text class="w-[52px] text-[12px] text-muted-foreground">
              {PRIORITY_LABEL[task().priority]}
            </Text>
          </View>
        )}
      </List>
    </View>
  );
}

const BOARD_COLUMNS = [
  { key: "pending", label: "未开始" },
  { key: "doing", label: "进行中" },
  { key: "done", label: "已完成" },
];

function columnTasks(key: string): Task[] {
  return visibleTasks().filter((task) => {
    if (key === "done") return task.done !== 0;
    if (task.done !== 0) return false;
    if (key === "doing") return task.status === "doing";
    return task.status !== "doing";
  });
}

function BoardCard(props: { task: Task }) {
  return (
    <View
      class="w-full flex-col gap-[3px] p-[10px] rounded-[18px] bg-background border border-border active:bg-muted"
      onPress={() => selectTask(props.task.id)}
    >
      <Text
        class={
          props.task.done !== 0
            ? "text-[12px] text-muted-foreground line-through"
            : "text-[12px] text-foreground"
        }
      >
        {props.task.title}
      </Text>
      <View class="flex-row items-center gap-[6px]">
        <DueText task={props.task} />
        <Text class="text-[12px] text-muted-foreground">{projectName(props.task)}</Text>
      </View>
    </View>
  );
}

/** 看板：按状态三列。 */
export function BoardView() {
  return (
    <ScrollArea orientation="horizontal" class="flex-1 min-h-0">
      <View class="flex-row items-start gap-[10px] p-[12px]">
        <Each of={BOARD_COLUMNS} key={(column) => column.key}>
          {(column) => (
            <View class="w-[248px] shrink-0 flex-col gap-[6px] p-[12px] rounded-[20px] bg-muted">
              <View class="flex-row items-center justify-between px-[4px]">
                <Text class="text-[12px] font-semibold text-foreground">{column().label}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {columnTasks(column().key).length}
                </Text>
              </View>
              <Each of={columnTasks(column().key)} key={(task) => task.id}>
                {(task) => <BoardCard task={task()} />}
              </Each>
            </View>
          )}
        </Each>
      </View>
    </ScrollArea>
  );
}

function quadrantTasks(index: number): Task[] {
  const today = todayZero();
  const urgent = (task: Task) =>
    task.due_date != null && localDayZero(task.due_date) <= today;
  const important = (task: Task) => task.priority >= 3;
  return visibleTasks().filter((task) => {
    const i = important(task) ? (urgent(task) ? 0 : 1) : urgent(task) ? 2 : 3;
    return i === index;
  });
}

const QUADRANTS = [
  { title: "重要且紧急", tint: "#111114" },
  { title: "重要不紧急", tint: "#63636a" },
  { title: "不重要但紧急", tint: "#d9480f" },
  { title: "不重要不紧急", tint: "#9c9ca3" },
];

function QuadrantCard(props: { index: number; title: string; tint: string }) {
  return (
    <View class="flex-1 min-w-[280px] flex-col gap-[6px] p-[12px] rounded-[26px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.05)]">
      <View class="flex-row items-center gap-[6px] px-[4px]">
        <View class="w-[8px] h-[8px] rounded-full" style={{ backgroundColor: props.tint }} />
        <Text class="flex-1 text-[12px] font-semibold text-foreground">{props.title}</Text>
        <Text class="text-[12px] text-muted-foreground">
          {quadrantTasks(props.index).length}
        </Text>
      </View>
      <Each of={quadrantTasks(props.index)} key={(task) => task.id}>
        {(task) => <BoardCard task={task()} />}
      </Each>
    </View>
  );
}

/** 四象限：重要×紧急 2×2。 */
export function MatrixView() {
  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="flex-row flex-wrap gap-[10px] p-[12px]">
        <QuadrantCard index={0} title={QUADRANTS[0].title} tint={QUADRANTS[0].tint} />
        <QuadrantCard index={1} title={QUADRANTS[1].title} tint={QUADRANTS[1].tint} />
        <QuadrantCard index={2} title={QUADRANTS[2].title} tint={QUADRANTS[2].tint} />
        <QuadrantCard index={3} title={QUADRANTS[3].title} tint={QUADRANTS[3].tint} />
      </View>
    </ScrollArea>
  );
}

const WEEKDAYS = ["一", "二", "三", "四", "五", "六", "日"];

interface CalendarCell {
  key: string;
  day: number | null;
  isToday: boolean;
  holiday: HolidayInfo | null;
  tasks: Task[];
}

/** 日历：月网格 + 节假日休/班标记 + 当日任务（点击任务进详情）。 */
export function CalendarView() {
  effect(() => {
    void loadHolidays();
  });
  const cursor = signal({
    year: new Date(todayZero()).getFullYear(),
    month: new Date(todayZero()).getMonth(),
  });

  const cells = (): CalendarCell[] => {
    const { year, month } = cursor();
    const first = new Date(year, month, 1);
    const startWeekday = (first.getDay() + 6) % 7;
    const days = new Date(year, month + 1, 0).getDate();
    const today = todayZero();
    const list: CalendarCell[] = [];
    for (let i = 0; i < 42; i += 1) {
      const day = i - startWeekday + 1;
      if (day < 1 || day > days) {
        list.push({
          key: `empty-${i}`,
          day: null,
          isToday: false,
          holiday: null,
          tasks: [],
        });
        continue;
      }
      const dayMs = new Date(year, month, day).getTime();
      const tasks = visibleTasks().filter(
        (task) => task.due_date != null && localDayZero(task.due_date) === dayMs,
      );
      list.push({
        key: `${year}-${month}-${day}`,
        day,
        isToday: dayMs === today,
        holiday: holidayOn(dayMs),
        tasks,
      });
    }
    return list;
  };

  return (
    <View class="flex-1 min-h-0 flex-col">
      <View class="flex-row items-center gap-[8px] px-[12px] py-[6px]">
        <IconButton
          icon="ChevronLeft"
          size="sm"
          accessibilityLabel="上个月"
          onPress={() =>
            cursor.update((current) =>
              current.month === 0
                ? { year: current.year - 1, month: 11 }
                : { year: current.year, month: current.month - 1 },
            )
          }
        />
        <Text class="text-[15px] font-semibold text-foreground">
          {cursor().year} 年 {cursor().month + 1} 月
        </Text>
        <IconButton
          icon="ChevronRight"
          size="sm"
          accessibilityLabel="下个月"
          onPress={() =>
            cursor.update((current) =>
              current.month === 11
                ? { year: current.year + 1, month: 0 }
                : { year: current.year, month: current.month + 1 },
            )
          }
        />
        <View class="flex-1" />
        <UiText textType="footnote2" tone="muted">
          按截止日期排布
        </UiText>
      </View>
      <View class="flex-row px-[12px] py-[4px]">
        <Each of={WEEKDAYS} key={(name) => name}>
          {(name) => (
            <View class="flex-1 items-center">
              <Text class="text-[12px] text-muted-foreground">{name()}</Text>
            </View>
          )}
        </Each>
      </View>
      <ScrollArea class="flex-1 min-h-0">
        <View class="flex-row flex-wrap px-[12px] pb-[12px]">
          <Each of={cells()} key={(cell) => cell.key}>
            {(cell) => (
              <View
                class={
                  cell().isToday
                    ? "w-[14.28%] h-[86px] flex-col gap-[2px] p-[4px] border border-primary rounded-[12px]"
                    : "w-[14.28%] h-[86px] flex-col gap-[2px] p-[4px] border border-border"
                }
              >
                <View class="flex-row items-center gap-[4px]">
                  <Text
                    class={
                      cell().isToday
                        ? "text-[12px] font-semibold text-primary"
                        : "text-[12px] text-muted-foreground"
                    }
                  >
                    {cell().day ?? ""}
                  </Text>
                  <If when={cell().holiday != null}>
                    <Text
                      class={
                        cell().holiday?.is_holiday
                          ? "text-[9px] text-destructive"
                          : "text-[9px] text-muted-foreground"
                      }
                    >
                      {cell().holiday?.is_holiday ? "休" : "班"}
                    </Text>
                  </If>
                </View>
                <Each of={cell().tasks} key={(task) => task.id}>
                  {(task) => (
                    <View
                      class="w-full flex-row items-center gap-[3px] px-[2px] rounded-[8px] bg-muted active:bg-secondary"
                      onPress={() => selectTask(task().id)}
                    >
                      <Text class="flex-1 text-[9px] text-foreground" >
                        {task().title}
                      </Text>
                    </View>
                  )}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </ScrollArea>
    </View>
  );
}
