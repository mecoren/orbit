// 分诊 / 周回顾 / 项目回顾中心 / 全局搜索 / 命令面板：与 Tauri 同名功能对齐的对话框与视图。
import { computed, effect, keymap, signal, Storage, Text, token, untracked, View, windowSize } from "nsh";
import {
  Button,
  Card,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  Icon,
  ProgressIndicator,
  ScrollArea,
  SmallTitle,
  Spinner,
  TextField,
  UiText,
} from "./kit";
import {
  appearanceMode,
  commandPaletteOpen,
  globalSearchOpen,
  loadReviewDue,
  markReviewed,
  newTaskOpen,
  openSettings,
  patchTask,
  projects,
  projectScopeMap,
  refresh,
  request,
  reviewDue,
  selectTask,
  selectView,
  setAppearance,
  setLayoutMode,
  setReviewInterval,
  showToast,
  snoozeReview,
  tasks,
  todayZero,
  triageOpen,
  view,
  weeklyReviewOpen,
  weeklyReviewProjectId,
  deleteTask,
  detailPaneOpen,
  labels,
  newProjectOpen,
  openSavedFilterEditor,
  searchQuery,
  setDensity,
  setShowDone,
  setSidebarCollapsed,
  setWindowPinned,
  showDone,
  sidebarCollapsed,
  density,
  windowPinned,
} from "./store";
import type { SettingsSectionKey } from "./store";
import type { Project, Task } from "./types";
import { planDayOpen } from "./dialogs";
import { DAY, formatDateTime, formatDue, PRIORITY_LABEL } from "./format";
import { OPEN_SETTINGS_SECTIONS } from "./shortcuts";

// ── 小工具 ────────────────────────────────────────────────────────────────

function at18(ms: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate(), 18, 0, 0, 0).getTime();
}

function nextMondayMs(today: number): number {
  const d = new Date(today);
  const delta = (8 - d.getDay()) % 7 || 7;
  return today + delta * DAY;
}

function projectTitle(projectId: number | null | undefined): string {
  if (projectId == null) return "收件箱";
  return projects().find((p) => p.id === projectId)?.title ?? "收件箱";
}

// ══════════════ 收件箱分诊 ══════════════

const TRIAGE_PRIORITY_CYCLE = [0, 3, 4];

function nextTriagePriority(current: number): number {
  const idx = TRIAGE_PRIORITY_CYCLE.indexOf(current);
  return TRIAGE_PRIORITY_CYCLE[(idx + 1) % TRIAGE_PRIORITY_CYCLE.length];
}

interface TriageHistoryEntry {
  taskId: number;
  queueIndex: number;
  kind: "move" | "schedule" | "edit";
  before: Partial<Task>;
  label: string;
}

export function TriageDialog() {
  const queue = signal<Task[]>([]);
  const index = signal(0);
  const moved = signal(0);
  const scheduled = signal(0);
  const skipped = signal(0);
  const deleted = signal(0);
  const history = signal<TriageHistoryEntry[]>([]);
  let seeded = false;
  /** 写请求在途时忽略后续按键，避免连按跳过任务或失败仍推进队列。 */
  let triageBusy = false;

  effect(() => {
    if (!triageOpen()) {
      seeded = false;
      return;
    }
    if (seeded) return;
    seeded = true;
    const snapshot = untracked(() =>
      tasks()
        .filter((t) => t.project_id == null && t.done === 0)
        .slice()
        .sort((a, b) => a.position - b.position || b.created_at - a.created_at || a.id - b.id),
    );
    untracked(() => {
      queue.set(snapshot);
      index.set(0);
      moved.set(0);
      scheduled.set(0);
      skipped.set(0);
      deleted.set(0);
      history.set([]);
    });
  });
  const current = () => queue()[index()] ?? null;
  const done = () => queue().length > 0 && index() >= queue().length;
  const activeProjects = () => projects().filter((p) => p.is_archived === 0);
  const drop = (task: Task, next: Partial<Task> = {}) => {
    queue.update((list) =>
      list.map((row) => (row.id === task.id ? { ...row, ...next } : row)),
    );
  };
  const advance = () => index.update((value) => value + 1);
  const pushHistory = (entry: TriageHistoryEntry) =>
    history.update((list) => [...list, entry]);

  /** 归入项目：归属动作（出队）。数字键 1-9 与鼠标下拉同路。 */
  const move = async (task: Task, projectId: number) => {
    if (triageBusy) return;
    triageBusy = true;
    try {
      const project = projects().find((p) => p.id === projectId);
      const before = { project_id: task.project_id ?? null };
      if (!(await patchTask(task.id, { project_id: projectId }))) return;
      pushHistory({
        taskId: task.id,
        queueIndex: index(),
        kind: "move",
        before,
        label: `已归入「${project?.title ?? "项目"}」`,
      });
      moved.update((v) => v + 1);
      advance();
    } finally {
      triageBusy = false;
    }
  };
  const schedule = async (task: Task, offset: 0 | 1) => {
    if (triageBusy) return;
    triageBusy = true;
    try {
      const before = { due_date: task.due_date ?? null };
      if (!(await patchTask(task.id, { due_date: at18(todayZero() + offset * DAY) }))) return;
      pushHistory({
        taskId: task.id,
        queueIndex: index(),
        kind: "schedule",
        before,
        label: offset === 0 ? "已排到今天" : "已排到明天",
      });
      scheduled.update((v) => v + 1);
      advance();
    } finally {
      triageBusy = false;
    }
  };
  const clearDate = async (task: Task) => {
    if (task.due_date == null || triageBusy) return;
    triageBusy = true;
    try {
      const before = { due_date: task.due_date };
      if (!(await patchTask(task.id, { due_date: null }))) return;
      pushHistory({
        taskId: task.id,
        queueIndex: index(),
        kind: "edit",
        before,
        label: "已清除日期",
      });
      drop(task, { due_date: null });
    } finally {
      triageBusy = false;
    }
  };
  const cyclePriority = async (task: Task) => {
    if (triageBusy) return;
    const next = nextTriagePriority(task.priority);
    if (next === task.priority) return;
    triageBusy = true;
    try {
      const before = { priority: task.priority };
      if (!(await patchTask(task.id, { priority: next }))) return;
      pushHistory({
        taskId: task.id,
        queueIndex: index(),
        kind: "edit",
        before,
        label: `优先级 → ${PRIORITY_LABEL[next] ?? "无"}`,
      });
      drop(task, { priority: next });
    } finally {
      triageBusy = false;
    }
  };
  const remove = async (task: Task) => {
    if (triageBusy) return;
    triageBusy = true;
    try {
      if (!(await deleteTask(task))) return;
      deleted.update((v) => v + 1);
      advance();
    } finally {
      triageBusy = false;
    }
  };
  const skip = () => {
    if (triageBusy || current() == null) return;
    skipped.update((v) => v + 1);
    advance();
  };
  /** Backspace：回滚最近一次字段动作；归属动作的撤销把卡片拉回队首。 */
  const undoLast = async () => {
    if (triageBusy) return;
    const list = history();
    const entry = list[list.length - 1];
    if (!entry) return;
    triageBusy = true;
    try {
      if (!(await patchTask(entry.taskId, entry.before as Record<string, unknown>))) return;
      history.set(list.slice(0, -1));
      if (entry.kind === "move") moved.update((v) => Math.max(0, v - 1));
      if (entry.kind === "schedule") scheduled.update((v) => Math.max(0, v - 1));
      if (entry.kind !== "edit") index.set(entry.queueIndex);
      queue.update((rows) =>
        rows.map((row) => (row.id === entry.taskId ? { ...row, ...entry.before } : row)),
      );
    } finally {
      triageBusy = false;
    }
  };

  // 键盘流（弹窗打开期间挂载；T 今天 / M 明天 / N 清日期 / P 优先级 /
  // D 删除 / S 或 Enter 跳过 / Backspace 撤销 / 1-9 归入第 N 个活动项目）。
  effect(() => {
    if (!triageOpen()) return;
    const offs: (() => void)[] = [];
    for (let slot = 0; slot < 9; slot += 1) {
      offs.push(
        keymap.bind(
          String(slot + 1),
          () => {
            const task = current();
            const project = activeProjects()[slot];
            if (task && project) void move(task, project.id);
          },
          { when: "notEditing" },
        ),
      );
    }
    const withCurrent = (action: (task: Task) => void | Promise<void>) => {
      const task = current();
      if (task) void action(task);
    };
    offs.push(
      keymap.bind("t", () => withCurrent((task) => schedule(task, 0)), { when: "notEditing" }),
      keymap.bind("m", () => withCurrent((task) => schedule(task, 1)), { when: "notEditing" }),
      keymap.bind("n", () => withCurrent((task) => clearDate(task)), { when: "notEditing" }),
      keymap.bind("p", () => withCurrent((task) => cyclePriority(task)), { when: "notEditing" }),
      keymap.bind("d", () => withCurrent((task) => remove(task)), { when: "notEditing" }),
      keymap.bind("s", () => skip(), { when: "notEditing" }),
      keymap.bind("enter", () => skip(), { when: "notEditing" }),
      keymap.bind("backspace", () => void undoLast(), { when: "notEditing" }),
    );
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <Dialog
      open={triageOpen()}
      title="收件箱分诊"
      summary="一次处理一件未分组任务：归入项目、排期或删除。"
      cancelText="关闭"
      onOpenChange={(e) => triageOpen.set(e.open)}
    >
      <If when={queue().length === 0}>
        <View class="py-[24px] items-center gap-[6px]">
          <Icon name="Email" size="lg" />
          <Text class="text-[15px] font-semibold text-foreground">收件箱已清空</Text>
          <Text class="text-[13px] text-muted-foreground">没有未分组的未完成任务</Text>
        </View>
      </If>
      <If when={done()}>
        <View class="py-[20px] items-center gap-[8px]">
          <Icon name="Check" size="lg" />
          <Text class="text-[15px] font-semibold text-foreground">分诊完成</Text>
          <Text class="text-[13px] text-muted-foreground">
            已分诊 {moved() + scheduled()} · 跳过 {skipped()}
            {deleted() > 0 ? ` · 删除 ${deleted()}` : ""}
          </Text>
          <Button size="sm" variant="primary" onPress={() => triageOpen.set(false)}>
            完成
          </Button>
        </View>
      </If>
      <If when={current()}>
        {(task) => (
          <View class="flex-col gap-[10px]">
            <View class="flex-row items-center gap-[8px]">
              <Text class="text-[12px] text-muted-foreground">
                {index() + 1} / {queue().length}
              </Text>
              <View class="flex-1">
                <ProgressIndicator variant="linear" value={(index() + 1) / Math.max(1, queue().length)} />
              </View>
            </View>
            <Card padded>
              <View class="flex-col gap-[6px]">
                <Text class="text-[17px] font-semibold text-foreground">{task().title}</Text>
                <View class="flex-row items-center flex-wrap gap-[8px]">
                  <Text class="text-[12px] text-muted-foreground">
                    截止：{task().due_date == null ? "无" : formatDue(task().due_date, todayZero())}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    优先级：{PRIORITY_LABEL[task().priority] ?? "无"}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    创建于 {formatDateTime(task().created_at)}
                  </Text>
                </View>
              </View>
            </Card>
            <Text class="text-[12px] text-muted-foreground">
              键盘：1-9 归入项目 · T 今天 · M 明天 · N 清日期 · P 优先级 · S/Enter 跳过 · D 删除 · Backspace 撤销
            </Text>
            <View class="flex-row flex-wrap items-center gap-[6px]">
              <DropdownMenu trigger={<Button size="sm" variant="primary">移动到项目</Button>}>
                <Each of={activeProjects()} key={(project) => project.id}>
                  {(project) => (
                    <DropdownMenuItem onSelect={() => void move(task(), project().id)}>
                      {`${activeProjects().findIndex((row) => row.id === project().id) + 1}. ${project().title}`}
                    </DropdownMenuItem>
                  )}
                </Each>
                <If when={activeProjects().length === 0}>
                  <DropdownMenuItem disabled>还没有项目</DropdownMenuItem>
                </If>
              </DropdownMenu>
              <Button size="sm" onPress={() => void schedule(task(), 0)}>
                今天
              </Button>
              <Button size="sm" onPress={() => void schedule(task(), 1)}>
                明天
              </Button>
              <Button size="sm" onPress={() => void clearDate(task())}>
                清日期
              </Button>
              <Button size="sm" onPress={() => void cyclePriority(task())}>
                优先级：{PRIORITY_LABEL[task().priority] ?? "无"}
              </Button>
              <Button size="sm" onPress={() => skip()}>
                跳过
              </Button>
              <Button
                size="sm"
                disabled={history().length === 0}
                onPress={() => void undoLast()}
              >
                撤销
              </Button>
              <Button size="sm" variant="destructive" onPress={() => void remove(task())}>
                删除
              </Button>
            </View>
          </View>
        )}
      </If>
    </Dialog>
  );
}

// ══════════════ 周回顾 ══════════════

type ReviewStep = "overdue" | "undated" | "stalled";
const REVIEW_STEPS: ReviewStep[] = ["overdue", "undated", "stalled"];
const REVIEW_STEP_META: Record<ReviewStep, { title: string; desc: string }> = {
  overdue: { title: "逾期任务", desc: "已过截止还没完成——顺延到今明两天，或逐条决定去留" },
  undated: { title: "无日期任务", desc: "没有截止日的任务容易被遗忘——给它们排个日期" },
  stalled: { title: "停滞任务", desc: "超过 7 天没动过的任务——碰一下表示仍在关注" },
};

interface ReviewBuckets {
  overdue: Task[];
  undated: Task[];
  stalled: Task[];
}

export function WeeklyReviewDialog() {
  const stepIdx = signal(0);
  const handled = signal<Set<number>>(new Set());
  const buckets = signal<ReviewBuckets>({ overdue: [], undated: [], stalled: [] });
  let seeded = false;

  effect(() => {
    if (!weeklyReviewOpen()) {
      seeded = false;
      return;
    }
    if (seeded) return;
    seeded = true;
    const now = Date.now();
    const cutoff = now - 7 * DAY;
    const today = untracked(() => todayZero());
    const projectId = untracked(() => weeklyReviewProjectId());
    const list = untracked(() => tasks()).filter((task) => {
      if (task.done !== 0) return false;
      if (projectId == null) return true;
      const scope = untracked(() => projectScopeMap()).get(projectId) ?? [projectId];
      return task.project_id != null && scope.includes(task.project_id);
    });
    untracked(() => {
      buckets.set({
        overdue: list.filter(
          (task) =>
            task.due_date != null &&
            new Date(task.due_date).setHours(0, 0, 0, 0) < today,
        ),
        undated: list.filter((task) => task.due_date == null),
        stalled: list.filter((task) => task.updated_at < cutoff),
      });
      stepIdx.set(0);
      handled.set(new Set());
    });
  });

  const step = (): ReviewStep => REVIEW_STEPS[stepIdx()] ?? "overdue";
  const meta = () => REVIEW_STEP_META[step()];
  const currentList = () => buckets()[step()].filter((task) => !handled().has(task.id));
  const mark = (ids: number[]) => {
    handled.update((prev) => {
      const next = new Set(prev);
      for (const id of ids) next.add(id);
      return next;
    });
  };
  const dueForPreset = (preset: "today" | "tomorrow" | "nextWeek") => {
    const today = todayZero();
    return preset === "today"
      ? at18(today)
      : preset === "tomorrow"
        ? at18(today + DAY)
        : at18(nextMondayMs(today));
  };
  const setDue = async (task: Task, preset: "today" | "tomorrow" | "nextWeek") => {
    await patchTask(task.id, { due_date: dueForPreset(preset) });
    mark([task.id]);
  };
  // 批量顺延：串行写完只 refresh 一次（避免 N 条任务触发 N 次全量快照与重排）。
  const setDueMany = async (items: Task[], preset: "today" | "tomorrow" | "nextWeek") => {
    if (items.length === 0) return;
    const due = dueForPreset(preset);
    try {
      for (const task of items) {
        await request("task.update", { id: task.id, input: { due_date: due } });
      }
      await refresh({ detail: false });
      mark(items.map((task) => task.id));
    } catch (err) {
      showToast(`批量顺延失败：${err instanceof Error ? err.message : String(err)}`);
      await refresh();
    }
  };
  const wake = async (task: Task) => {
    await patchTask(task.id, {});
    mark([task.id]);
  };
  const nextStep = () => {
    if (stepIdx() < REVIEW_STEPS.length - 1) {
      stepIdx.update((v) => v + 1);
      return;
    }
    const projectId = weeklyReviewProjectId();
    weeklyReviewOpen.set(false);
    showToast(
      `${projectId == null ? "周回顾" : `${projectTitle(projectId)}回顾`}完成：已处理 ${handled().size} 项`,
    );
    if (projectId != null) void markReviewed(projectId);
  };

  return (
    <Dialog
      open={weeklyReviewOpen()}
      title={`${weeklyReviewProjectId() == null ? "周回顾" : `${projectTitle(weeklyReviewProjectId())}回顾`} · ${meta().title}`}
      summary={meta().desc}
      cancelText="退出"
      onOpenChange={(e) => weeklyReviewOpen.set(e.open)}
    >
      <View class="flex-col gap-[8px]">
        <View class="flex-row items-center gap-[6px]">
          <Each of={REVIEW_STEPS} key={(item) => item}>
            {(item) => (
              <Button
                size="xs"
                variant={step() === item() ? "primary" : "default"}
                selected={step() === item()}
                onPress={() => stepIdx.set(REVIEW_STEPS.indexOf(item()))}
              >
                {REVIEW_STEP_META[item()].title}
              </Button>
            )}
          </Each>
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">
            待处理 {currentList().length} 项
          </Text>
        </View>

        <If when={currentList().length === 0}>
          <View class="py-[20px] items-center gap-[6px]">
            <Icon name="Check" size="lg" />
            <Text class="text-[13px] text-muted-foreground">这一步已清空</Text>
          </View>
        </If>

        <If when={currentList().length > 0}>
          <ScrollArea class="max-h-[280px] w-full">
            <View class="flex-col gap-[6px]">
              <If when={step() === "overdue"}>
                <View class="flex-row gap-[6px]">
                  <Button
                    size="xs"
                    onPress={() => {
                      void setDueMany(currentList().slice(), "today");
                    }}
                  >
                    全部顺延到今天
                  </Button>
                  <Button
                    size="xs"
                    onPress={() => {
                      void setDueMany(currentList().slice(), "tomorrow");
                    }}
                  >
                    全部顺延到明天
                  </Button>
                </View>
              </If>
              <Each of={currentList()} key={(task) => task.id}>
                {(task) => (
                  <View class="flex-row items-center gap-[6px] p-[8px] rounded-[14px] bg-muted">
                    <View class="flex-1 min-w-0 flex-col">
                      <Text class="text-[13px] text-foreground line-clamp-1">{task().title}</Text>
                      <Text class="text-[12px] text-muted-foreground">
                        {task().due_date != null
                          ? `截止 ${formatDue(task().due_date, todayZero())}`
                          : "无截止日期"}
                      </Text>
                    </View>
                    <If when={step() === "stalled"}>
                      <Button size="xs" variant="primary" onPress={() => void wake(task())}>
                        动一动
                      </Button>
                    </If>
                    <If when={step() !== "stalled"}>
                      <Button size="xs" onPress={() => void setDue(task(), "today")}>
                        今天
                      </Button>
                      <Button size="xs" onPress={() => void setDue(task(), "tomorrow")}>
                        明天
                      </Button>
                      <Button size="xs" onPress={() => void setDue(task(), "nextWeek")}>
                        下周
                      </Button>
                    </If>
                    <Button size="xs" onPress={() => mark([task().id])}>
                      跳过
                    </Button>
                  </View>
                )}
              </Each>
            </View>
          </ScrollArea>
        </If>

        <View class="flex-row items-center justify-end gap-[8px]">
          <Button size="sm" variant="primary" onPress={nextStep}>
            {stepIdx() < REVIEW_STEPS.length - 1 ? "下一步" : "完成回顾"}
          </Button>
        </View>
      </View>
    </Dialog>
  );
}

// ══════════════ 项目回顾中心 ══════════════

function reviewIntervalLabel(days: number | null | undefined): string {
  if (days == null || days <= 0) return "关闭";
  if (days === 1) return "每天";
  if (days === 7) return "每周";
  if (days === 14) return "每两周";
  if (days === 30) return "每月";
  return `每 ${days} 天`;
}

function overdueLabel(days: number): string {
  if (days <= 0) return "今天到期";
  return `已逾期 ${days} 天`;
}

/** 项目回顾中心（主内容视图，侧栏「项目回顾」入口）。 */
export function ReviewCenterView() {
  effect(() => {
    if (view() !== "review") return;
    untracked(() => void loadReviewDue());
  });
  return (
    <View class="flex-1 min-h-0 flex-col px-[16px] py-[12px]">
      <View class="flex-row items-center gap-[8px] pb-[8px]">
        <Text class="flex-1 text-[17px] font-semibold text-foreground">项目回顾</Text>
        <Button size="sm" onPress={() => void loadReviewDue()}>
          刷新
        </Button>
        <Button
          size="sm"
          variant="primary"
          onPress={() => {
            weeklyReviewProjectId.set(null);
            weeklyReviewOpen.set(true);
          }}
        >
          开始周回顾
        </Button>
      </View>
      <If when={reviewDue().length === 0}>
        <View class="flex-1 items-center justify-center gap-[6px]">
          <Icon name="Review" size="lg" />
          <Text class="text-[17px] font-semibold text-foreground">没有到期的项目回顾</Text>
          <Text class="text-[13px] text-muted-foreground">
            在项目编辑里开启回顾周期后，到期项目会出现在这里
          </Text>
        </View>
      </If>
      <If when={reviewDue().length > 0}>
        <ScrollArea class="flex-1 min-h-0" testID="review-center-list">
          <View class="flex-col gap-[8px] pb-[12px]">
            <Each of={reviewDue()} key={(row) => row.project.id}>
              {(row) => (
                <Card padded>
                  <View class="flex-col gap-[8px]">
                    <View class="flex-row items-center gap-[8px]">
                      <View
                        class="w-[10px] h-[10px] rounded-full"
                        style={{ backgroundColor: row().project.hex_color }}
                      />
                      <Text class="flex-1 text-[15px] font-semibold text-foreground">
                        {row().project.title}
                      </Text>
                      <Text class="text-[12px] text-destructive">
                        {overdueLabel(row().overdue_days)}
                      </Text>
                    </View>
                    <View class="flex-row items-center flex-wrap gap-[10px]">
                      <Text class="text-[12px] text-muted-foreground">
                        待处理 {row().open_task_count} 件
                      </Text>
                      <Text class="text-[12px] text-muted-foreground">
                        周期 {reviewIntervalLabel(row().project.review_interval_days)}
                      </Text>
                      <Text class="text-[12px] text-muted-foreground">
                        上次回顾{" "}
                        {row().project.review_last_at != null
                          ? formatDateTime(row().project.review_last_at!)
                          : "从未"}
                      </Text>
                    </View>
                    <View class="flex-row items-center flex-wrap gap-[6px]">
                      <Button
                        size="sm"
                        variant="primary"
                        onPress={() => {
                          weeklyReviewProjectId.set(row().project.id);
                          weeklyReviewOpen.set(true);
                        }}
                      >
                        开始回顾
                      </Button>
                      <Button size="sm" onPress={() => void markReviewed(row().project.id)}>
                        已回顾
                      </Button>
                      <Button size="sm" onPress={() => void snoozeReview(row().project.id, 7)}>
                        稍后一周
                      </Button>
                      <DropdownMenu
                        trigger={
                          <Button size="sm">
                            周期：{reviewIntervalLabel(row().project.review_interval_days)}
                          </Button>
                        }
                      >
                        <Each of={[1, 7, 14, 30]} key={(days) => days}>
                          {(days) => (
                            <DropdownMenuItem
                              checked={row().project.review_interval_days === days()}
                              onSelect={() => void setReviewInterval(row().project.id, days() ?? 7)}
                            >
                              {reviewIntervalLabel(days())}
                            </DropdownMenuItem>
                          )}
                        </Each>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem onSelect={() => void setReviewInterval(row().project.id, null)}>
                          关闭回顾
                        </DropdownMenuItem>
                      </DropdownMenu>
                      <Button size="sm" onPress={() => selectView("project", row().project.id)}>
                        打开项目
                      </Button>
                    </View>
                  </View>
                </Card>
              )}
            </Each>
          </View>
        </ScrollArea>
      </If>
    </View>
  );
}

// ══════════════ 全局搜索（Ctrl+K）══════════════

interface CommentHit {
  comment_id: number;
  task_id: number;
  task_title: string;
  content: string;
  created_at: number;
}

interface GlobalSearchResult {
  tasks: Task[];
  projects: Project[];
  comments: CommentHit[];
}

type SearchFilterKey = "all" | "task" | "project" | "comment" | "label";

const SEARCH_FILTERS: { key: SearchFilterKey; label: string }[] = [
  { key: "all", label: "全部" },
  { key: "task", label: "任务" },
  { key: "project", label: "项目" },
  { key: "comment", label: "评论" },
  { key: "label", label: "标签" },
];

function groupLabel(kind: string): string {
  if (kind === "project") return "项目";
  if (kind === "comment") return "评论";
  if (kind === "label") return "标签";
  return "任务";
}

const recentSearches = signal<string[]>([]);
const recentCommandIds = signal<string[]>([]);
let historyLoaded = false;

function ensureHistoryLoaded() {
  if (historyLoaded) return;
  historyLoaded = true;
  try {
    void Storage.getItem("orbit_recent_searches").then((raw) => {
      if (raw == null || raw === "") return;
      try {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          recentSearches.set(parsed.filter((item) => typeof item === "string").slice(0, 8));
        }
      } catch {
        // 损坏历史忽略
      }
    });
    void Storage.getItem("orbit_recent_commands").then((raw) => {
      if (raw == null || raw === "") return;
      try {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          recentCommandIds.set(parsed.filter((item) => typeof item === "string").slice(0, 5));
        }
      } catch {
        // 损坏历史忽略
      }
    });
  } catch {
    // 无存储环境（无头测试壳）
  }
}

function rememberSearchTerm(term: string) {
  const trimmed = term.trim();
  if (trimmed === "") return;
  const next = [trimmed, ...recentSearches().filter((item) => item !== trimmed)].slice(0, 8);
  recentSearches.set(next);
  try {
    void Storage.setItem("orbit_recent_searches", JSON.stringify(next));
  } catch {
    // 忽略
  }
}

function clearSearchHistory() {
  recentSearches.set([]);
  try {
    void Storage.setItem("orbit_recent_searches", "[]");
  } catch {
    // 忽略
  }
}

function rememberCommandId(id: string) {
  const next = [id, ...recentCommandIds().filter((item) => item !== id)].slice(0, 5);
  recentCommandIds.set(next);
  try {
    void Storage.setItem("orbit_recent_commands", JSON.stringify(next));
  } catch {
    // 忽略
  }
}

interface FuzzyResult {
  score: number;
  ranges: [number, number][];
}

function matchSubsequence(needle: string, text: string): FuzzyResult | null {
  const needleChars = Array.from(needle.toLowerCase());
  const chars = Array.from(text);
  if (needleChars.length === 0) return { score: 0, ranges: [] };
  const lowers = chars.map((char) => char.toLowerCase());
  let cursor = 0;
  let score = 0;
  let previous = -2;
  const positions: number[] = [];
  for (let ni = 0; ni < needleChars.length; ni += 1) {
    const target = needleChars[ni];
    let found = -1;
    while (cursor < lowers.length) {
      if (lowers[cursor] === target) {
        found = cursor;
        cursor += 1;
        break;
      }
      cursor += 1;
    }
    if (found < 0) return null;
    positions.push(found);
    if (found === previous + 1) score += 40;
    if (found === 0 || [" ", "-", "_", "/"].includes(lowers[found - 1] ?? "")) score += 24;
    previous = found;
  }
  if (positions[0] === 0) score += 30;
  const span = positions[positions.length - 1] - positions[0] + 1;
  score -= Math.min(20, Math.max(0, span - positions.length)) * 2;
  const ranges: [number, number][] = [];
  for (const pos of positions) {
    const last = ranges[ranges.length - 1];
    if (last != null && last[1] === pos) last[1] = pos + 1;
    else ranges.push([pos, pos + 1]);
  }
  return { score, ranges };
}

function fuzzyMatch(query: string, label: string, keywords: string): FuzzyResult | null {
  const needle = query.trim();
  if (needle === "") return { score: 0, ranges: [] };
  const labelMatch = matchSubsequence(needle, label);
  if (labelMatch != null) return { score: 1000 + labelMatch.score, ranges: labelMatch.ranges };
  const keywordMatch = matchSubsequence(needle, keywords);
  if (keywordMatch != null) return { score: 400 + keywordMatch.score, ranges: [] };
  return null;
}

function highlightSegments(
  text: string,
  query: string,
  _active: boolean,
): { text: string; hit: boolean }[] {
  const chars = Array.from(text);
  const trimmed = query.trim();
  if (trimmed === "") return [{ text, hit: false }];
  let ranges = matchSubsequence(trimmed, text)?.ranges ?? [];
  if (ranges.length === 0) {
    const lowers = chars.map((char) => char.toLowerCase());
    const needleChars = Array.from(trimmed.toLowerCase());
    outer: for (let i = 0; i <= lowers.length - needleChars.length; i += 1) {
      for (let j = 0; j < needleChars.length; j += 1) {
        if (lowers[i + j] !== needleChars[j]) continue outer;
      }
      ranges = [[i, i + needleChars.length]];
      break;
    }
  }
  if (ranges.length === 0) return [{ text, hit: false }];
  const hitSet = new Set<number>();
  for (const [start, end] of ranges) {
    for (let i = start; i < end; i += 1) hitSet.add(i);
  }
  const segments: { text: string; hit: boolean }[] = [];
  let current = "";
  let currentHit = hitSet.has(0);
  for (let i = 0; i < chars.length; i += 1) {
    const hit = hitSet.has(i);
    if (hit !== currentHit && current !== "") {
      segments.push({ text: current, hit: currentHit });
      current = "";
    }
    currentHit = hit;
    current += chars[i];
  }
  if (current !== "") segments.push({ text: current, hit: currentHit });
  return segments;
}

export function GlobalSearchDialog() {
  const keyword = signal("");
  const results = signal<GlobalSearchResult | null>(null);
  const loading = signal(false);
  const error = signal("");
  const active = signal(0);
  const filter = signal<SearchFilterKey>("all");
  let searchSeq = 0;
  ensureHistoryLoaded();

  type Hit =
    | { kind: "task"; id: number; key: string; title: string; subtitle?: string }
    | { kind: "project"; id: number; key: string; title: string; subtitle?: string }
    | { kind: "comment"; taskId: number; key: string; title: string; subtitle?: string }
    | { kind: "label"; id: number; key: string; title: string; subtitle?: string };

  const allHits = computed<Hit[]>(() => {
    const r = results();
    if (r == null) return [];
    const q = keyword().trim().toLowerCase();
    const out: Hit[] = [];
    for (const task of r.tasks) {
      out.push({
        kind: "task",
        id: task.id,
        key: `t:${task.id}`,
        title: task.title,
        subtitle: projectTitle(task.project_id),
      });
    }
    for (const project of r.projects) {
      out.push({ kind: "project", id: project.id, key: `p:${project.id}`, title: project.title });
    }
    for (const comment of r.comments) {
      out.push({
        kind: "comment",
        taskId: comment.task_id,
        key: `c:${comment.comment_id}`,
        title: comment.task_title,
        subtitle: comment.content,
      });
    }
    if (q !== "") {
      for (const label of labels()
        .filter((item) => item.title.toLowerCase().includes(q))
        .slice(0, 6)) {
        out.push({ kind: "label", id: label.id, key: `l:${label.id}`, title: label.title });
      }
    }
    return out;
  });
  const filterCount = (key: SearchFilterKey) => {
    if (key === "all") return allHits().length;
    return allHits().filter((hit) => hit.kind === key).length;
  };
  const visibleHits = computed<Hit[]>(() => {
    const key = filter();
    if (key === "all") return allHits();
    return allHits().filter((hit) => hit.kind === key);
  });
  const history = () => recentSearches();

  const close = () => {
    globalSearchOpen.set(false);
    keyword.set("");
    results.set(null);
    error.set("");
    filter.set("all");
  };
  const openTask = (id: number) => {
    close();
    selectView("all");
    void selectTask(id);
  };
  const openProject = (id: number) => {
    close();
    selectView("project", id);
  };
  const openLabel = (id: number) => {
    close();
    selectView("label", null, id);
  };
  const remember = (term: string) => {
    rememberSearchTerm(term);
  };
  const activateHit = (hit: Hit | undefined) => {
    if (hit == null) return;
    remember(keyword());
    if (hit.kind === "project") openProject(hit.id);
    else if (hit.kind === "task") openTask(hit.id);
    else if (hit.kind === "comment") openTask(hit.taskId);
    else openLabel(hit.id);
  };
  const runActive = () => {
    if (keyword().trim() === "") {
      const term = history()[Math.min(active(), history().length - 1)];
      if (term != null) keyword.set(term);
      return;
    }
    activateHit(visibleHits()[active()]);
  };
  const moveActive = (delta: number) => {
    const len = keyword().trim() === "" ? history().length : visibleHits().length;
    if (len === 0) return;
    active.update((index) => Math.min(len - 1, Math.max(0, index + delta)));
  };
  const showAllInList = () => {
    const term = keyword().trim();
    if (term === "") return;
    remember(term);
    close();
    selectView("all");
    searchQuery.set(term);
  };

  effect(() => {
    if (!globalSearchOpen()) return;
    const seq = ++searchSeq;
    const query = keyword().trim();
    if (query === "") {
      untracked(() => {
        results.set(null);
        loading.set(false);
        error.set("");
      });
      return;
    }
    const timer = setTimeout(async () => {
      if (seq !== searchSeq) return;
      loading.set(true);
      error.set("");
      try {
        const hit = await request<GlobalSearchResult>("search", {
          keyword: query,
          limit: 30,
        });
        if (seq !== searchSeq) return;
        results.set(hit);
      } catch (err) {
        if (seq === searchSeq) {
          error.set(err instanceof Error ? err.message : String(err));
        }
      } finally {
        if (seq === searchSeq) loading.set(false);
      }
    }, 250);
    return () => {
      clearTimeout(timer);
      if (searchSeq === seq) searchSeq += 1;
    };
  });

  effect(() => {
    keyword();
    filter();
    results();
    untracked(() => active.set(0));
  });

  effect(() => {
    if (!globalSearchOpen()) return;
    const offs = [
      keymap.bind("escape", () => close(), { when: "always", overFocused: true }),
      keymap.bind("arrowdown", () => moveActive(1), { when: "always", overFocused: true }),
      keymap.bind("arrowup", () => moveActive(-1), { when: "always", overFocused: true }),
      keymap.bind("mod+enter", () => showAllInList(), { when: "always", overFocused: true }),
      keymap.bind("mod+1", () => filter.set("all"), { when: "always", overFocused: true }),
      keymap.bind("mod+2", () => filter.set("task"), { when: "always", overFocused: true }),
      keymap.bind("mod+3", () => filter.set("project"), { when: "always", overFocused: true }),
      keymap.bind("mod+4", () => filter.set("comment"), { when: "always", overFocused: true }),
      keymap.bind("mod+5", () => filter.set("label"), { when: "always", overFocused: true }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <If when={globalSearchOpen()}>
      <View class="absolute inset-0" style={{ zIndex: 95 }}>
        <View
          class="absolute inset-0"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.32)" }}
          onPress={close}
        />
        <View
          class="absolute flex-col rounded-[8px] border border-border overflow-hidden shadow-[0_18px_40px_rgba(17,17,20,0.18)]"
          style={{
            backgroundColor: token("menu-background"),
            left: Math.max(8, Math.round((windowSize().width - 560) / 2)),
            top: 84,
            width: Math.min(560, windowSize().width - 16),
          }}
        >
          <View class="h-[44px] flex-row items-center gap-[8px] px-[16px] border-b border-border">
            <Icon name="Search" size="md" color={token("muted-foreground")} />
            <TextField
              class="flex-1 min-w-0"
              size="bare"
              placeholder="搜索任务 / 项目 / 评论 / 标签…"
              accessibilityLabel="全局搜索关键词"
              autoFocus
              value={keyword()}
              onChange={(e) => keyword.set(e.value)}
              onSubmit={() => runActive()}
            />
            <View class="h-[20px] px-[6px] rounded-[4px] border border-border items-center justify-center">
              <Text class="text-[11px] text-muted-foreground">Esc</Text>
            </View>
          </View>

          <If when={keyword().trim() === ""}>
            <If when={history().length === 0}>
              <View class="py-[48px] items-center gap-[6px]">
                <Icon name="Search" size="xl" color={token("muted-foreground")} />
                <Text class="text-[15px] font-medium text-muted-foreground">
                  输入关键词开始搜索
                </Text>
                <Text class="text-[12px] text-muted-foreground">支持任务 / 项目 / 评论 / 标签</Text>
              </View>
            </If>
            <If when={history().length > 0}>
              <View class="flex-col">
                <View class="h-[30px] flex-row items-center justify-between px-[16px]">
                  <Text class="text-[11px] font-semibold text-muted-foreground">最近搜索</Text>
                  <View
                    class="px-[6px] py-[2px] rounded-[4px] hover:bg-muted"
                    role="button"
                    accessibilityLabel="清空搜索历史"
                    onPress={() => clearSearchHistory()}
                  >
                    <Text class="text-[11px] text-muted-foreground">清空</Text>
                  </View>
                </View>
                <ScrollArea class="max-h-[360px] w-full">
                  <View class="flex-col">
                    <Each of={history()} key={(term) => term}>
                      {(term) => (
                        <View
                          class={
                            active() === history().indexOf(term())
                              ? "relative h-[40px] flex-row items-center gap-[8px] px-[16px] bg-accent"
                              : "relative h-[40px] flex-row items-center gap-[8px] px-[16px] hover:bg-muted"
                          }
                          role="button"
                          accessibilityLabel={`最近搜索 ${term()}`}
                          onPress={() => {
                            keyword.set(term());
                          }}
                        >
                          <Icon name="Schedule" size="sm" color={token("muted-foreground")} />
                          <Text class="flex-1 text-[14px] text-foreground line-clamp-1">
                            {term()}
                          </Text>
                        </View>
                      )}
                    </Each>
                  </View>
                </ScrollArea>
              </View>
            </If>
          </If>

          <If when={keyword().trim() !== ""}>
            <View class="h-[1px] w-full bg-border" />
            <View class="flex-row items-center gap-[4px] px-[16px] py-[6px] border-b border-border">
              <Each of={SEARCH_FILTERS} key={(item) => item.key}>
                {(item) => (
                  <View
                    class={
                      filter() === item().key
                        ? "h-[22px] px-[8px] rounded-[4px] bg-accent items-center justify-center"
                        : "h-[22px] px-[8px] rounded-[4px] items-center justify-center hover:bg-muted"
                    }
                    role="button"
                    accessibilityLabel={`${item().label}（${filterCount(item().key)} 条）`}
                    onPress={() => filter.set(item().key)}
                  >
                    <Text
                      class={
                        filter() === item().key
                          ? "text-[11px] font-semibold text-primary"
                          : "text-[11px] text-muted-foreground"
                      }
                    >
                      {item().label}
                    </Text>
                  </View>
                )}
              </Each>
            </View>
            <If when={loading() && results() == null}>
              <View class="h-[40px] flex-row items-center gap-[8px] px-[16px]">
                <Spinner size={14} />
                <Text class="text-[12px] text-muted-foreground">搜索中…</Text>
              </View>
            </If>
            <If when={error() !== ""}>
              <Text class="px-[16px] py-[10px] text-[12px] text-destructive">
                搜索失败：{error()}
              </Text>
            </If>
            <If when={results() != null}>
              <ScrollArea class="max-h-[360px] w-full">
                <View class="flex-col">
                  <If when={visibleHits().length === 0}>
                    <View class="py-[32px] items-center gap-[6px]">
                      <Icon name="Search" size="xl" color={token("muted-foreground")} />
                      <Text class="text-[15px] font-medium text-muted-foreground">
                        {filter() === "all" ? "没有匹配结果" : "该分类下没有匹配结果"}
                      </Text>
                    </View>
                  </If>
                  <Each of={visibleHits()} key={(hit) => hit.key}>
                    {(hit) => (
                      <View class="flex-col">
                        <If when={active() === visibleHits().indexOf(hit())}>
                          <View class="h-[30px] flex-row items-center px-[16px]">
                            <Text class="text-[11px] font-semibold text-muted-foreground">
                              {groupLabel(hit().kind)} · {visibleHits().filter((h) => h.kind === hit().kind).length}
                            </Text>
                          </View>
                        </If>
                        <View
                          class={
                            active() === visibleHits().indexOf(hit())
                              ? "relative h-[40px] flex-row items-center gap-[8px] px-[16px] bg-accent"
                              : "relative h-[40px] flex-row items-center gap-[8px] px-[16px] hover:bg-muted"
                          }
                          role="button"
                          accessibilityLabel={`${groupLabel(hit().kind)} ${hit().title}`}
                          onPress={() => activateHit(hit())}
                        >
                          <Icon
                            name={
                              hit().kind === "project"
                                ? "Folder"
                                : hit().kind === "comment"
                                  ? "Notes"
                                  : hit().kind === "label"
                                    ? "Favorites"
                                    : "Tasks"
                            }
                            size="sm"
                            color={token("muted-foreground")}
                          />
                          <View class="flex-1 min-w-0 flex-row items-center overflow-hidden">
                            {highlightSegments(hit().title, keyword(), active() === visibleHits().indexOf(hit())).map(
                              (segment) => (
                                <Text
                                  class={
                                    segment.hit
                                      ? "text-[14px] font-semibold text-primary"
                                      : active() === visibleHits().indexOf(hit())
                                        ? "text-[14px] text-primary"
                                        : "text-[14px] text-foreground"
                                  }
                                >
                                  {segment.text}
                                </Text>
                              ),
                            )}
                          </View>
                          <If when={hit().subtitle != null && hit().subtitle !== ""}>
                            <Text class="max-w-[180px] text-[11px] text-muted-foreground line-clamp-1">
                              {hit().subtitle}
                            </Text>
                          </If>
                        </View>
                      </View>
                    )}
                  </Each>
                </View>
              </ScrollArea>
              <View class="border-t border-border">
                <View
                  class="h-[32px] flex-row items-center justify-between px-[16px] hover:bg-muted"
                  role="button"
                  accessibilityLabel={`在列表中查看「${keyword().trim()}」的全部结果`}
                  onPress={showAllInList}
                >
                  <Text class="text-[12px] text-foreground line-clamp-1">
                    在列表中查看「{keyword().trim()}」的全部结果
                  </Text>
                  <View class="h-[20px] px-[6px] rounded-[4px] border border-border items-center justify-center">
                    <Text class="text-[11px] text-muted-foreground">Ctrl+Enter</Text>
                  </View>
                </View>
              </View>
            </If>
          </If>

          <View class="h-[1px] w-full bg-border" />
          <View class="h-[32px] flex-row items-center justify-between px-[16px]">
            <Text class="text-[11px] text-muted-foreground">
              ↑↓ 选择 · Enter 打开 · Ctrl+1–5 分类 · Esc 关闭
            </Text>
            <If when={results() != null && allHits().length > 0}>
              <Text class="text-[11px] text-muted-foreground">
                {visibleHits().length === allHits().length
                  ? `${allHits().length} 个结果`
                  : `${visibleHits().length} / ${allHits().length} 个结果`}
              </Text>
            </If>
          </View>
        </View>
      </View>
    </If>
  );
}

// ══════════════ 命令面板（Ctrl+P）══════════════

interface PaletteCommand {
  key: string;
  group: string;
  label: string;
  keywords: string;
  shortcut?: string;
  icon: string;
  run: () => void;
}

const PALETTE_ICON_ROUTES: Record<string, string> = {
  myday: "HomeScreen",
  today: "Schedule",
  week: "Date",
  inbox: "Email",
  planned: "Calendar",
  all: "All",
  undone: "ListTodo",
  done: "Logbook",
  favorite: "Favorites",
  review: "Review",
  stats: "DigitalStatistics",
  trash: "Delete",
  about: "Info",
};

function paletteCommands(): PaletteCommand[] {
  const views: PaletteCommand[] = [
    {
      key: "v:list",
      group: "视图",
      label: "视图：列表",
      keywords: "view list 切换到列表视图",
      icon: "Columns",
      run: () => setLayoutMode("list"),
    },
    {
      key: "v:table",
      group: "视图",
      label: "视图：表格",
      keywords: "view table 切换到表格视图",
      icon: "Columns",
      run: () => setLayoutMode("table"),
    },
    {
      key: "v:board",
      group: "视图",
      label: "视图：看板",
      keywords: "view kanban board 切换到看板视图",
      icon: "Columns",
      run: () => setLayoutMode("board"),
    },
    {
      key: "v:calendar",
      group: "视图",
      label: "视图：日历",
      keywords: "view calendar 切换到日历视图",
      icon: "Calendar",
      run: () => setLayoutMode("calendar"),
    },
    {
      key: "v:matrix",
      group: "视图",
      label: "视图：四象限",
      keywords: "view matrix quadrant 切换到四象限",
      icon: "Columns",
      run: () => setLayoutMode("matrix"),
    },
  ];
  const pages: PaletteCommand[] = [
    { key: "p:todo", group: "页面", label: "打开待办", keywords: "todo page", icon: "All", run: () => selectView("all") },
    { key: "p:stats", group: "页面", label: "打开统计", keywords: "stats statistics", icon: "DigitalStatistics", run: () => selectView("stats") },
    { key: "p:trash", group: "页面", label: "打开回收站", keywords: "trash page", icon: "Trash", run: () => selectView("trash") },
    { key: "p:settings", group: "页面", label: "打开设置", keywords: "settings page", shortcut: "Ctrl+,", icon: "Settings", run: () => openSettings("appearance") },
    { key: "p:about", group: "页面", label: "打开关于", keywords: "about page 更新 版本", icon: "Info", run: () => selectView("about") },
  ];
  const routeItems: PaletteCommand[] = (
    [
      ["myday", "我的一天"],
      ["today", "今天"],
      ["week", "最近 7 天"],
      ["inbox", "收件箱"],
      ["planned", "计划内"],
      ["all", "全部任务"],
      ["undone", "未完成"],
      ["done", "已完成"],
      ["favorite", "收藏"],
      ["review", "项目回顾"],
      ["stats", "统计"],
      ["trash", "回收站"],
    ] as const
  ).map(([key, label]) => ({
    key: `r:${key}`,
    group: "跳转",
    label,
    keywords: `route view ${key}`,
    icon: PALETTE_ICON_ROUTES[key] ?? "All",
    run: () => selectView(key as Parameters<typeof selectView>[0]),
  }));
  const actions: PaletteCommand[] = [
    { key: "c:new", group: "动作", label: "新建任务", keywords: "new task create", shortcut: "Ctrl+N", icon: "Add", run: () => newTaskOpen.set(true) },
    { key: "c:newproject", group: "动作", label: "新建项目", keywords: "new project create project 项目", icon: "Folder", run: () => newProjectOpen.set(true) },
    { key: "c:plan", group: "动作", label: "规划今天", keywords: "plan day schedule", icon: "Schedule", run: () => planDayOpen.set(true) },
    { key: "c:labels", group: "动作", label: "标签管理", keywords: "label labels 标签", icon: "Favorites", run: () => openSettings("todo") },
    { key: "c:filter", group: "动作", label: "保存为筛选器", keywords: "saved filter filters", icon: "FileText", run: () => openSavedFilterEditor() },
    {
      key: "c:review",
      group: "动作",
      label: "周回顾",
      keywords: "weekly review",
      icon: "Review",
      run: () => {
        weeklyReviewProjectId.set(null);
        weeklyReviewOpen.set(true);
      },
    },
    { key: "c:triage", group: "动作", label: "分诊收件箱", keywords: "triage inbox 分诊未分组", icon: "Email", run: () => triageOpen.set(true) },
    { key: "c:reload", group: "动作", label: "重新载入数据", keywords: "reload refresh", shortcut: "Ctrl+R", icon: "Refresh", run: () => void refresh() },
  ];
  const toggles: PaletteCommand[] = [
    {
      key: "c:theme",
      group: "设置与导航",
      label: "切换亮暗主题",
      keywords: "theme light dark system 切换主题",
      icon: "Palette",
      run: () => {
        const current = appearanceMode();
        setAppearance(current === "system" ? "light" : current === "light" ? "dark" : "system");
      },
    },
    { key: "c:ontop", group: "设置与导航", label: "切换窗口置顶", keywords: "pin always on top window 置顶", icon: "Pin", run: () => setWindowPinned(!windowPinned()) },
    { key: "c:sidebar", group: "设置与导航", label: "折叠 / 展开侧栏", keywords: "sidebar toggle", icon: "Columns", run: () => setSidebarCollapsed(!sidebarCollapsed()) },
    { key: "c:details", group: "设置与导航", label: "显示 / 隐藏详情面板", keywords: "details toggle panel", icon: "Notes", run: () => detailPaneOpen.set(!detailPaneOpen()) },
    { key: "c:hidedone", group: "设置与导航", label: "隐藏 / 显示已完成", keywords: "hide done completed", icon: "Check", run: () => setShowDone(!showDone()) },
    {
      key: "c:density",
      group: "设置与导航",
      label: "切换界面密度",
      keywords: "density compact standard spacious 密度 紧凑 标准 宽松",
      icon: "Columns",
      run: () => {
        const current = density();
        setDensity(current === "compact" ? "standard" : current === "standard" ? "comfortable" : "compact");
      },
    },
    { key: "c:search", group: "设置与导航", label: "全局搜索", keywords: "focus search 聚焦搜索框", shortcut: "Ctrl+K", icon: "Search", run: () => globalSearchOpen.set(true) },
  ];
  const sections: PaletteCommand[] = OPEN_SETTINGS_SECTIONS.map((section) => ({
    key: `s:${section.key}`,
    group: "设置分区",
    label: `设置：${section.label}`,
    keywords: `settings ${section.key} ${section.label} 设置`,
    icon: section.icon,
    run: () => openSettings(section.key as SettingsSectionKey),
  }));
  return [...actions, ...views, ...pages, ...toggles, ...sections, ...routeItems];
}

export function CommandPaletteDialog() {
  const query = signal("");
  const active = signal(0);
  ensureHistoryLoaded();

  const recentCommands = computed<PaletteCommand[]>(() => {
    const commands = paletteCommands();
    const ids = recentCommandIds();
    const out: PaletteCommand[] = [];
    for (const id of ids) {
      const hit = commands.find((item) => item.key === id);
      if (hit != null && !out.includes(hit)) out.push(hit);
    }
    for (const item of commands) {
      if (!out.includes(item)) out.push(item);
    }
    return out;
  });

  const recentTasks = computed<PaletteCommand[]>(() => {
    const top: ReturnType<typeof tasks>[number][] = [];
    for (const task of tasks()) {
      let index = top.length;
      while (index > 0 && top[index - 1].updated_at < task.updated_at) index -= 1;
      if (index >= 5) continue;
      top.splice(index, 0, task);
      if (top.length > 5) top.pop();
    }
    return top.map<PaletteCommand>((task) => ({
      key: `t:${task.id}`,
      group: "最近任务",
      label: task.title,
      keywords: "",
      icon: "Tasks",
      run: () => {
        selectView("all");
        void selectTask(task.id);
      },
    }));
  });

  const filteredCommands = computed<{ item: PaletteCommand; score: number }[]>(() => {
    const text = query().trim();
    const source = recentCommands();
    if (text === "") {
      return source.map((item) => ({ item, score: item.key === recentCommandIds()[0] ? 1 : 0 }));
    }
    const out: { item: PaletteCommand; score: number }[] = [];
    for (const item of source) {
      const matched = fuzzyMatch(text, item.label, item.keywords);
      if (matched != null) out.push({ item, score: matched.score });
    }
    out.sort((a, b) => b.score - a.score);
    return out;
  });

  const filteredTasks = computed<{ item: PaletteCommand; score: number }[]>(() => {
    const text = query().trim();
    if (text === "") return recentTasks().map((item) => ({ item, score: 0 }));
    const out: { item: PaletteCommand; score: number }[] = [];
    for (const item of recentTasks()) {
      const matched = fuzzyMatch(text, item.label, "");
      if (matched != null) out.push({ item, score: matched.score });
    }
    out.sort((a, b) => b.score - a.score);
    return out;
  });

  const flatItems = computed<PaletteCommand[]>(() => [
    ...filteredTasks().map((entry) => entry.item),
    ...filteredCommands().map((entry) => entry.item),
  ]);

  const runItem = (item: PaletteCommand) => {
    rememberCommandId(item.key);
    commandPaletteOpen.set(false);
    query.set("");
    item.run();
  };
  const close = () => {
    commandPaletteOpen.set(false);
    query.set("");
  };
  const moveActive = (delta: number) => {
    const len = flatItems().length;
    if (len === 0) return;
    active.update((index) => Math.min(len - 1, Math.max(0, index + delta)));
  };
  const runActive = () => {
    const item = flatItems()[active()];
    if (item != null) runItem(item);
  };

  effect(() => {
    query();
    commandPaletteOpen();
    untracked(() => active.set(0));
  });

  effect(() => {
    if (!commandPaletteOpen()) return;
    const offs = [
      keymap.bind("escape", () => close(), { when: "always", overFocused: true }),
      keymap.bind("arrowdown", () => moveActive(1), { when: "always", overFocused: true }),
      keymap.bind("arrowup", () => moveActive(-1), { when: "always", overFocused: true }),
      keymap.bind("enter", () => runActive(), { when: "always", overFocused: true }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  const orderedGroups = computed<{ title: string; entries: { item: PaletteCommand; score: number }[] }[]>(() => {
    const tasksEntries = filteredTasks();
    const commandEntries = filteredCommands();
    const groups: { title: string; entries: { item: PaletteCommand; score: number }[] }[] = [];
    if (tasksEntries.length > 0) groups.push({ title: "最近任务", entries: tasksEntries });
    for (const entry of commandEntries) {
      const last = groups[groups.length - 1];
      if (last != null && last.title === entry.item.group) last.entries.push(entry);
      else {
        const existing = groups.find((group) => group.title === entry.item.group);
        if (existing != null) existing.entries.push(entry);
        else groups.push({ title: entry.item.group, entries: [entry] });
      }
    }
    return groups;
  });

  return (
    <If when={commandPaletteOpen()}>
      <View class="absolute inset-0" style={{ zIndex: 95 }}>
        <View
          class="absolute inset-0"
          style={{ backgroundColor: "rgba(0, 0, 0, 0.32)" }}
          onPress={close}
        />
        <View
          class="absolute flex-col rounded-[8px] border border-border overflow-hidden shadow-[0_18px_40px_rgba(17,17,20,0.18)]"
          style={{
            backgroundColor: token("menu-background"),
            left: Math.max(8, Math.round((windowSize().width - 560) / 2)),
            top: 96,
            width: Math.min(560, windowSize().width - 16),
          }}
        >
          <View class="h-[44px] flex-row items-center gap-[8px] px-[12px] border-b border-border">
            <Icon name="Search" size="md" color={token("muted-foreground")} />
            <TextField
              class="flex-1 min-w-0"
              size="bare"
              placeholder="输入命令或页面…"
              accessibilityLabel="命令面板搜索"
              autoFocus
              value={query()}
              onChange={(e) => query.set(e.value)}
            />
            <View class="h-[20px] px-[6px] rounded-[4px] border border-border items-center justify-center">
              <Text class="text-[11px] text-muted-foreground">Esc</Text>
            </View>
          </View>
          <ScrollArea class="max-h-[380px] w-full" testID="palette-list">
            <If when={flatItems().length === 0}>
              <View class="py-[32px] items-center gap-[6px]">
                <Icon name="Search" size="xl" color={token("muted-foreground")} />
                <Text class="text-[15px] font-medium text-muted-foreground">没有匹配的命令</Text>
                <Text class="text-[12px] text-muted-foreground">试试输入动作、视图或设置名称</Text>
              </View>
            </If>
            <View class="flex-col py-[2px]">
              <Each of={orderedGroups()} key={(group) => group.title}>
                {(group) => (
                  <View class="flex-col">
                    <View class="px-[12px] pt-[8px] pb-[6px]">
                      <Text class="text-[11px] text-muted-foreground">{group().title}</Text>
                    </View>
                    <Each of={group().entries} key={(entry) => entry.item.key}>
                      {(entry) => (
                        <View
                          class={
                            active() === flatItems().indexOf(entry().item)
                              ? "relative h-[36px] flex-row items-center gap-[8px] px-[12px] rounded-[8px] bg-accent"
                              : "relative h-[36px] flex-row items-center gap-[8px] px-[12px] rounded-[8px] hover:bg-muted"
                          }
                          role="button"
                          accessibilityLabel={entry().item.label}
                          onPress={() => runItem(entry().item)}
                        >
                          <If when={active() === flatItems().indexOf(entry().item)}>
                            <View class="absolute left-0 top-[8px] bottom-[8px] w-[2px] rounded-full bg-primary" />
                          </If>
                          <View class="flex-1 min-w-0 flex-row items-center overflow-hidden">
                            {highlightSegments(entry().item.label, query(), active() === flatItems().indexOf(entry().item)).map(
                              (segment) => (
                                <Text
                                  class={
                                    segment.hit
                                      ? "text-[14px] font-semibold text-primary"
                                      : active() === flatItems().indexOf(entry().item)
                                        ? "text-[14px] text-primary"
                                        : "text-[14px] text-foreground"
                                  }
                                >
                                  {segment.text}
                                </Text>
                              ),
                            )}
                          </View>
                          <If when={entry().item.shortcut != null}>
                            <View class="h-[20px] px-[6px] rounded-[4px] border border-border items-center justify-center">
                              <Text class="text-[11px] text-muted-foreground">
                                {entry().item.shortcut}
                              </Text>
                            </View>
                          </If>
                          <If when={entry().item.group === "最近任务"}>
                            <Text class="text-[11px] text-muted-foreground">任务</Text>
                          </If>
                        </View>
                      )}
                    </Each>
                  </View>
                )}
              </Each>
            </View>
          </ScrollArea>
          <View class="h-[30px] flex-row items-center gap-[12px] px-[12px] border-t border-border">
            <Text class="text-[11px] text-muted-foreground">↑↓ 选择</Text>
            <Text class="text-[11px] text-muted-foreground">Enter 执行</Text>
            <Text class="text-[11px] text-muted-foreground">Esc 关闭</Text>
          </View>
        </View>
      </View>
    </If>
  );
}
