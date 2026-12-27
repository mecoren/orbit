// 日历视图：月 / 周 / 年 / 议程 / 时间轴 五档（对齐 Tauri calendar-view 语义，Apple 视觉语言）。
import { computed, effect, List, Scroll, signal, Text, token, untracked, View, windowSize } from "nsh";
import type { ScrollRef } from "nsh";
import {
  Button,
  Dialog,
  Icon,
  ScrollArea,
  TextField,
} from "./kit";
import {
  calendarBasis,
  cancelHolidayUpdate,
  createTaskFromQuickInput,
  detailPaneOpen,
  dropTaskOnCalendar,
  holidayByDate,
  holidayMeta,
  holidayUpdating,
  loadHolidays,
  newTaskOpen,
  newTaskPresetDue,
  patchTask,
  projects,
  selectTask,
  showToast,
  sidebarCollapsed,
  setCalendarBasis,
  taskContextMenu,
  todayZero,
  updateHolidays,
  visibleTasks,
} from "./store";
import type { HolidayInfo, Task } from "./types";
import {
  holidayAutoLabel,
  holidayFailureSuffix,
  holidayMetaLines,
} from "./holiday_settings";
import { DAY, formatDueTime, localDayZero, PRIORITY_LABEL } from "./format";
import { calendarWide, shortLayout, workspaceWidth } from "./layout";
import { daySubLabel, lunarYearLabel } from "./almanac";
import { parseSlotResizeDrag, parseTaskDrag } from "./drag";
import {
  assignLanes,
  DEFAULT_BLOCK_MINUTES,
  layoutTimeBlock,
  MAX_SLOT_MINUTES,
  MIN_SLOT_MINUTES,
  MINUTE_MS,
  snapMinutesFromOffset,
  taskTimeBlock,
  taskTimeBlockDayIndices,
  timeslotDropPatch,
  type TaskTimeBlock,
} from "./timeblock";

type CalendarSubMode = "month" | "week" | "year" | "agenda" | "timeline";
type TimelineSpan = 1 | 3 | 7 | 14;

const WEEKDAYS = ["一", "二", "三", "四", "五", "六", "日"];
const WEEKDAY_FULL = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const HOUR_PX = 48;
const HOURS = Array.from({ length: 24 }, (_, hour) => hour);
const SUB_MODES: { key: CalendarSubMode; label: string }[] = [
  { key: "month", label: "月" },
  { key: "week", label: "周" },
  { key: "year", label: "年" },
  { key: "agenda", label: "议程" },
  { key: "timeline", label: "时间轴" },
];
const TIMELINE_SPANS: { value: TimelineSpan; label: string }[] = [
  { value: 1, label: "日" },
  { value: 3, label: "三日" },
  { value: 7, label: "周" },
  { value: 14, label: "两周" },
];

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function ymd(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

function at18(dayMs: number): number {
  return new Date(dayMs).setHours(18, 0, 0, 0);
}

function startOfWeek(dayMs: number): number {
  const d = new Date(dayMs);
  const offset = (d.getDay() + 6) % 7;
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() - offset).getTime();
}

function taskBasisDate(task: Task, basis: "due" | "start"): number | null {
  const raw = basis === "start" ? task.start_date : task.due_date;
  return raw == null ? null : localDayZero(raw);
}

function monthCells(year: number, month: number): (Date | null)[] {
  const first = new Date(year, month, 1);
  const lead = (first.getDay() + 6) % 7;
  const cells: (Date | null)[] = [];
  for (let i = 0; i < lead; i += 1) cells.push(null);
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  for (let day = 1; day <= daysInMonth; day += 1) {
    cells.push(new Date(year, month, day));
  }
  while (cells.length % 7 !== 0) cells.push(null);
  while (cells.length < 42) cells.push(null);
  return cells;
}

function dateLabel(dayMs: number): string {
  const d = new Date(dayMs);
  return `${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAY_FULL[d.getDay()]}`;
}

function TaskChip(props: { task: Task; color: string; onPress: () => void }) {
  return (
    <View
      testID={`calendar-task-${props.task.id}`}
      role="button"
      accessibilityLabel={`任务 ${props.task.title}`}
      dragValue={{ kind: "task", id: props.task.id, from: "calendar" }}
      dragPreview={
        <View class="h-[24px] flex-row items-center gap-[4px] rounded-[8px] bg-card border border-border px-[6px] shadow-[0_8px_18px_rgba(17,17,20,0.18)]">
          <View
            class="w-[5px] h-[5px] rounded-full shrink-0"
            style={{ backgroundColor: props.color }}
          />
          <Text class="text-[12px] text-foreground">{props.task.title}</Text>
        </View>
      }
      class="h-[18px] w-full flex-row items-center gap-[4px] rounded-[6px] px-[4px] hover:bg-muted data-dragging:opacity-45"
      onPress={props.onPress}
    >
      <View
        class="w-[5px] h-[5px] rounded-full shrink-0"
        style={{ backgroundColor: props.color }}
      />
      <Text
        class={
          props.task.done !== 0
            ? "flex-1 min-w-0 text-[12px] leading-[16px] text-muted-foreground line-through line-clamp-1"
            : "flex-1 min-w-0 text-[12px] leading-[16px] text-foreground line-clamp-1"
        }
      >
        {props.task.title}
      </Text>
    </View>
  );
}

function DayCell(props: {
  date: Date;
  selected: boolean;
  tasks: Task[];
  holiday: HolidayInfo | null;
  projectColor: (task: Task) => string;
  onSelect: () => void;
  onOpenTask: (task: Task) => void;
  onShowAll: () => void;
  onCreate: () => void;
  onDropTask: (taskId: number, dayMs: number) => void;
}) {
  const today = () => localDayZero(Date.now()) === localDayZero(props.date.getTime());
  const sublabel = () => daySubLabel(props.date);
  const dayMs = () => localDayZero(props.date.getTime());
  return (
    <View
      testID={`calendar-day-${ymd(props.date)}`}
      role="button"
      accessibilityLabel={`${dateLabel(dayMs())}，${props.tasks.length} 项任务`}
      canDrop={(value) => parseTaskDrag(value)?.from === "calendar"}
      onDrop={(event) => {
        const payload = parseTaskDrag(event.value);
        if (payload == null) return;
        props.onDropTask(payload.id, dayMs());
      }}
      class={
        props.selected
          ? "flex-1 min-w-0 min-h-[86px] flex-col gap-[2px] p-[4px] rounded-[16px] border border-primary bg-accent/60 data-drag-over:border-primary data-drag-over:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
          : "flex-1 min-w-0 min-h-[86px] flex-col gap-[2px] p-[4px] rounded-[16px] border border-border bg-card hover:bg-muted/50 data-drag-over:border-primary data-drag-over:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      }
      onPress={props.onSelect}
      onContextMenu={() => {
        props.onSelect();
        props.onCreate();
      }}
    >
      <View class="flex-row items-center gap-[4px]">
        <View
          class={
            today()
              ? "w-[22px] h-[22px] items-center justify-center rounded-full bg-primary"
              : "w-[22px] h-[22px] items-center justify-center rounded-full"
          }
        >
          <Text
            class={
              today()
                ? "text-[12px] font-semibold text-primary-foreground"
                : "text-[12px] font-medium text-foreground"
            }
          >
            {props.date.getDate()}
          </Text>
        </View>
        <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground line-clamp-1">
          {props.holiday?.is_holiday ? props.holiday.name : sublabel()}
        </Text>
        <If when={props.holiday != null}>
          <Text
            class={
              props.holiday!.is_holiday
                ? "text-[12px] font-medium text-primary"
                : "text-[12px] font-medium text-destructive"
            }
          >
            {props.holiday!.is_holiday ? "休" : "班"}
          </Text>
        </If>
      </View>
      <View class="flex-1" />
      <Each of={props.tasks.slice(0, 2)} key={(task) => task.id}>
        {(task) => (
          <TaskChip
            task={task()}
            color={props.projectColor(task())}
            onPress={() => props.onOpenTask(task())}
          />
        )}
      </Each>
      <If when={props.tasks.length > 2}>
        <View
          role="button"
          accessibilityLabel={`查看 ${dateLabel(dayMs())} 全部 ${props.tasks.length} 项任务`}
          class="self-start rounded-[6px] px-[4px] hover:bg-accent active:bg-accent focus-visible:ring-2 focus-visible:ring-primary/50"
          onPress={() => {
            props.onSelect();
            props.onShowAll();
          }}
        >
          <Text class="text-[12px] text-muted-foreground">+{props.tasks.length - 2}</Text>
        </View>
      </If>
    </View>
  );
}

/** 日历五档整幅视图。 */
export function CalendarView() {
  const subMode = signal<CalendarSubMode>("month");
  const selectedDay = signal(localDayZero(Date.now()));
  const paneYear = signal(new Date().getFullYear());
  const paneMonth = signal(new Date().getMonth());
  const yearPaneYear = signal(new Date().getFullYear());
  const timelineSpan = signal<TimelineSpan>(7);
  const quickText = signal("");
  const overflowDay = signal<{ dayMs: number; tasks: Task[] } | null>(null);

  effect(() => {
    untracked(() => void loadHolidays());
  });

  const projectColorMap = computed(() => {
    const map = new Map<number, string>();
    for (const project of projects()) map.set(project.id, project.hex_color);
    return map;
  });

  const projectColor = (task: Task): string => {
    if (task.project_id == null) return token("muted-foreground");
    return projectColorMap().get(task.project_id) ?? token("muted-foreground");
  };

  const monthCellList = computed(() => monthCells(paneYear(), paneMonth()));

  const monthRowCount = computed(() => monthCellList().length / 7);

  const dayTasksMap = computed(() => {
    const map = new Map<number, Task[]>();
    const mode = calendarBasis();
    for (const task of visibleTasks()) {
      const day = taskBasisDate(task, mode);
      if (day == null) continue;
      const bucket = map.get(day) ?? [];
      bucket.push(task);
      map.set(day, bucket);
    }
    for (const bucket of map.values()) {
      bucket.sort((a, b) => {
        const ad = a.due_date ?? a.start_date ?? Number.MAX_SAFE_INTEGER;
        const bd = b.due_date ?? b.start_date ?? Number.MAX_SAFE_INTEGER;
        if (ad !== bd) return ad - bd;
        return b.priority - a.priority || a.position - b.position;
      });
    }
    return map;
  });

  const tasksOnDay = (dayMs: number): Task[] => dayTasksMap().get(localDayZero(dayMs)) ?? [];

  const monthTaskCount = computed(() => {
    const prefix = `${paneYear()}-${pad2(paneMonth() + 1)}`;
    let count = 0;
    for (const task of visibleTasks()) {
      const day = taskBasisDate(task, calendarBasis());
      if (day == null) continue;
      if (ymd(new Date(day)).startsWith(prefix)) count += 1;
    }
    return count;
  });

  const yearTasksByMonth = computed(() => {
    const counts = new Map<string, number>();
    const year = yearPaneYear();
    const mode = calendarBasis();
    for (const task of visibleTasks()) {
      const day = taskBasisDate(task, mode);
      if (day == null) continue;
      const d = new Date(day);
      if (d.getFullYear() !== year) continue;
      const key = ymd(d);
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return counts;
  });

  const shiftMonth = (delta: number) => {
    const d = new Date(paneYear(), paneMonth() + delta, 1);
    paneYear.set(d.getFullYear());
    paneMonth.set(d.getMonth());
  };
  const shiftSelected = (deltaDays: number) => {
    const next = selectedDay() + deltaDays * DAY;
    selectedDay.set(next);
    const d = new Date(next);
    paneYear.set(d.getFullYear());
    paneMonth.set(d.getMonth());
  };
  const goToday = () => {
    const now = localDayZero(Date.now());
    selectedDay.set(now);
    const d = new Date(now);
    paneYear.set(d.getFullYear());
    paneMonth.set(d.getMonth());
    yearPaneYear.set(d.getFullYear());
  };
  const selectDate = (date: Date) => {
    const dayMs = localDayZero(date.getTime());
    selectedDay.set(dayMs);
    paneYear.set(date.getFullYear());
    paneMonth.set(date.getMonth());
  };

  const todayCount = () => monthTaskCount();
  const compact = () => shortLayout(windowSize().height);
  const holidayTooltip = () => {
    const meta = holidayMeta();
    const lines = holidayMetaLines(meta);
    return `${lines.lastUpdate}（${holidayAutoLabel(meta?.auto_enabled !== false)}，也可手动更新）${holidayFailureSuffix(meta)}`;
  };
  const wide = () => {
    const width = windowSize().width;
    return calendarWide(
      workspaceWidth(width, width >= 840, width >= 1200, sidebarCollapsed(), detailPaneOpen()),
    );
  };

  return (
    <View class="flex-1 min-h-0 flex-col">
      <View class="w-full shrink-0 flex-row items-center flex-wrap gap-[6px] px-[16px] py-[8px]">
        <View class="flex-row items-center gap-[2px]">
          <Each of={SUB_MODES} key={(item) => item.key}>
            {(item) => (
              <Button
                size="sm"
                accessibilityLabel={`日历-${item().label}`}
                variant={subMode() === item().key ? "primary" : "default"}
                selected={subMode() === item().key}
                onPress={() => {
                  if (item().key === "year") yearPaneYear.set(paneYear());
                  subMode.set(item().key);
                }}
              >
                {item().label}
              </Button>
            )}
          </Each>
        </View>
        <View class="flex-1" />
        <If when={subMode() !== "year"}>
          <Button
            size="sm"
            onPress={() => {
              if (subMode() === "week") shiftSelected(-7);
              else if (subMode() === "timeline") shiftSelected(-timelineSpan());
              else shiftMonth(-1);
            }}
            accessibilityLabel="上一页"
          >
            上一页
          </Button>
          <Button size="sm" onPress={goToday}>
            今天
          </Button>
          <Button
            size="sm"
            onPress={() => {
              if (subMode() === "week") shiftSelected(7);
              else if (subMode() === "timeline") shiftSelected(timelineSpan());
              else shiftMonth(1);
            }}
            accessibilityLabel="下一页"
          >
            下一页
          </Button>
        </If>
        <If when={!compact() && (subMode() === "month" || subMode() === "week" || subMode() === "agenda")}>
          <Button
            size="sm"
            variant={calendarBasis() === "due" ? "primary" : "default"}
            onPress={() => setCalendarBasis("due")}
          >
            截止日期
          </Button>
          <Button
            size="sm"
            variant={calendarBasis() === "start" ? "primary" : "default"}
            onPress={() => setCalendarBasis("start")}
          >
            开始日期
          </Button>
        </If>
        <If when={!compact()}>
          <View tooltip={<Text class="text-[12px] text-foreground">{holidayTooltip()}</Text>}>
            <Button
              size="sm"
              disabled={holidayUpdating()}
              busy={holidayUpdating()}
              onPress={() => void updateHolidays()}
            >
              {holidayUpdating() ? "更新节假日…" : "更新节假日"}
            </Button>
          </View>
        </If>
        <If when={holidayUpdating()}>
          <Button size="sm" variant="destructive" onPress={() => void cancelHolidayUpdate()}>
            取消
          </Button>
        </If>
      </View>

      <If when={subMode() === "month"}>
        <View class="flex-1 min-h-0 flex-row gap-[12px] px-[16px] pb-[12px]">
          <View class="flex-1 min-w-0 flex-col gap-[6px]">
            <View class="flex-row items-center gap-[8px]">
              <Text class="text-[22px] font-semibold text-foreground">
                {paneYear()}年{paneMonth() + 1}月
              </Text>
              <Text class="text-[13px] text-muted-foreground">{todayCount()} 项</Text>
            </View>
            <View class="flex-row gap-[4px] px-[2px]">
              <Each of={WEEKDAYS} key={(label) => label}>
                {(label) => (
                  <Text class="flex-1 text-center text-[12px] font-medium text-muted-foreground">
                    {label()}
                  </Text>
                )}
              </Each>
            </View>
            <ScrollArea class="flex-1 min-h-0" testID="calendar-month-scroll">
              <View class="flex-col gap-[4px]">
                <Each
                  of={Array.from({ length: monthRowCount() }, (_, row) => row)}
                  key={(row) => row}
                >
                  {(row) => (
                    <View class="flex-row gap-[4px]">
                      <Each
                        of={monthCellList().slice(row() * 7, row() * 7 + 7)}
                        key={(date, index) => (date ? ymd(date) : `pad-${row()}-${index}`)}
                      >
                        {(date) => {
                          if (date() == null) return <View class="flex-1 min-w-0 min-h-[86px]" />;
                          const dayMs = localDayZero(date()!.getTime());
                          return (
                            <DayCell
                              date={date()!}
                              selected={selectedDay() === dayMs}
                              tasks={tasksOnDay(dayMs)}
                              holiday={holidayByDate().get(ymd(date()!)) ?? null}
                              projectColor={projectColor}
                              onSelect={() => selectDate(date()!)}
                              onOpenTask={(task) => void selectTask(task.id)}
                              onShowAll={() =>
                                overflowDay.set({ dayMs, tasks: tasksOnDay(dayMs) })
                              }
                              onDropTask={(taskId, targetDay) =>
                                void dropTaskOnCalendar(taskId, targetDay, calendarBasis())
                              }
                              onCreate={() => {
                                selectedDay.set(dayMs);
                                newTaskPresetDue.set(at18(dayMs));
                                newTaskOpen.set(true);
                              }}
                            />
                          );
                        }}
                      </Each>
                    </View>
                  )}
                </Each>
              </View>
            </ScrollArea>
          </View>
          <If when={wide()}>
            <DayAgendaPanel
              dayMs={selectedDay()}
              tasks={tasksOnDay(selectedDay())}
              quickText={quickText}
              projectColor={projectColor}
            />
          </If>
        </View>
      </If>

      <If when={subMode() === "week"}>
        <View class="flex-1 min-h-0 flex-row gap-[12px] px-[16px] pb-[12px]">
          <ScrollArea class="flex-1 min-h-0">
            <View class="flex-col gap-[8px]">
              <View class="flex-row gap-[4px]">
                <Each
                  of={Array.from({ length: 7 }, (_, i) => startOfWeek(selectedDay()) + i * DAY)}
                  key={(day) => day}
                >
                  {(day) => (
                    <DayCell
                      date={new Date(day())}
                      selected={selectedDay() === day()}
                      tasks={tasksOnDay(day())}
                      holiday={holidayByDate().get(ymd(new Date(day()))) ?? null}
                      projectColor={projectColor}
                      onSelect={() => selectedDay.set(day())}
                      onOpenTask={(task) => void selectTask(task.id)}
                      onShowAll={() =>
                        overflowDay.set({ dayMs: day(), tasks: tasksOnDay(day()) })
                      }
                      onDropTask={(taskId, targetDay) =>
                        void dropTaskOnCalendar(taskId, targetDay, calendarBasis())
                      }
                      onCreate={() => {
                        selectedDay.set(day());
                        newTaskPresetDue.set(at18(day()));
                        newTaskOpen.set(true);
                      }}
                    />
                  )}
                </Each>
              </View>
              <Text class="text-[13px] font-medium text-muted-foreground">
                {dateLabel(startOfWeek(selectedDay()))} – {dateLabel(startOfWeek(selectedDay()) + 6 * DAY)}
              </Text>
              <Each of={Array.from({ length: 7 }, (_, i) => startOfWeek(selectedDay()) + i * DAY)} key={(day) => `list-${day}`}>
                {(day) => (
                  <If when={tasksOnDay(day()).length > 0}>
                    <View class="flex-col gap-[2px] rounded-[16px] border border-border bg-card p-[8px]">
                      <Text class="text-[13px] font-semibold text-foreground">
                        {dateLabel(day())} · {tasksOnDay(day()).length} 项
                      </Text>
                      <View
                        class="min-h-0"
                        style={{ height: Math.min(tasksOnDay(day()).length, 8) * 28 }}
                      >
                        <List
                          testID={`week-day-list-${day()}`}
                          class="flex-1 min-h-0"
                          each={tasksOnDay(day())}
                          keyExtractor={(task) => String(task.id)}
                          estimatedItemSize={28}
                        >
                          {(task) => (
                            <View
                              class="h-[28px] flex-row items-center gap-[6px] px-[4px] rounded-[8px] hover:bg-muted"
                              onPress={() => void selectTask(task().id)}
                              onContextMenu={(event) =>
                                taskContextMenu.set({
                                  x: event.pagePosition.x,
                                  y: event.pagePosition.y,
                                  taskId: task().id,
                                })
                              }
                            >
                              <View
                                class="w-[6px] h-[6px] rounded-full"
                                style={{ backgroundColor: projectColor(task()) }}
                              />
                              <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                                {task().title}
                              </Text>
                              <Text class="text-[12px] text-muted-foreground">
                                {task().due_date != null ? formatDueTime(task().due_date) : ""}
                              </Text>
                            </View>
                          )}
                        </List>
                      </View>
                    </View>
                  </If>
                )}
              </Each>
            </View>
          </ScrollArea>
          <If when={wide()}>
            <DayAgendaPanel
              dayMs={selectedDay()}
              tasks={tasksOnDay(selectedDay())}
              quickText={quickText}
              projectColor={projectColor}
            />
          </If>
        </View>
      </If>

      <If when={subMode() === "year"}>
        <View class="flex-1 min-h-0 flex-col px-[16px] pb-[12px] gap-[8px]">
          <View class="flex-row items-center gap-[8px]">
            <Text
              class="text-[32px] font-bold text-foreground"
              role="button"
              accessibilityLabel="返回月视图"
              onPress={() => {
                paneYear.set(yearPaneYear());
                subMode.set("month");
              }}
            >
              {yearPaneYear()}
            </Text>
            <Text class="text-[13px] text-muted-foreground">{lunarYearLabel(yearPaneYear())}</Text>
            <View class="flex-1" />
            <Button size="sm" onPress={() => yearPaneYear.update((y) => y - 1)}>
              上一年
            </Button>
            <Button size="sm" onPress={() => yearPaneYear.set(new Date().getFullYear())}>
              今年
            </Button>
            <Button size="sm" onPress={() => yearPaneYear.update((y) => y + 1)}>
              下一年
            </Button>
          </View>
          <ScrollArea class="flex-1 min-h-0" testID="calendar-year-scroll">
            <View class="flex-row flex-wrap gap-[10px] pb-[12px]">
              <Each of={Array.from({ length: 12 }, (_, m) => m)} key={(month) => month}>
                {(month) => (
                  <MiniMonth
                    year={yearPaneYear()}
                    month={month()}
                    marked={yearTasksByMonth()}
                    onPickMonth={() => {
                      paneYear.set(yearPaneYear());
                      paneMonth.set(month());
                      subMode.set("month");
                    }}
                    onPickDay={(date) => {
                      selectDate(date);
                      subMode.set("month");
                    }}
                  />
                )}
              </Each>
            </View>
          </ScrollArea>
        </View>
      </If>

      <If when={subMode() === "agenda"}>
        <ScrollArea class="flex-1 min-h-0" testID="calendar-agenda-scroll">
          <View class="flex-col gap-[8px] px-[16px] pb-[16px] max-w-[860px]">
            <Text class="text-[22px] font-semibold text-foreground">
              {paneYear()}年{paneMonth() + 1}月 · 议程
            </Text>
            <AgendaDays
              year={paneYear()}
              month={paneMonth()}
              tasksByDay={dayTasksMap()}
              projectColor={projectColor}
            />
          </View>
        </ScrollArea>
      </If>

      <If when={subMode() === "timeline"}>
        <View class="flex-1 min-h-0 flex-col px-[16px] pb-[12px] gap-[6px]">
          <View class="flex-row items-center gap-[6px]">
            <Each of={TIMELINE_SPANS} key={(item) => item.value}>
              {(item) => (
                <Button
                  size="sm"
                  accessibilityLabel={`跨度-${item().label}`}
                  variant={timelineSpan() === item().value ? "primary" : "default"}
                  selected={timelineSpan() === item().value}
                  onPress={() => timelineSpan.set(item().value)}
                >
                  {item().label}
                </Button>
              )}
            </Each>
            <View class="flex-1" />
            <Text class="text-[12px] text-muted-foreground">
              {dateLabel(timelineSpan() === 7 ? startOfWeek(selectedDay()) : selectedDay())}
              {timelineSpan() > 1
                ? ` – ${dateLabel(
                    (timelineSpan() === 7 ? startOfWeek(selectedDay()) : selectedDay()) +
                      (timelineSpan() - 1) * DAY,
                  )}`
                : ""}
            </Text>
          </View>
          <TimelineGrid
            anchor={timelineSpan() === 7 ? startOfWeek(selectedDay()) : selectedDay()}
            span={timelineSpan()}
            projectColor={projectColor}
          />
        </View>
      </If>
      <Dialog
        open={overflowDay() != null}
        title={
          overflowDay() != null
            ? `${dateLabel(overflowDay()!.dayMs)} · ${overflowDay()!.tasks.length} 项`
            : ""
        }
        testID="calendar-day-overflow-dialog"
        cancelText="关闭"
        onOpenChange={(e) => {
          if (!e.open) overflowDay.set(null);
        }}
      >
        <If when={overflowDay() != null}>
          <ScrollArea class="max-h-[420px] w-full" testID="calendar-day-overflow-list">
            <View class="flex-col gap-[2px]">
              <Each of={overflowDay()!.tasks} key={(task) => task.id}>
                {(task) => (
                  <View
                    class="min-h-[32px] flex-row items-center gap-[6px] px-[6px] rounded-[10px] hover:bg-muted active:bg-accent"
                    role="button"
                    accessibilityLabel={task().title}
                    onPress={() => {
                      overflowDay.set(null);
                      void selectTask(task().id);
                    }}
                    onContextMenu={(event) =>
                      taskContextMenu.set({
                        x: event.pagePosition.x,
                        y: event.pagePosition.y,
                        taskId: task().id,
                      })
                    }
                  >
                    <View
                      class="w-[6px] h-[6px] rounded-full shrink-0"
                      style={{ backgroundColor: projectColor(task()) }}
                    />
                    <Text
                      class={
                        task().done !== 0
                          ? "flex-1 min-w-0 text-[13px] text-muted-foreground line-through line-clamp-1"
                          : "flex-1 min-w-0 text-[13px] text-foreground line-clamp-1"
                      }
                    >
                      {task().title}
                    </Text>
                    <If when={task().priority > 0}>
                      <Text class="text-[12px] text-muted-foreground">
                        {PRIORITY_LABEL[task().priority]}
                      </Text>
                    </If>
                  </View>
                )}
              </Each>
            </View>
          </ScrollArea>
        </If>
      </Dialog>
    </View>
  );
}

/** 选中日任务面板：列表 + 当日快速添加。 */
function DayAgendaPanel(props: {
  dayMs: number;
  tasks: Task[];
  quickText: ReturnType<typeof signal<string>>;
  projectColor: (task: Task) => string;
}) {
  return (
    <View class="w-[300px] shrink-0 flex-col gap-[8px] rounded-[22px] border border-border bg-card p-[12px]">
      <View class="flex-row items-center gap-[6px]">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">
          {dateLabel(props.dayMs)}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{props.tasks.length} 项</Text>
      </View>
      <TextField
        size="sm"
        placeholder="添加到这一天…（支持 NLP）"
        accessibilityLabel="日历快速添加"
        value={props.quickText()}
        onChange={(e) => props.quickText.set(e.value)}
        onSubmit={async (e) => {
          const text = e.value.trim();
          if (!text) return;
          props.quickText.set("");
          await createTaskFromQuickInput(text, { defaultDue: at18(props.dayMs) });
        }}
      />
      <If when={props.tasks.length === 0}>
        <View class="flex-1 min-h-0 py-[24px] items-center justify-center gap-[6px]">
          <Icon name="Calendar" size="lg" />
          <Text class="text-[13px] text-muted-foreground">这一天还没有任务</Text>
        </View>
      </If>
      <If when={props.tasks.length > 0}>
        <List
          testID="calendar-day-list"
          class="flex-1 min-h-0"
          each={props.tasks}
          keyExtractor={(task) => String(task.id)}
          estimatedItemSize={30}
        >
          {(task) => (
            <View
              class="min-h-[30px] flex-row items-center gap-[6px] px-[4px] rounded-[10px] hover:bg-muted active:bg-accent"
              onPress={() => void selectTask(task().id)}
              onContextMenu={(event) =>
                taskContextMenu.set({
                  x: event.pagePosition.x,
                  y: event.pagePosition.y,
                  taskId: task().id,
                })
              }
            >
              <View
                class="w-[6px] h-[6px] rounded-full"
                style={{ backgroundColor: props.projectColor(task()) }}
              />
              <Text
                class={
                  task().done !== 0
                    ? "flex-1 text-[13px] text-muted-foreground line-through line-clamp-1"
                    : "flex-1 text-[13px] text-foreground line-clamp-1"
                }
              >
                {task().title}
              </Text>
              <If when={task().priority > 0}>
                <Text class="text-[12px] text-muted-foreground">
                  {PRIORITY_LABEL[task().priority]}
                </Text>
              </If>
            </View>
          )}
        </List>
      </If>
    </View>
  );
}

function MiniMonth(props: {
  year: number;
  month: number;
  marked: Map<string, number>;
  onPickMonth: () => void;
  onPickDay: (date: Date) => void;
}) {
  const today = () => {
    const now = new Date();
    return now.getFullYear() === props.year && now.getMonth() === props.month
      ? now.getDate()
      : -1;
  };
  const cells = () => monthCells(props.year, props.month);
  return (
    <View class="w-[31%] min-w-[180px] flex-col gap-[4px] rounded-[18px] border border-border bg-card p-[8px]">
      <View class="flex-row items-center gap-[8px]">
        <View
          role="button"
          accessibilityLabel="月份标题"
          onPress={props.onPickMonth}
        >
          <Text class="text-[13px] font-semibold text-foreground">{props.month + 1} 月</Text>
        </View>
      </View>
      <View class="flex-row">
        <Each of={WEEKDAYS} key={(label) => label}>
          {(label) => (
            <Text class="flex-1 text-center text-[12px] text-muted-foreground">{label()}</Text>
          )}
        </Each>
      </View>
      <Each
        of={Array.from({ length: cells().length / 7 }, (_, row) => row)}
        key={(row) => row}
      >
        {(row) => (
          <View class="flex-row">
            <Each of={cells().slice(row() * 7, row() * 7 + 7)} key={(date, index) => (date ? ymd(date) : `mp-${row()}-${index}`)}>
              {(date) => (
                <View class="flex-1 h-[28px] items-center justify-center">
                  <If when={date() != null}>
                    <View
                      role="button"
                      accessibilityLabel={`${props.year}-${pad2(props.month + 1)}-${pad2(date()?.getDate() ?? 0)}`}
                      class="w-full h-[28px] items-center justify-center rounded-[8px] hover:bg-muted active:bg-accent focus-visible:ring-2 focus-visible:ring-primary/50"
                      onPress={() => {
                        if (date() != null) props.onPickDay(date()!);
                      }}
                    >
                      <Text
                        class={
                          date()!.getDate() === today()
                            ? "text-[12px] font-semibold text-primary"
                            : props.marked.has(ymd(date()!))
                              ? "text-[12px] font-medium text-foreground"
                              : "text-[12px] text-muted-foreground"
                        }
                      >
                        {date()!.getDate()}
                      </Text>
                    </View>
                  </If>
                </View>
              )}
            </Each>
          </View>
        )}
      </Each>
    </View>
  );
}

function AgendaDays(props: {
  year: number;
  month: number;
  tasksByDay: Map<number, Task[]>;
  projectColor: (task: Task) => string;
}) {
  const days = () => {
    const daysInMonth = new Date(props.year, props.month + 1, 0).getDate();
    const rows: { dayMs: number; tasks: Task[] }[] = [];
    for (let day = 1; day <= daysInMonth; day += 1) {
      const dayMs = localDayZero(new Date(props.year, props.month, day).getTime());
      const tasks = props.tasksByDay.get(dayMs) ?? [];
      if (tasks.length > 0) rows.push({ dayMs, tasks });
    }
    return rows;
  };
  return (
    <View class="flex-col gap-[8px]">
      <If when={days().length === 0}>
        <View class="py-[48px] items-center gap-[6px]">
          <Icon name="Calendar" size="lg" />
          <Text class="text-[15px] font-semibold text-foreground">本月没有安排任务</Text>
          <Text class="text-[13px] text-muted-foreground">切换月份，或回到月视图添加</Text>
        </View>
      </If>
      <Each of={days()} key={(row) => row.dayMs}>
        {(row) => (
          <View class="flex-col gap-[2px] rounded-[18px] border border-border bg-card p-[8px]">
            <Text class="text-[13px] font-semibold text-foreground">
              {dateLabel(row().dayMs)} · {row().tasks.length} 项
            </Text>
            <View
              class="min-h-0"
              style={{ height: Math.min(row().tasks.length, 8) * 28 }}
            >
              <List
                testID={`agenda-day-list-${row().dayMs}`}
                class="flex-1 min-h-0"
                each={row().tasks}
                keyExtractor={(task) => String(task.id)}
                estimatedItemSize={28}
              >
                {(task) => (
                  <View
                    class="h-[28px] flex-row items-center gap-[6px] px-[4px] rounded-[8px] hover:bg-muted"
                    onPress={() => void selectTask(task().id)}
                    onContextMenu={(event) =>
                      taskContextMenu.set({
                        x: event.pagePosition.x,
                        y: event.pagePosition.y,
                        taskId: task().id,
                      })
                    }
                  >
                    <View
                      class="w-[6px] h-[6px] rounded-full"
                      style={{ backgroundColor: props.projectColor(task()) }}
                    />
                    <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                      {task().title}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground">
                      {task().due_date != null ? formatDueTime(task().due_date) : ""}
                    </Text>
                  </View>
                )}
              </List>
            </View>
          </View>
        )}
      </Each>
    </View>
  );
}

function TimelineGrid(props: {
  anchor: number;
  span: number;
  projectColor: (task: Task) => string;
}) {
  const dragHint = signal<{ dayMs: number; startMs: number; durationMin: number; taskId: number } | null>(null);
  const now = signal(Date.now());
  // 时间轴单列块窗口化：首屏 40 块，按 40 递增展开（大库同一日排期数百条时避免一次挂满 DOM）。
  const TL_PAGE = 40;
  const timelineLimits = signal<Record<number, number>>({});
  const timelineLimit = (dayMs: number) => timelineLimits()[dayMs] ?? TL_PAGE;
  const showMoreTimeline = (dayMs: number) =>
    timelineLimits.set({ ...timelineLimits(), [dayMs]: timelineLimit(dayMs) + TL_PAGE });
  let scrollNode: ScrollRef | null = null;
  let lastScrollKey = "";

  effect(() => {
    const timer = setInterval(() => untracked(() => now.set(Date.now())), 60_000);
    return () => clearInterval(timer);
  });

  const columns = computed(() => {
    const anchor = localDayZero(props.anchor);
    const span = props.span;
    const buckets: TaskTimeBlock[][] = Array.from({ length: span }, () => []);
    for (const task of visibleTasks()) {
      const block = taskTimeBlock(task);
      if (block == null) continue;
      for (const idx of taskTimeBlockDayIndices(block, anchor, span)) {
        buckets[idx].push(block);
      }
    }
    return buckets.map((blocks, i) => {
      const dayMs = localDayZero(anchor + i * DAY);
      const layouts = blocks.map((b) => layoutTimeBlock(b, dayMs));
      const lanes = assignLanes(layouts);
      const laneCount = lanes.length > 0 ? Math.max(...lanes) + 1 : 1;
      return {
        dayMs,
        blocks: blocks.map((b, j) => ({
          block: b,
          layout: layouts[j],
          lane: lanes[j],
          laneCount,
        })),
      };
    });
  });

  const hasAnyBlock = computed(() => columns().some((col) => col.blocks.length > 0));
  const taskMap = computed(() => {
    const map = new Map<number, Task>();
    for (const row of visibleTasks()) map.set(row.id, row);
    return map;
  });
  const gridHeight = HOURS.length * HOUR_PX;
  const todayMs = () => localDayZero(now());

  const nowMinutes = () => {
    const d = new Date(now());
    return d.getHours() * 60 + d.getMinutes();
  };

  const scrollToInitial = () => {
    const anchor = props.anchor;
    const span = props.span;
    const key = `${anchor}:${span}`;
    if (lastScrollKey === key) return;
    lastScrollKey = key;
    const anchorZero = localDayZero(anchor);
    const todayZero = localDayZero(Date.now());
    const idx = Math.round((todayZero - anchorZero) / DAY);
    const d = new Date(now());
    const hour = idx >= 0 && idx < span ? Math.max(0, d.getHours() + d.getMinutes() / 60 - 1.5) : 7;
    if (scrollNode != null) {
      scrollNode.scrollTo({ y: Math.round(hour * HOUR_PX), animated: false });
    }
  };

  effect(() => {
    props.anchor;
    props.span;
    untracked(scrollToInitial);
  });

  const taskById = (id: number) => taskMap().get(id) ?? null;

  const dropStartMs = (dayMs: number, offsetY: number, durationMin: number): number => {
    const maxStart = Math.max(0, MAX_SLOT_MINUTES - durationMin);
    const minutes = snapMinutesFromOffset(offsetY, HOUR_PX, 0, maxStart);
    const d = new Date(dayMs);
    d.setHours(0, 0, 0, 0);
    return d.getTime() + minutes * MINUTE_MS;
  };

  const rescheduleFromDrop = async (taskId: number, dayMs: number, offsetY: number) => {
    const task = taskById(taskId);
    if (task == null) return;
    const block = taskTimeBlock(task);
    if (block == null) return;
    const startMs = dropStartMs(dayMs, offsetY, block.durationMin);
    const patch = timeslotDropPatch(task, { startMs, durationMin: block.durationMin });
    if (patch == null) return;
    await patchTask(taskId, patch as Record<string, unknown>);
    const d = new Date(startMs);
    showToast(
      `「${task.title.slice(0, 20)}」已改期至 ${d.getMonth() + 1}月${d.getDate()}日 ${pad2(d.getHours())}:${pad2(d.getMinutes())}`,
    );
  };

  const resizeFromDrop = async (taskId: number, dayMs: number, offsetY: number) => {
    const task = taskById(taskId);
    if (task == null) return;
    const block = taskTimeBlock(task);
    if (block == null) return;
    const endMinutes = snapMinutesFromOffset(offsetY, HOUR_PX, MIN_SLOT_MINUTES, MAX_SLOT_MINUTES);
    // 用「指针所在列日 0 点」算总时长：跨零点块在次日列拖底边时也得到正确总长。
    const durationMin = Math.min(
      MAX_SLOT_MINUTES,
      Math.max(MIN_SLOT_MINUTES, Math.round((dayMs - block.startMs) / MINUTE_MS) + endMinutes),
    );
    const patch = timeslotDropPatch(task, { startMs: block.startMs, durationMin });
    if (patch == null) return;
    await patchTask(taskId, patch as Record<string, unknown>);
    showToast(`「${task.title.slice(0, 20)}」时长已调整为 ${durationMin} 分钟`);
  };

  const acceptsDrag = (value: unknown) =>
    parseTaskDrag(value)?.from === "timeline" || parseSlotResizeDrag(value) != null;

  const hintFor = (
    dayMs: number,
    offsetY: number,
    value: unknown,
  ): { dayMs: number; startMs: number; durationMin: number; taskId: number } | null => {
    const resize = parseSlotResizeDrag(value);
    if (resize != null) {
      const task = taskById(resize.id);
      const block = task == null ? null : taskTimeBlock(task);
      if (block == null) return null;
      const endMinutes = snapMinutesFromOffset(offsetY, HOUR_PX, MIN_SLOT_MINUTES, MAX_SLOT_MINUTES);
      const startMinutes = Math.round((block.startMs - block.dayStartMs) / MINUTE_MS);
      const durationMin = Math.min(
        MAX_SLOT_MINUTES,
        Math.max(MIN_SLOT_MINUTES, endMinutes - startMinutes),
      );
      return { dayMs: block.dayStartMs, startMs: block.startMs, durationMin, taskId: resize.id };
    }
    const payload = parseTaskDrag(value);
    if (payload == null || payload.from !== "timeline") return null;
    const task = taskById(payload.id);
    const block = task == null ? null : taskTimeBlock(task);
    if (block == null) return null;
    return {
      dayMs,
      startMs: dropStartMs(dayMs, offsetY, block.durationMin),
      durationMin: block.durationMin,
      taskId: payload.id,
    };
  };

  const dropOnColumn = (dayMs: number, event: { value: unknown; y: number }) => {
    const resize = parseSlotResizeDrag(event.value);
    dragHint.set(null);
    if (resize != null) {
      void resizeFromDrop(resize.id, dayMs, event.y);
      return;
    }
    const payload = parseTaskDrag(event.value);
    if (payload != null && payload.from === "timeline") {
      void rescheduleFromDrop(payload.id, dayMs, event.y);
    }
  };

  return (
    <View class="flex-1 min-h-0 flex-col rounded-[22px] border border-border bg-card overflow-hidden">
      {/* 列头：44px 刻度占位 + N 天（今天主题色实心，对齐 Tauri 时间轴表头） */}
      <View class="flex-row shrink-0 border-b border-border">
        <View class="w-[44px] shrink-0" />
        <Each of={columns()} key={(col) => col.dayMs}>
          {(col) => (
            <View class="flex-1 min-w-0 flex-col items-center gap-[1px] py-[6px]">
              <View
                class={
                  col().dayMs === todayMs()
                    ? "w-[24px] h-[24px] items-center justify-center rounded-full bg-primary"
                    : "w-[24px] h-[24px] items-center justify-center rounded-full"
                }
              >
                <Text
                  class={
                    col().dayMs === todayMs()
                      ? "text-[12px] font-semibold text-primary-foreground"
                      : "text-[12px] font-medium text-muted-foreground"
                  }
                >
                  {new Date(col().dayMs).getDate()}
                </Text>
              </View>
              <If when={props.span > 1}>
                <Text class="text-[12px] text-muted-foreground">
                  周{WEEKDAYS[(new Date(col().dayMs).getDay() + 6) % 7]}
                </Text>
              </If>
            </View>
          )}
        </Each>
      </View>

      <If when={!hasAnyBlock()}>
        <View class="flex-1 items-center justify-center gap-[8px] p-[24px]">
          <Icon name="Calendar" size="lg" />
          <Text class="text-[15px] font-semibold text-foreground">
            {props.span === 1 ? "当天没有可排时段的任务" : "本周没有可排时段的任务"}
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            给任务设预计时长，并填写带时刻的开始或截止时间后在此显示
          </Text>
        </View>
      </If>

      <If when={hasAnyBlock()}>
        <Scroll
          ref={(node: ScrollRef) => {
            scrollNode = node;
            scrollToInitial();
          }}
          class="flex-1 min-h-0"
          testID="calendar-timeline-scroll"
        >
          <View class="flex-row" style={{ height: gridHeight }}>
            {/* 小时刻度列 */}
            <View class="w-[44px] shrink-0 relative">
              <Each of={HOURS} key={(hour) => hour}>
                {(hour) => (
                  <View
                    class="absolute right-[4px] items-end"
                    style={{ top: hour() * HOUR_PX - 6 }}
                  >
                    <Text class="text-[12px] text-muted-foreground">{pad2(hour())}:00</Text>
                  </View>
                )}
              </Each>
            </View>
            {/* N 天列：整列 24h 网格 + 绝对定位块；列体即拖拽落点 */}
            <Each of={columns()} key={(col) => col.dayMs}>
              {(col) => (
                <View
                  testID={`timeline-col-${ymd(new Date(col().dayMs))}`}
                  canDrop={acceptsDrag}
                  onDragOver={(event) => {
                    if (!acceptsDrag(event.value)) return;
                    dragHint.set(hintFor(col().dayMs, event.y, event.value));
                  }}
                  onDragLeave={(event) => {
                    if (!acceptsDrag(event.value)) return;
                    const hint = dragHint();
                    if (hint == null || hint.dayMs === col().dayMs) dragHint.set(null);
                  }}
                  onDrop={(event) => dropOnColumn(col().dayMs, event)}
                  class={
                    col().dayMs === todayMs()
                      ? "flex-1 min-w-0 relative border-l border-border bg-accent/30 data-drag-over:bg-accent/50"
                      : "flex-1 min-w-0 relative border-l border-border data-drag-over:bg-accent/40"
                  }
                  style={{ height: gridHeight }}
                >
                  {/* 24 小时横向网格线 */}
                  <Each of={HOURS} key={(hour) => hour}>
                    {(hour) => (
                      <View
                        class="absolute left-0 right-0 border-b border-border/50"
                        style={{ top: hour() * HOUR_PX + HOUR_PX - 1, height: 1 }}
                      />
                    )}
                  </Each>
                  {/* 今天当前时刻红线 */}
                  <If when={col().dayMs === todayMs()}>
                    <View
                      class="absolute left-0 right-0 bg-destructive"
                      style={{ top: (nowMinutes() / (24 * 60)) * gridHeight, height: 1, zIndex: 10 }}
                    />
                  </If>
                  {/* 拖拽落点预览（对齐 Tauri 拖拽态：吸附后的块轮廓） */}
                  <If when={dragHint() != null && dragHint()!.dayMs === col().dayMs}>
                    <View
                      class="absolute left-[3px] right-[3px] rounded-[8px] border border-primary bg-accent/60"
                      style={{
                        top: ((dragHint()!.startMs - col().dayMs) / DAY) * gridHeight,
                        height: Math.max(
                          18,
                          ((dragHint()!.durationMin * MINUTE_MS) / DAY) * gridHeight,
                        ),
                        zIndex: 15,
                      }}
                    />
                  </If>
                  <Each
                    of={col().blocks.slice(0, timelineLimit(col().dayMs))}
                    key={(item) => item.block.taskId}
                  >
                    {(item) => {
                      const task = () => taskById(item().block.taskId);
                      const color = () => (task() != null ? props.projectColor(task()!) : token("muted-foreground"));
                      const topPx = () => item().layout.topRatio * gridHeight;
                      const heightPx = () => Math.max(18, item().layout.heightRatio * gridHeight);
                      const laneWidth = () => 100 / item().laneCount;
                      return (
                        <View
                          testID={`timeline-task-${item().block.taskId}`}
                          accessibilityLabel={`时间轴任务 ${item().block.title}`}
                          role="button"
                          dragValue={{ kind: "task", id: item().block.taskId, from: "timeline" }}
                          dragPreview={
                            <View class="h-[24px] flex-row items-center gap-[4px] rounded-[8px] border border-border bg-card px-[6px] shadow-[0_8px_18px_rgba(17,17,20,0.18)]">
                              <View
                                class="w-[5px] h-[5px] rounded-full shrink-0"
                                style={{ backgroundColor: color() }}
                              />
                              <Text class="text-[12px] text-foreground">
                                {item().block.title}
                              </Text>
                            </View>
                          }
                          class={
                            item().block.done
                              ? "absolute overflow-hidden rounded-[8px] border-l-[3px] border px-[4px] py-[2px] hover:z-20 data-dragging:opacity-45"
                              : "absolute overflow-hidden rounded-[8px] border-l-[3px] border px-[4px] py-[2px] hover:z-20 data-dragging:opacity-45"
                          }
                          style={{
                            top: topPx(),
                            height: heightPx(),
                            left: `${item().lane * laneWidth() + 1}%`,
                            width: `${laneWidth() - 2}%`,
                            backgroundColor: `${color()}22`,
                            borderColor: color(),
                            borderLeftColor: color(),
                            zIndex: 5,
                          }}
                          onPress={() => {
                            if (task() != null) void selectTask(item().block.taskId);
                          }}
                          onContextMenu={(event) =>
                            taskContextMenu.set({
                              x: event.pagePosition.x,
                              y: event.pagePosition.y,
                              taskId: item().block.taskId,
                            })
                          }
                        >
                          <Text
                            class={
                              item().block.done
                                ? "text-[12px] leading-[16px] text-muted-foreground line-through line-clamp-1"
                                : "text-[12px] leading-[16px] font-medium text-foreground line-clamp-1"
                            }
                          >
                            {item().block.title}
                          </Text>
                          <Text class="text-[12px] leading-[14px] text-muted-foreground line-clamp-1">
                            {formatDueTime(item().block.startMs)} · {item().block.durationMin}m
                          </Text>
                          {/* 底边把手：拖拽改时长（15 分钟吸附，不跨日） */}
                          <View
                            testID={`timeline-resize-${item().block.taskId}`}
                            accessibilityLabel={`调整时长 ${item().block.title}`}
                            dragValue={{ kind: "slot-resize", id: item().block.taskId }}
                            class="absolute left-0 right-0 bottom-0 h-[6px]"
                            style={{ cursor: "ns-resize" }}
                          />
                        </View>
                      );
                    }}
                  </Each>
                  <If when={col().blocks.length > timelineLimit(col().dayMs)}>
                    <View
                      testID={`timeline-more-${ymd(new Date(col().dayMs))}`}
                      role="button"
                      accessibilityLabel={`显示更多时间轴任务 ${col().blocks.length - timelineLimit(col().dayMs)} 条`}
                      class="absolute top-[4px] right-[4px] z-30 h-[22px] flex-row items-center rounded-full border border-border bg-card px-[8px] hover:bg-muted active:bg-accent"
                      onPress={() => showMoreTimeline(col().dayMs)}
                    >
                      <Text class="text-[12px] text-foreground">
                        +{col().blocks.length - timelineLimit(col().dayMs)} 条
                      </Text>
                    </View>
                  </If>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
