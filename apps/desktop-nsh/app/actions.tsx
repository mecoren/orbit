// 分诊 / 周回顾 / 项目回顾中心 / 全局搜索 / 命令面板：与 Tauri 同名功能对齐的对话框与视图。
import { computed, effect, keymap, signal, Text, untracked, View } from "nsh";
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

export function GlobalSearchDialog() {
  const keyword = signal("");
  const results = signal<GlobalSearchResult | null>(null);
  const loading = signal(false);
  const error = signal("");
  const active = signal(0);
  let searchSeq = 0;

  type Hit =
    | { kind: "project"; id: number; key: string }
    | { kind: "task"; id: number; key: string }
    | { kind: "comment"; taskId: number; key: string };
  const flatResults = computed<Hit[]>(() => {
    const r = results();
    if (r == null) return [];
    return [
      ...r.projects.map<Hit>((p) => ({ kind: "project", id: p.id, key: `p:${p.id}` })),
      ...r.tasks.map<Hit>((t) => ({ kind: "task", id: t.id, key: `t:${t.id}` })),
      ...r.comments.map<Hit>((c) => ({
        kind: "comment",
        taskId: c.task_id,
        key: `c:${c.comment_id}`,
      })),
    ];
  });
  const moveActive = (delta: number) => {
    const items = flatResults();
    if (items.length === 0) return;
    active.update((index) => Math.min(items.length - 1, Math.max(0, index + delta)));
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
          limit: 20,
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

  const close = () => globalSearchOpen.set(false);
  const openTask = (id: number) => {
    globalSearchOpen.set(false);
    selectView("all");
    void selectTask(id);
  };
  const openProject = (id: number) => {
    globalSearchOpen.set(false);
    selectView("project", id);
  };

  const runActive = () => {
    const item = flatResults()[active()];
    if (item == null) return;
    if (item.kind === "project") openProject(item.id);
    else if (item.kind === "task") openTask(item.id);
    else openTask(item.taskId);
  };

  const activeKey = () => flatResults()[active()]?.key;
  const hitClass = (key: string, base: string) =>
    activeKey() === key ? `${base} bg-accent active:bg-accent` : `${base} hover:bg-muted active:bg-accent`;

  effect(() => {
    keyword();
    results();
    untracked(() => active.set(0));
  });

  effect(() => {
    if (!globalSearchOpen()) return;
    const offs = [
      keymap.bind("arrowdown", () => moveActive(1), { when: "always", overFocused: true }),
      keymap.bind("arrowup", () => moveActive(-1), { when: "always", overFocused: true }),
      keymap.bind("enter", () => runActive(), { when: "always", overFocused: true }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <Dialog
      open={globalSearchOpen()}
      title="全局搜索"
      summary="跨项目、任务与评论检索（FTS + 拼音）"
      cancelText="关闭"
      onOpenChange={(e) => {
        globalSearchOpen.set(e.open);
        if (!e.open) {
          keyword.set("");
          results.set(null);
        }
      }}
    >
      <View class="flex-col gap-[8px]">
        <TextField
          placeholder="搜索任务 / 项目 / 评论…"
          accessibilityLabel="全局搜索关键词"
          autoFocus
          value={keyword()}
          onChange={(e) => keyword.set(e.value)}
        />
        <If when={loading()}>
          <View class="flex-row items-center gap-[8px]">
            <Spinner size={14} />
            <UiText textType="body2" tone="muted">
              搜索中…
            </UiText>
          </View>
        </If>
        <If when={error() !== ""}>
          <Text class="text-[12px] text-destructive">搜索失败：{error()}</Text>
        </If>
        <If when={results() != null && keyword().trim() !== ""}>
          <ScrollArea class="max-h-[360px] w-full">
            <View class="flex-col gap-[8px]">
              <If when={(results()?.projects.length ?? 0) > 0}>
                <SmallTitle text="项目" />
                <Each of={results()!.projects} key={(project) => `p:${project.id}`}>
                  {(project) => (
                    <View
                      class={hitClass(
                        `p:${project().id}`,
                        "h-[32px] flex-row items-center gap-[8px] px-[8px] rounded-[10px]",
                      )}
                      role="button"
                      accessibilityLabel={`项目 ${project().title}`}
                      onPress={() => openProject(project().id)}
                    >
                      <Icon name="Folder" size="sm" />
                      <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                        {project().title}
                      </Text>
                    </View>
                  )}
                </Each>
              </If>
              <If when={(results()?.tasks.length ?? 0) > 0}>
                <SmallTitle text="任务" />
                <Each of={results()!.tasks} key={(task) => `t:${task.id}`}>
                  {(task) => (
                    <View
                      class={hitClass(
                        `t:${task().id}`,
                        "h-[32px] flex-row items-center gap-[8px] px-[8px] rounded-[10px]",
                      )}
                      role="button"
                      accessibilityLabel={`任务 ${task().title}`}
                      onPress={() => openTask(task().id)}
                    >
                      <Icon name="Tasks" size="sm" />
                      <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                        {task().title}
                      </Text>
                      <Text class="text-[12px] text-muted-foreground line-clamp-1">
                        {projectTitle(task().project_id)}
                      </Text>
                    </View>
                  )}
                </Each>
              </If>
              <If when={(results()?.comments.length ?? 0) > 0}>
                <SmallTitle text="评论" />
                <Each of={results()!.comments} key={(hit) => `c:${hit.comment_id}`}>
                  {(hit) => (
                    <View
                      class={hitClass(
                        `c:${hit().comment_id}`,
                        "min-h-[32px] flex-row items-center gap-[8px] px-[8px] py-[4px] rounded-[10px]",
                      )}
                      role="button"
                      accessibilityLabel={`评论 ${hit().task_title}`}
                      onPress={() => openTask(hit().task_id)}
                    >
                      <Icon name="Notes" size="sm" />
                      <View class="flex-1 min-w-0 flex-col">
                        <Text class="text-[13px] text-foreground line-clamp-1">
                          {hit().task_title}
                        </Text>
                        <Text class="text-[12px] text-muted-foreground line-clamp-1">
                          {hit().content}
                        </Text>
                      </View>
                    </View>
                  )}
                </Each>
              </If>
              <If
                when={
                  (results()?.projects.length ?? 0) === 0 &&
                  (results()?.tasks.length ?? 0) === 0 &&
                  (results()?.comments.length ?? 0) === 0
                }
              >
                <Text class="py-[12px] text-[13px] text-muted-foreground">没有匹配结果</Text>
              </If>
            </View>
          </ScrollArea>
        </If>
      </View>
    </Dialog>
  );
}

// ══════════════ 命令面板（Ctrl+P）══════════════

interface PaletteItem {
  key: string;
  label: string;
  hint?: string;
  icon: string;
  run: () => void;
}

export function CommandPaletteDialog() {
  const query = signal("");
  const active = signal(0);

  const routes: PaletteItem[] = [
    { key: "r:myday", label: "我的一天", icon: "HomeScreen", run: () => selectView("myday") },
    { key: "r:today", label: "今天", icon: "Schedule", run: () => selectView("today") },
    { key: "r:week", label: "最近 7 天", icon: "Date", run: () => selectView("week") },
    { key: "r:inbox", label: "收件箱", icon: "Email", run: () => selectView("inbox") },
    { key: "r:planned", label: "计划内", icon: "Calendar", run: () => selectView("planned") },
    { key: "r:all", label: "全部任务", icon: "All", run: () => selectView("all") },
    { key: "r:undone", label: "未完成", icon: "ListTodo", run: () => selectView("undone") },
    { key: "r:done", label: "已完成", icon: "Logbook", run: () => selectView("done") },
    { key: "r:fav", label: "收藏", icon: "Favorites", run: () => selectView("favorite") },
    { key: "r:review", label: "项目回顾", icon: "Review", run: () => selectView("review") },
    { key: "r:stats", label: "统计", icon: "DigitalStatistics", run: () => selectView("stats") },
    { key: "r:trash", label: "回收站", icon: "Delete", run: () => selectView("trash") },
    { key: "r:settings", label: "设置", icon: "Settings", run: () => openSettings("appearance") },
    { key: "r:about", label: "关于", icon: "Info", run: () => selectView("about") },
  ];

  const commands: PaletteItem[] = [
    { key: "c:new", label: "新建任务", hint: "Ctrl+N", icon: "Add", run: () => newTaskOpen.set(true) },
    {
      key: "c:theme",
      label: "切换主题（跟随系统 → 浅色 → 深色）",
      icon: "Palette",
      run: () => {
        const current = appearanceMode();
        setAppearance(current === "system" ? "light" : current === "light" ? "dark" : "system");
      },
    },
    { key: "c:list", label: "视图：列表", icon: "Columns", run: () => setLayoutMode("list") },
    { key: "c:table", label: "视图：表格", icon: "Columns", run: () => setLayoutMode("table") },
    { key: "c:board", label: "视图：看板", icon: "Columns", run: () => setLayoutMode("board") },
    { key: "c:calendar", label: "视图：日历", icon: "Calendar", run: () => setLayoutMode("calendar") },
    { key: "c:matrix", label: "视图：四象限", icon: "Columns", run: () => setLayoutMode("matrix") },
    { key: "c:plan", label: "规划今天", icon: "Schedule", run: () => planDayOpen.set(true) },
    { key: "c:triage", label: "分诊未分组", icon: "Email", run: () => triageOpen.set(true) },
    {
      key: "c:review",
      label: "周回顾",
      icon: "Review",
      run: () => {
        weeklyReviewProjectId.set(null);
        weeklyReviewOpen.set(true);
      },
    },
    { key: "c:search", label: "全局搜索", hint: "Ctrl+K", icon: "Search", run: () => globalSearchOpen.set(true) },
    ...OPEN_SETTINGS_SECTIONS.map((section) => ({
      key: `s:${section.key}`,
      label: `设置：${section.label}`,
      icon: section.icon,
      run: () => openSettings(section.key as SettingsSectionKey),
    })),
  ];

  // 最近任务只保留 updated_at 前 5：单遍 top-k 插入，避免每次重排全库。
  const recent = computed<PaletteItem[]>(() => {
    const top: ReturnType<typeof tasks>[number][] = [];
    for (const task of tasks()) {
      let index = top.length;
      while (index > 0 && top[index - 1].updated_at < task.updated_at) index -= 1;
      if (index >= 5) continue;
      top.splice(index, 0, task);
      if (top.length > 5) top.pop();
    }
    return top.map<PaletteItem>((task) => ({
      key: `t:${task.id}`,
      label: task.title,
      hint: "最近任务",
      icon: "Tasks",
      run: () => {
        selectView("all");
        void selectTask(task.id);
      },
    }));
  });

  const filter = (items: PaletteItem[]) => {
    const text = query().trim().toLowerCase();
    if (text === "") return items;
    return items.filter(
      (item) =>
        item.label.toLowerCase().includes(text) ||
        (item.hint ?? "").toLowerCase().includes(text) ||
        item.key.toLowerCase().includes(text),
    );
  };

  const runItem = (item: PaletteItem) => {
    commandPaletteOpen.set(false);
    query.set("");
    item.run();
  };

  const groups = computed(() => [
    { title: "命令", items: filter(commands) },
    { title: "跳转", items: filter(routes) },
    { title: "最近任务", items: filter(recent()) },
  ]);

  const flatItems = computed(() => groups().flatMap((group) => group.items));

  const moveActive = (delta: number) => {
    const items = flatItems();
    if (items.length === 0) return;
    active.update((index) => Math.min(items.length - 1, Math.max(0, index + delta)));
  };

  const runActive = () => {
    const item = flatItems()[active()];
    if (item != null) runItem(item);
  };

  const activeKey = () => flatItems()[active()]?.key;
  const paletteRowClass = (key: string) =>
    activeKey() === key
      ? "h-[32px] flex-row items-center gap-[8px] px-[8px] rounded-[10px] bg-accent active:bg-accent"
      : "h-[32px] flex-row items-center gap-[8px] px-[8px] rounded-[10px] hover:bg-muted active:bg-accent";

  effect(() => {
    query();
    commandPaletteOpen();
    untracked(() => active.set(0));
  });

  effect(() => {
    if (!commandPaletteOpen()) return;
    const offs = [
      keymap.bind("arrowdown", () => moveActive(1), { when: "always", overFocused: true }),
      keymap.bind("arrowup", () => moveActive(-1), { when: "always", overFocused: true }),
      keymap.bind("enter", () => runActive(), { when: "always", overFocused: true }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <Dialog
      open={commandPaletteOpen()}
      title="命令面板"
      summary="搜索页面、命令或最近任务 · ↑↓ 选择 / Enter 执行"
      cancelText="关闭"
      onOpenChange={(e) => {
        commandPaletteOpen.set(e.open);
        if (!e.open) query.set("");
      }}
    >
      <View class="flex-col gap-[8px]">
        <TextField
          placeholder="输入命令或页面…"
          accessibilityLabel="命令面板搜索"
          autoFocus
          value={query()}
          onChange={(e) => query.set(e.value)}
        />
        <ScrollArea class="max-h-[360px] w-full">
          <View class="flex-col gap-[8px]">
            <Each of={groups()} key={(group) => group.title}>
              {(group) => (
                <If when={group().items.length > 0}>
                  <View class="flex-col gap-[2px]">
                    <SmallTitle text={group().title} />
                    <Each of={group().items} key={(item) => item.key}>
                      {(item) => (
                        <View
                          class={paletteRowClass(item().key)}
                          role="button"
                          accessibilityLabel={item().label}
                          onPress={() => runItem(item())}
                        >
                          <Icon name={item().icon} size="sm" />
                          <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                            {item().label}
                          </Text>
                          <If when={item().hint != null}>
                            <Text class="text-[12px] text-muted-foreground">{item().hint}</Text>
                          </If>
                        </View>
                      )}
                    </Each>
                  </View>
                </If>
              )}
            </Each>
          </View>
        </ScrollArea>
      </View>
    </Dialog>
  );
}
