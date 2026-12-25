// 新建任务 / 新建项目：app/kit 的 Dialog + 字段原语，不手搓弹层。
import { effect, keymap, linkedSignal, signal, Text, View, windowSize } from "nsh";
import {
  Button,
  Checkbox,
  ColorPalette,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  Icon,
  ScrollArea,
  UiText,
  TextField,
} from "./kit";
import {
  activeProjectId,
  addReminder,
  applyDayPlan,
  constantReminderDefaultMinutes,
  createLabel,
  createProject,
  createTask,
  editProjectTarget,
  dayPlan,
  dayPlanPrefs,
  labels,
  loadDayPlan,
  loadDayPlanPrefs,
  saveDayPlanPrefs,
  newLabelOpen,
  newProjectOpen,
  newTaskOpen,
  newTaskPresetDue,
  parseTemplate,
  projectScopeMap,
  projects,
  refresh,
  REPEAT_LABELS,
  request,
  selectTask,
  shortcutHelpOpen,
  templates,
  todayZero,
  updateProject,
  view,
  viewDefaultDueMs,
} from "./store";
import {
  DAY,
  formatConstantInterval,
  formatDateTime,
  formatDue,
  formatDueTime,
  PRIORITY_LABEL,
} from "./format";
import { DatePickerDialog } from "./date_picker";
import { parseQuickInput } from "./nlp";
import { MarkdownView } from "./markdown";
import { buildReminderOptionGroups, reminderEndMs } from "./quickdates";
import {
  DAY_PLAN_DEFAULT_MINUTES_OPTIONS,
  DAY_PLAN_GRANULARITY_OPTIONS,
  DAY_PLAN_TIME_OPTIONS,
  formatPlanMinutes,
  formatPlanSlotRange,
  planDayCapacityLabel,
  planDayEmptyHint,
  planDayOverloadWarning,
} from "./plan_day";
import {
  nthWeekLabel,
  repeatLabel,
  REPEAT_MODE,
  REPEAT_MONTH_MODE,
  REPEAT_NTH_LAST,
  WEEKDAY_CHIPS,
  weekdayBitForMs,
} from "./repeat";
import { SHORTCUT_GROUPS, SHORTCUT_PLATFORM_NOTE } from "./shortcuts";

export const PROJECT_COLORS = [
  "#3b82f6",
  "#22c55e",
  "#f59e0b",
  "#ef4444",
  "#a855f7",
  "#14b8a6",
  "#64748b",
  "#ec4899",
];

function FieldTrigger(props: { label: string; value: string }) {
  return (
    <View class="h-[36px] w-full flex-row items-center gap-[8px] px-[10px] rounded-[14px] hover:bg-accent active:bg-muted transition-colors duration-150 motion-reduce:transition-none">
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

/** 可点开日期选择器的字段行（与 FieldTrigger 同几何，对齐 Tauri 新建抽屉的日期编辑行）。 */
function PickerField(props: {
  label: string;
  value: string;
  accessibilityLabel: string;
  onPress: () => void;
}) {
  return (
    <View
      class="h-[36px] w-full flex-row items-center gap-[8px] px-[10px] rounded-[14px] hover:bg-accent active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      role="button"
      accessibilityLabel={props.accessibilityLabel}
      onPress={props.onPress}
    >
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

const NEW_TASK_STATUS: { value: "pending" | "doing" | "done"; label: string }[] = [
  { value: "pending", label: "待办" },
  { value: "doing", label: "进行中" },
  { value: "done", label: "已完成" },
];

const REPEAT_INTERVAL_CHOICES = [1, 2, 3, 5, 7, 10, 14, 30];
const REPEAT_END_DAY_CHOICES = [7, 30, 90, 365];
const REPEAT_END_COUNT_CHOICES = [3, 5, 10, 20];
const REMINDER_INTERVAL_CHOICES = [1, 5, 10, 15, 30, 60];

function newTaskStatusLabel(value: string): string {
  return NEW_TASK_STATUS.find((item) => item.value === value)?.label ?? "待办";
}

function repeatUnitLabel(mode: number): string {
  switch (mode) {
    case REPEAT_MODE.WEEKLY:
      return "周";
    case REPEAT_MODE.MONTHLY:
      return "个月";
    case REPEAT_MODE.YEARLY:
      return "年";
    default:
      return "天";
  }
}

/** 新建任务：标题（支持 NLP 快捷语法）+ 状态 + 描述 + 模板 + 项目 + 开始/截止（日期选择器）+
 *  优先级 + 时长（预设/自定义）+ 完整重复规则 + 标签 + 子任务草稿 + 提醒（预设/自定义 + 持续间隔）。
 *  深度对齐 Tauri `task-create-drawer`。 */
export function NewTaskDialog() {
  // 打开弹层时重置草稿：linkedSignal 随 newTaskOpen 变化重算，用户编辑后保持到下一次切换。
  const title = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const description = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const status = linkedSignal<"pending" | "doing" | "done">(() => {
    newTaskOpen();
    return "pending";
  });
  const projectId = linkedSignal<number | null>(() => {
    if (!newTaskOpen()) return null;
    return view() === "project" ? activeProjectId() : null;
  });
  const projectTouched = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const startValue = linkedSignal<number | null>(() => {
    newTaskOpen();
    return todayZero();
  });
  const startTouched = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const dueValue = linkedSignal<number | null>(() => {
    if (!newTaskOpen()) return null;
    const preset = newTaskPresetDue();
    return preset ?? viewDefaultDueMs(view());
  });
  const dueTouched = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const duePickerOpen = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const startPickerOpen = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const priority = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const durationChoice = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const durationCustom = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const repeatMode = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const repeatAfter = linkedSignal<number>(() => {
    newTaskOpen();
    return 1;
  });
  const repeatWeekdays = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const repeatMonthMode = linkedSignal<number>(() => {
    newTaskOpen();
    return REPEAT_MONTH_MODE.DAY;
  });
  const repeatNthWeek = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const repeatEndType = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const repeatEndParam = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const repeatFromDone = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const labelIds = linkedSignal<number[]>(() => {
    newTaskOpen();
    return [];
  });
  const templateId = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const subtasks = linkedSignal<string[]>(() => {
    newTaskOpen();
    return [];
  });
  const subtaskDraft = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const remindAt = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const remindPickerOpen = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const descEditing = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const remindConstant = linkedSignal<number>(() => {
    newTaskOpen();
    return 0;
  });
  const remindInterval = linkedSignal<number>(() => {
    newTaskOpen();
    return constantReminderDefaultMinutes() || 5;
  });
  const formError = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const discardOpen = linkedSignal(() => {
    newTaskOpen();
    return false;
  });

  /** 脏判定只认用户实际填过的内容：日期/项目等默认值不算（对齐 Tauri 新建抽屉）。 */
  const draftDirty = () =>
    title().trim() !== "" ||
    description().trim() !== "" ||
    status() !== "pending" ||
    projectTouched() ||
    startTouched() ||
    dueTouched() ||
    priority() !== 0 ||
    durationChoice() != null ||
    durationCustom().trim() !== "" ||
    repeatMode() !== 0 ||
    labelIds().length > 0 ||
    templateId() != null ||
    subtasks().length > 0 ||
    subtaskDraft().trim() !== "" ||
    remindAt() != null;

  const requestClose = () => {
    if (draftDirty()) {
      discardOpen.set(true);
      return;
    }
    newTaskOpen.set(false);
    newTaskPresetDue.set(null);
  };

  const toggleLabel = (id: number) => {
    labelIds.update((list) =>
      list.includes(id) ? list.filter((item) => item !== id) : [...list, id],
    );
  };

  const toggleRepeatWeekday = (bit: number) => {
    if (repeatMode() === REPEAT_MODE.MONTHLY) {
      repeatWeekdays.set(repeatWeekdays() === bit ? 0 : bit);
    } else {
      repeatWeekdays.set(repeatWeekdays() ^ bit);
    }
  };

  const addSubtask = () => {
    const text = subtaskDraft().trim();
    if (!text) return;
    if (!subtasks().includes(text)) subtasks.set([...subtasks(), text]);
    subtaskDraft.set("");
  };

  const removeSubtask = (text: string) => {
    subtasks.set(subtasks().filter((item) => item !== text));
  };

  const applyTemplate = (id: number | null) => {
    templateId.set(id);
    if (id == null) {
      subtasks.set([]);
      return;
    }
    const template = templates().find((row) => row.id === id);
    if (!template) return;
    const payload = parseTemplate(template);
    title.set(payload.title ?? template.name);
    if (payload.notes != null) description.set(payload.notes);
    priority.set(payload.priority ?? 0);
    if (payload.due_offset_days != null) {
      dueValue.set(new Date(todayZero() + payload.due_offset_days * DAY).setHours(18, 0, 0, 0));
      dueTouched.set(true);
    }
    subtasks.set((payload.subtasks ?? []).slice());
  };

  const submit = async () => {
    formError.set("");
    const rawTitle = title();
    const parsed = parseQuickInput(rawTitle, {
      projects: projects().map((p) => ({ id: p.id, title: p.title })),
      labels: labels().map((l) => ({ id: l.id, title: l.title })),
      now: new Date(),
    });
    const finalTitle = parsed.title.trim() || rawTitle.trim();
    if (!finalTitle) {
      formError.set("请先填写标题，再创建任务");
      return;
    }
    let due: number | null;
    if (dueTouched()) {
      due = dueValue();
    } else if (parsed.dueDate != null) {
      due = parsed.dueHasTime
        ? parsed.dueDate.getTime()
        : new Date(parsed.dueDate).setHours(18, 0, 0, 0);
    } else {
      due = dueValue() ?? viewDefaultDueMs(view());
    }
    const start = startTouched() ? startValue() : todayZero();
    const remindAtValue: number | null = remindAt();
    const remindConst = remindAtValue != null && remindConstant() === 1;
    const customMinutes = Number.parseInt(durationCustom().trim(), 10);
    const duration =
      Number.isFinite(customMinutes) && customMinutes > 0
        ? customMinutes
        : (durationChoice() ?? parsed.durationMinutes);
    const chosenRepeat = repeatMode() > 0 ? repeatMode() : (parsed.repeat?.mode ?? 0);
    const parsedWins = repeatMode() === 0;
    const effectiveAfter = parsedWins ? (parsed.repeat?.after ?? 1) : repeatAfter();
    const effectiveWeekdays = parsedWins
      ? (parsed.repeat?.weekdays ?? 0)
      : chosenRepeat === REPEAT_MODE.MONTHLY
        ? repeatMonthMode() === REPEAT_MONTH_MODE.NTH
          ? repeatWeekdays()
          : 0
        : chosenRepeat === REPEAT_MODE.WEEKLY
          ? repeatWeekdays()
          : 0;
    const mergedLabels = [...new Set([...labelIds(), ...parsed.labelIds])];
    const created = await createTask({
      title: finalTitle,
      description: description().trim() || null,
      project_id: projectTouched() ? projectId() : (parsed.projectId ?? projectId()),
      status: status(),
      start_date: start,
      due_date: due,
      priority: priority() > 0 ? priority() : parsed.priority,
      duration_minutes: duration,
      repeat_mode: chosenRepeat,
      repeat_after: effectiveAfter,
      repeat_weekdays: effectiveWeekdays,
      repeat_end_type: chosenRepeat > 0 ? repeatEndType() : 0,
      repeat_end_param: chosenRepeat > 0 ? repeatEndParam() : 0,
      repeat_from_done: chosenRepeat > 0 ? repeatFromDone() : 0,
      repeat_month_mode:
        chosenRepeat === REPEAT_MODE.MONTHLY ? repeatMonthMode() : 0,
      repeat_nth_week:
        chosenRepeat === REPEAT_MODE.MONTHLY && repeatMonthMode() === REPEAT_MONTH_MODE.NTH
          ? repeatNthWeek()
          : 0,
      my_day_date: view() === "myday" ? todayZero() : null,
      is_favorite: view() === "favorite" ? 1 : undefined,
      label_ids: mergedLabels,
    });
    if (!created) return;
    let postWrite = false;
    for (const subtaskTitle of subtasks()) {
      try {
        await request("subtask.create", { task_id: created.id, title: subtaskTitle });
        postWrite = true;
      } catch {
        // 单个子任务失败不阻断任务创建
      }
    }
    if (remindAtValue != null) {
      await addReminder(created.id, remindAtValue, remindConst, remindInterval() * 60_000);
      postWrite = true;
    }
    // 新建即完成：标签/子任务/提醒挂载后再走完成引擎（重复任务才能承接下一期）
    if (status() === "done") {
      try {
        await request("task.complete", { id: created.id });
        postWrite = true;
      } catch {
        // 完成引擎失败时保留待办态
      }
    }
    if (postWrite) await refresh();
    discardOpen.set(false);
    newTaskPresetDue.set(null);
    newTaskOpen.set(false);
    selectTask(created.id);
  };

  const reminderGroups = () => {
    const dueMs = dueTouched() ? dueValue() : (newTaskPresetDue() ?? viewDefaultDueMs(view()));
    const startMs = startTouched() ? startValue() : todayZero();
    const custom = Number.parseInt(durationCustom().trim(), 10);
    const duration = Number.isFinite(custom) && custom > 0 ? custom : durationChoice();
    return buildReminderOptionGroups({
      now: new Date(),
      dueMs,
      endMs: reminderEndMs({ start_date: startMs, due_date: dueMs, duration_minutes: duration }),
    });
  };

  // 描述编辑态：Esc 收起回预览、Ctrl/Cmd+Enter 完成（对齐 Tauri DescriptionDraft）。
  effect(() => {
    if (!newTaskOpen() || !descEditing()) return;
    const offs = [
      keymap.bind("escape", () => descEditing.set(false), { when: "always" }),
      keymap.bind("mod+enter", () => descEditing.set(false), { when: "always" }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <>
      <Dialog
        open={newTaskOpen()}
        title="新建任务"
        cancelText="取消"
        confirmText="创建"
        onOpenChange={(e) => {
          if (e.open) {
            newTaskOpen.set(true);
            return;
          }
          requestClose();
        }}
        onConfirm={submit}
      >
        <ScrollArea
          testID="new-task-scroll"
          class="w-full"
          style={{ maxHeight: Math.max(110, Math.min(400, Math.floor(windowSize().height - 210))) }}
        >
          <View class="flex-col gap-[8px]">
            <TextField
              label="标题"
              testID="new-task-title"
              accessibilityLabel="任务标题"
              placeholder="支持 明天 !3 #项目 @标签 1小时 每天"
              value={title()}
              onChange={(e) => title.set(e.value)}
              onSubmit={() => void submit()}
            />

            <View class="w-full flex-col gap-[4px]">
              <If when={descEditing()}>
                <View
                  class="w-full flex-col gap-[4px]"
                  onKeyDown={(e) => {
                    if (
                      e.key === "Escape" ||
                      (e.key === "Enter" && (e.modifiers.control || e.modifiers.platform))
                    ) {
                      descEditing.set(false);
                    }
                  }}
                >
                  <TextField
                    label="描述"
                    accessibilityLabel="任务描述"
                    placeholder="补充背景、验收标准或参考链接…"
                    multiline
                    autoFocus
                    maxLength={5000}
                    value={description()}
                    onChange={(e) => description.set(e.value.slice(0, 5000))}
                  />
                  <View class="flex-row items-center justify-between">
                    <Text class="text-[12px] text-muted-foreground">
                      Ctrl+Enter 完成 · Esc 收起
                    </Text>
                    <View class="flex-row items-center gap-[6px]">
                      <Text class="text-[12px] text-muted-foreground">
                        {description().length}/5000
                      </Text>
                      <Button size="xs" onPress={() => descEditing.set(false)}>
                        完成
                      </Button>
                    </View>
                  </View>
                </View>
              </If>
              <If when={!descEditing()}>
                <If
                  when={description().trim() !== ""}
                  else={
                    <View class="flex-row items-center px-[4px] py-[4px]">
                      <Button
                        size="xs"
                        variant="ghost"
                        accessibilityLabel="添加描述"
                        onPress={() => descEditing.set(true)}
                      >
                        + 添加描述
                      </Button>
                    </View>
                  }
                >
                  <View
                    testID="new-task-desc-preview"
                    role="button"
                    accessibilityLabel="点击编辑描述（支持 Markdown）"
                    class="max-h-[200px] w-full overflow-hidden rounded-[14px] border border-border bg-muted/40 px-[12px] py-[8px] hover:bg-accent/40 active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
                    onPress={() => descEditing.set(true)}
                  >
                    <ScrollArea class="max-h-[180px] w-full">
                      <MarkdownView text={description()} />
                    </ScrollArea>
                  </View>
                </If>
              </If>
            </View>

            <If when={templates().length > 0}>
              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="模板"
                    value={
                      templates().find((template) => template.id === templateId())?.name ??
                      "不使用模板"
                    }
                  />
                }
              >
                <DropdownMenuItem
                  checked={templateId() == null}
                  onSelect={() => applyTemplate(null)}
                >
                  不使用模板
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <Each of={templates()} key={(template) => template.id}>
                  {(template) => (
                    <DropdownMenuItem
                      checked={templateId() === template().id}
                      onSelect={() => applyTemplate(template().id)}
                    >
                      {template().name}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>
            </If>

            <DropdownMenu
              trigger={<FieldTrigger label="状态" value={newTaskStatusLabel(status())} />}
            >
              <Each of={NEW_TASK_STATUS} key={(item) => item.value}>
                {(item) => (
                  <DropdownMenuItem
                    checked={status() === item().value}
                    onSelect={() => status.set(item().value)}
                  >
                    {item().label}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>

            <DropdownMenu
              trigger={
                <FieldTrigger
                  label="项目"
                  value={
                    projectId() == null
                      ? "收件箱"
                      : projects().find((project) => project.id === projectId())?.title ??
                        "收件箱"
                  }
                />
              }
            >
              <DropdownMenuItem
                onSelect={() => {
                  projectTouched.set(true);
                  projectId.set(null);
                }}
              >
                收件箱
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <Each of={projects()} key={(project) => project.id}>
                {(project) => (
                  <DropdownMenuItem
                    checked={projectId() === project().id}
                    onSelect={() => {
                      projectTouched.set(true);
                      projectId.set(project().id);
                    }}
                  >
                    {project().title}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>

            <PickerField
              label="开始"
              accessibilityLabel="选择开始日期"
              value={startValue() == null ? "未设置" : formatDue(startValue(), todayZero())}
              onPress={() => startPickerOpen.set(true)}
            />

            <PickerField
              label="截止"
              accessibilityLabel="选择截止日期"
              value={
                dueValue() == null
                  ? "未设置"
                  : `${formatDue(dueValue(), todayZero())} ${formatDueTime(dueValue())}`
              }
              onPress={() => duePickerOpen.set(true)}
            />

            <DropdownMenu
              trigger={<FieldTrigger label="优先级" value={PRIORITY_LABEL[priority()]} />}
            >
              <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
                {(level) => (
                  <DropdownMenuItem
                    checked={priority() === level()}
                    onSelect={() => priority.set(level())}
                  >
                    {PRIORITY_LABEL[level()]}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>

            <View class="flex-col gap-[4px]">
              <Text class="px-[4px] text-[12px] text-muted-foreground">预计时长</Text>
              <View class="flex-row flex-wrap gap-[6px]">
                <Button
                  size="xs"
                  variant={
                    durationChoice() == null && durationCustom().trim() === ""
                      ? "primary"
                      : "default"
                  }
                  onPress={() => {
                    durationChoice.set(null);
                    durationCustom.set("");
                  }}
                >
                  无
                </Button>
                <Each of={[15, 30, 45, 60, 90, 120]} key={(mins) => mins}>
                  {(mins) => (
                    <Button
                      size="xs"
                      variant={
                        durationChoice() === mins() && durationCustom().trim() === ""
                          ? "primary"
                          : "default"
                      }
                      onPress={() => {
                        durationChoice.set(mins());
                        durationCustom.set("");
                      }}
                    >
                      {mins() >= 60 && mins() % 60 === 0 ? `${mins() / 60} 小时` : `${mins()} 分钟`}
                    </Button>
                  )}
                </Each>
              </View>
              <TextField
                size="sm"
                placeholder="自定义分钟（可留空）"
                accessibilityLabel="自定义时长（分钟）"
                value={durationCustom()}
                onChange={(e) => {
                  durationCustom.set(e.value);
                  if (e.value.trim() !== "") durationChoice.set(null);
                }}
              />
            </View>

            <DropdownMenu
              trigger={<FieldTrigger label="重复" value={REPEAT_LABELS[repeatMode()] ?? "不重复"} />}
            >
              <Each of={[0, 1, 2, 3, 4]} key={(mode) => mode}>
                {(mode) => (
                  <DropdownMenuItem
                    checked={repeatMode() === mode()}
                    onSelect={() => repeatMode.set(mode())}
                  >
                    {REPEAT_LABELS[mode()]}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>

            <If when={repeatMode() > 0}>
              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="间隔"
                    value={`每 ${repeatAfter()} ${repeatUnitLabel(repeatMode())}`}
                  />
                }
              >
                <Each of={REPEAT_INTERVAL_CHOICES} key={(n) => n}>
                  {(n) => (
                    <DropdownMenuItem
                      checked={repeatAfter() === n()}
                      onSelect={() => repeatAfter.set(n())}
                    >
                      {`每 ${n()} ${repeatUnitLabel(repeatMode())}`}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>

              <If when={repeatMode() === REPEAT_MODE.WEEKLY}>
                <View class="flex-col gap-[4px] px-[8px] py-[4px]">
                  <Text class="text-[12px] text-muted-foreground">重复星期（不选则按截止日）</Text>
                  <View class="flex-row flex-wrap gap-[4px]">
                    <Each of={WEEKDAY_CHIPS} key={(chip) => chip.bit}>
                      {(chip) => {
                        const active = () => (repeatWeekdays() & chip().bit) !== 0;
                        return (
                          <Button
                            size="xs"
                            accessibilityLabel={`星期${chip().label}`}
                            variant={active() ? "primary" : "default"}
                            selected={active()}
                            onPress={() => toggleRepeatWeekday(chip().bit)}
                          >
                            {chip().label}
                          </Button>
                        );
                      }}
                    </Each>
                  </View>
                </View>
              </If>

              <If when={repeatMode() === REPEAT_MODE.MONTHLY}>
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      label="每月方式"
                      value={
                        repeatMonthMode() === REPEAT_MONTH_MODE.NTH ? "按第 N 个星期" : "按日号"
                      }
                    />
                  }
                >
                  <DropdownMenuItem
                    checked={repeatMonthMode() === REPEAT_MONTH_MODE.DAY}
                    onSelect={() => {
                      repeatMonthMode.set(REPEAT_MONTH_MODE.DAY);
                      repeatNthWeek.set(0);
                      repeatWeekdays.set(0);
                    }}
                  >
                    按日号
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    checked={repeatMonthMode() === REPEAT_MONTH_MODE.NTH}
                    onSelect={() => {
                      repeatMonthMode.set(REPEAT_MONTH_MODE.NTH);
                      if (repeatNthWeek() === 0) repeatNthWeek.set(1);
                      if (repeatWeekdays() === 0) {
                        repeatWeekdays.set(weekdayBitForMs(dueValue() ?? Date.now()));
                      }
                    }}
                  >
                    按第 N 个星期
                  </DropdownMenuItem>
                </DropdownMenu>
                <If when={repeatMonthMode() === REPEAT_MONTH_MODE.NTH}>
                  <DropdownMenu
                    trigger={
                      <FieldTrigger
                        label="第几个"
                        value={nthWeekLabel(repeatNthWeek() || 1) ?? "第 1 个"}
                      />
                    }
                  >
                    <Each of={[1, 2, 3, 4, 5, REPEAT_NTH_LAST]} key={(nth) => nth}>
                      {(nth) => (
                        <DropdownMenuItem
                          checked={(repeatNthWeek() || 1) === nth()}
                          onSelect={() => repeatNthWeek.set(nth())}
                        >
                          {nthWeekLabel(nth()) ?? ""}
                        </DropdownMenuItem>
                      )}
                    </Each>
                  </DropdownMenu>
                  <View class="flex-col gap-[4px] px-[8px] py-[4px]">
                    <Text class="text-[12px] text-muted-foreground">星期几</Text>
                    <View class="flex-row flex-wrap gap-[4px]">
                      <Each of={WEEKDAY_CHIPS} key={(chip) => chip.bit}>
                        {(chip) => {
                          const active = () => repeatWeekdays() === chip().bit;
                          return (
                            <Button
                              size="xs"
                              accessibilityLabel={`每月星期${chip().label}`}
                              variant={active() ? "primary" : "default"}
                              selected={active()}
                              onPress={() => toggleRepeatWeekday(chip().bit)}
                            >
                              {chip().label}
                            </Button>
                          );
                        }}
                      </Each>
                    </View>
                  </View>
                </If>
              </If>

              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="结束"
                    value={
                      repeatEndType() === 0
                        ? "永不结束"
                        : repeatEndType() === 1
                          ? "指定日期"
                          : "指定次数"
                    }
                  />
                }
              >
                <DropdownMenuItem
                  checked={repeatEndType() === 0}
                  onSelect={() => {
                    repeatEndType.set(0);
                    repeatEndParam.set(0);
                  }}
                >
                  永不结束
                </DropdownMenuItem>
                <DropdownMenuItem
                  checked={repeatEndType() === 1}
                  onSelect={() => {
                    repeatEndType.set(1);
                    repeatEndParam.set(todayZero() + 30 * DAY);
                  }}
                >
                  指定日期
                </DropdownMenuItem>
                <DropdownMenuItem
                  checked={repeatEndType() === 2}
                  onSelect={() => {
                    repeatEndType.set(2);
                    repeatEndParam.set(5);
                  }}
                >
                  指定次数
                </DropdownMenuItem>
              </DropdownMenu>
              <If when={repeatEndType() === 1}>
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      label="结束日"
                      value={formatDue(repeatEndParam(), todayZero())}
                    />
                  }
                >
                  <Each of={REPEAT_END_DAY_CHOICES} key={(days) => days}>
                    {(days) => (
                      <DropdownMenuItem
                        checked={repeatEndParam() === todayZero() + days() * DAY}
                        onSelect={() => repeatEndParam.set(todayZero() + days() * DAY)}
                      >
                        {`${days()} 天后`}
                      </DropdownMenuItem>
                    )}
                  </Each>
                </DropdownMenu>
              </If>
              <If when={repeatEndType() === 2}>
                <DropdownMenu
                  trigger={<FieldTrigger label="次数" value={`剩余 ${repeatEndParam()} 次`} />}
                >
                  <Each of={REPEAT_END_COUNT_CHOICES} key={(count) => count}>
                    {(count) => (
                      <DropdownMenuItem
                        checked={repeatEndParam() === count()}
                        onSelect={() => repeatEndParam.set(count())}
                      >
                        {`${count()} 次`}
                      </DropdownMenuItem>
                    )}
                  </Each>
                </DropdownMenu>
              </If>

              <View class="px-[8px] py-[4px]">
                <Checkbox
                  checked={repeatFromDone() === 1}
                  accessibilityLabel="按完成日计算下次"
                  onChange={(e) => repeatFromDone.set(e.checked ? 1 : 0)}
                >
                  按完成日计算下次
                </Checkbox>
              </View>
              <View class="px-[8px] py-[4px] flex-col gap-[2px]">
                <Text class="text-[12px] text-muted-foreground">重复预览</Text>
                <Text class="text-[13px] text-foreground">
                  {repeatLabel(repeatMode(), repeatAfter(), {
                    weekdays: repeatWeekdays(),
                    endType: repeatEndType(),
                    endParam: repeatEndParam(),
                    fromDone: repeatFromDone(),
                    monthMode: repeatMonthMode(),
                    nthWeek: repeatNthWeek(),
                  })}
                </Text>
              </View>
            </If>

            <If when={labels().length > 0}>
              <View class="flex-col gap-[4px]">
                <Text class="px-[4px] text-[12px] text-muted-foreground">标签</Text>
                <View class="flex-row flex-wrap gap-[6px]">
                  <Each of={labels()} key={(label) => label.id}>
                    {(label) => (
                      <Button
                        size="sm"
                        variant={labelIds().includes(label().id) ? "primary" : "default"}
                        accessibilityLabel={`标签 ${label().title}`}
                        selected={labelIds().includes(label().id)}
                        onPress={() => toggleLabel(label().id)}
                      >
                        {label().title}
                      </Button>
                    )}
                  </Each>
                </View>
              </View>
            </If>

            <View class="flex-col gap-[4px]">
              <Text class="px-[4px] text-[12px] text-muted-foreground">子任务</Text>
              <Each of={subtasks()} key={(item, index) => `${item}-${index}`}>
                {(item) => (
                  <View class="h-[28px] flex-row items-center gap-[6px] rounded-[10px] bg-muted/40 px-[8px]">
                    <Text class="flex-1 text-[12px] text-foreground">{item()}</Text>
                    <Button
                      size="xs"
                      variant="ghost"
                      accessibilityLabel={`移除子任务 ${item()}`}
                      onPress={() => removeSubtask(item())}
                    >
                      移除
                    </Button>
                  </View>
                )}
              </Each>
              <View class="flex-row items-center gap-[6px]">
                <TextField
                  size="sm"
                  placeholder="添加子任务"
                  accessibilityLabel="新建子任务"
                  value={subtaskDraft()}
                  onChange={(e) => subtaskDraft.set(e.value)}
                  onSubmit={addSubtask}
                />
                <Button size="sm" onPress={addSubtask}>
                  添加
                </Button>
              </View>
            </View>

            <DropdownMenu
              trigger={
                <FieldTrigger
                  label="提醒"
                  value={remindAt() == null ? "不提醒" : formatDateTime(remindAt()!)}
                />
              }
            >
              <DropdownMenuItem
                checked={remindAt() == null}
                onSelect={() => {
                  remindAt.set(null);
                  remindConstant.set(0);
                }}
              >
                不提醒
              </DropdownMenuItem>
              <If when={reminderGroups().relative.length > 0}>
                <DropdownMenuSeparator />
                <Text class="px-[10px] pb-[2px] text-[12px] text-muted-foreground">
                  结束与截止
                </Text>
                <Each of={reminderGroups().relative} key={(item) => item.key}>
                  {(item) => (
                    <DropdownMenuItem
                      checked={remindAt() === item().value.getTime()}
                      hint={item().hint}
                      onSelect={() => remindAt.set(item().value.getTime())}
                    >
                      {item().label}
                    </DropdownMenuItem>
                  )}
                </Each>
              </If>
              <If when={reminderGroups().general.length > 0}>
                <DropdownMenuSeparator />
                <Each of={reminderGroups().general} key={(item) => item.key}>
                  {(item) => (
                    <DropdownMenuItem
                      checked={remindAt() === item().value.getTime()}
                      hint={item().hint}
                      onSelect={() => remindAt.set(item().value.getTime())}
                    >
                      {item().label}
                    </DropdownMenuItem>
                  )}
                </Each>
              </If>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => remindPickerOpen.set(true)}>
                自定义时间…
              </DropdownMenuItem>
            </DropdownMenu>
            <If when={remindAt() != null}>
              <View class="flex-col gap-[6px] px-[8px]">
                <View class="flex-row items-center gap-[8px] flex-wrap">
                  <Checkbox
                    checked={remindConstant() === 1}
                    accessibilityLabel="持续提醒"
                    onChange={(e) => remindConstant.set(e.checked ? 1 : 0)}
                  >
                    持续提醒
                  </Checkbox>
                  <If when={remindConstant() === 1}>
                    <DropdownMenu
                      trigger={
                        <Button size="xs" accessibilityLabel="提醒间隔">
                          {`间隔 ${remindInterval()} 分钟`}
                        </Button>
                      }
                    >
                      <Each of={REMINDER_INTERVAL_CHOICES} key={(minutes) => minutes}>
                        {(minutes) => (
                          <DropdownMenuItem
                            checked={remindInterval() === minutes()}
                            onSelect={() => remindInterval.set(minutes())}
                          >
                            {`${minutes()} 分钟`}
                          </DropdownMenuItem>
                        )}
                      </Each>
                    </DropdownMenu>
                  </If>
                  <Button
                    size="xs"
                    variant="ghost"
                    accessibilityLabel="删除提醒"
                    onPress={() => {
                      remindAt.set(null);
                      remindConstant.set(0);
                    }}
                  >
                    删除提醒
                  </Button>
                </View>
                <Text class="text-[12px] text-muted-foreground">
                  {remindConstant() === 1
                    ? formatConstantInterval(remindInterval() * 60_000)
                    : "单次提醒"}
                </Text>
              </View>
            </If>

            <If when={formError() !== ""}>
              <Text class="px-[4px] text-[12px] text-destructive">{formError()}</Text>
            </If>
          </View>
        </ScrollArea>
      </Dialog>
      <DatePickerDialog
        open={duePickerOpen()}
        title="选择截止日期"
        testID="new-task-due-picker"
        withTime
        defaultHour={18}
        defaultMinute={0}
        clearable
        value={dueValue()}
        onOpenChange={(open) => duePickerOpen.set(open)}
        onPick={(ms) => {
          dueValue.set(ms);
          dueTouched.set(true);
        }}
      />
      <DatePickerDialog
        open={startPickerOpen()}
        title="选择开始日期"
        testID="new-task-start-picker"
        clearable
        value={startValue()}
        onOpenChange={(open) => startPickerOpen.set(open)}
        onPick={(ms) => {
          startValue.set(ms);
          startTouched.set(true);
        }}
      />
      <DatePickerDialog
        open={remindPickerOpen()}
        title="选择提醒时间"
        testID="new-task-remind-picker"
        withTime
        defaultHour={9}
        defaultMinute={0}
        clearable
        value={remindAt()}
        onOpenChange={(open) => remindPickerOpen.set(open)}
        onPick={(ms) => {
          remindAt.set(ms);
          if (ms == null) remindConstant.set(0);
        }}
      />
      <Dialog
        open={discardOpen()}
        title="放弃这份草稿？"
        summary="标题、描述、子任务、标签等已填写的内容会全部丢失。"
        cancelText="继续编辑"
        confirmText="放弃草稿"
        destructive
        onOpenChange={(e) => {
          if (!e.open) discardOpen.set(false);
        }}
        onConfirm={() => {
          discardOpen.set(false);
          newTaskPresetDue.set(null);
          newTaskOpen.set(false);
        }}
      />
    </>
  );
}


/** 规划今天：core 排程预览 → 勾选 → 写入我的一天/开始时间。 */
export const planDayOpen = signal(false);

export function PlanDayDialog() {
  const selected = linkedSignal<number[]>(() => {
    const plan = dayPlan();
    return plan ? plan.slots.map((slot) => slot.task_id) : [];
  });
  const showPrefs = signal(false);

  effect(() => {
    if (!planDayOpen()) return;
    void loadDayPlanPrefs();
    void loadDayPlan();
  });

  const hm = (minutes: number): string => {
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
  };
  const patchPrefs = async (patch: Record<string, unknown>) => {
    const current = dayPlanPrefs();
    if (!current) return;
    await saveDayPlanPrefs({ ...current, ...patch } as never);
    await loadDayPlan();
  };

  return (
    <Dialog
      open={planDayOpen()}
      title="规划今天"
      cancelText="取消"
      confirmText="应用"
      onOpenChange={(e) => planDayOpen.set(e.open)}
      onConfirm={async () => {
        const plan = dayPlan();
        if (!plan) return;
        const chosen = plan.slots
          .filter((slot) => selected().includes(slot.task_id))
          .map((slot) => ({ task_id: slot.task_id, start_ms: slot.start_ms }));
        await applyDayPlan(plan.day_start_ms, chosen);
        planDayOpen.set(false);
      }}
    >
      <View class="flex-col gap-[8px]">
        <View class="flex-row items-center gap-[8px]">
          <UiText textType="body2" tone="secondary" class="flex-1">
            {planDayCapacityLabel(dayPlan())}
          </UiText>
          <Button size="xs" onPress={() => showPrefs.update((v) => !v)}>
            {showPrefs() ? "收起作息" : "排程作息"}
          </Button>
        </View>
        <UiText textType="footnote2" tone="muted">
          勾选要排入的建议——应用后写入「开始时间 + 我的一天」，不改变截止日期（Ctrl+Z 可撤销）。
        </UiText>
        <If when={showPrefs() && dayPlanPrefs() != null}>
          <View class="flex-col gap-[4px] rounded-[14px] border border-border p-[8px]">
            <DropdownMenu
              trigger={
                <FieldTrigger
                  label="开始"
                  value={hm(dayPlanPrefs()!.work_start_minute)}
                />
              }
            >
              <Each of={DAY_PLAN_TIME_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.work_start_minute === minute()}
                    onSelect={() => void patchPrefs({ work_start_minute: minute() })}
                  >
                    {formatPlanMinutes(minute())}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger label="结束" value={hm(dayPlanPrefs()!.work_end_minute)} />
              }
            >
              <Each of={DAY_PLAN_TIME_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.work_end_minute === minute()}
                    onSelect={() => void patchPrefs({ work_end_minute: minute() })}
                  >
                    {formatPlanMinutes(minute())}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger label="午休始" value={hm(dayPlanPrefs()!.lunch_start_minute)} />
              }
            >
              <Each of={DAY_PLAN_TIME_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.lunch_start_minute === minute()}
                    onSelect={() => void patchPrefs({ lunch_start_minute: minute() })}
                  >
                    {formatPlanMinutes(minute())}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger label="午休止" value={hm(dayPlanPrefs()!.lunch_end_minute)} />
              }
            >
              <Each of={DAY_PLAN_TIME_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.lunch_end_minute === minute()}
                    onSelect={() => void patchPrefs({ lunch_end_minute: minute() })}
                  >
                    {formatPlanMinutes(minute())}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger
                  label="粒度"
                  value={`${dayPlanPrefs()!.granularity_minutes} 分钟`}
                />
              }
            >
              <Each of={DAY_PLAN_GRANULARITY_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.granularity_minutes === minute()}
                    onSelect={() => void patchPrefs({ granularity_minutes: minute() })}
                  >
                    {minute()} 分钟
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger
                  label="时长"
                  value={`${dayPlanPrefs()!.default_task_minutes} 分钟`}
                />
              }
            >
              <Each of={DAY_PLAN_DEFAULT_MINUTES_OPTIONS} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.default_task_minutes === minute()}
                    onSelect={() => void patchPrefs({ default_task_minutes: minute() })}
                  >
                    {minute()} 分钟
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <Checkbox
              checked={dayPlanPrefs()!.include_overdue}
              onChange={(e) => void patchPrefs({ include_overdue: e.checked })}
            >
              包含逾期任务
            </Checkbox>
          </View>
        </If>
        <If when={planDayOverloadWarning(dayPlan()) != null}>
          <View class="rounded-[12px] border border-destructive/40 bg-destructive/5 px-[10px] py-[6px]">
            <Text class="text-[12px] text-destructive">{planDayOverloadWarning(dayPlan())}</Text>
          </View>
        </If>
        <If when={(dayPlan()?.slots.length ?? 0) === 0}>
          <UiText textType="body2" tone="muted">
            {planDayEmptyHint(dayPlan())}
          </UiText>
        </If>
        <ScrollArea class="max-h-[340px]">
          <View class="flex-col gap-[2px]">
          <Each of={dayPlan()?.slots ?? []} key={(slot) => slot.task_id}>
            {(slot) => (
              <View class="min-h-[30px] flex-row items-center gap-[8px] px-[4px] py-[2px]">
                <Checkbox
                  checked={selected().includes(slot().task_id)}
                  onChange={() =>
                    selected.update((rows) =>
                      rows.includes(slot().task_id)
                        ? rows.filter((id) => id !== slot().task_id)
                        : [...rows, slot().task_id],
                    )
                  }
                  accessibilityLabel={`选择 ${slot().title}`}
                />
                <View class="flex-1 min-w-0 flex-col">
                  <Text class="text-[12px] text-foreground line-clamp-1">{slot().title}</Text>
                  <If when={slot().reason !== ""}>
                    <Text class="text-[11px] text-muted-foreground line-clamp-1">
                      {slot().reason}
                    </Text>
                  </If>
                </View>
                <Text class="shrink-0 text-[12px] text-muted-foreground">
                  {formatPlanSlotRange(slot().start_ms, slot().end_ms)}
                </Text>
              </View>
            )}
          </Each>
          </View>
        </ScrollArea>
        <If when={(dayPlan()?.unscheduled.length ?? 0) > 0}>
          <View class="flex-col gap-[2px]">
            <UiText textType="footnote2" tone="muted">
              {dayPlan()!.unscheduled.length} 项未排入
            </UiText>
            <Each of={dayPlan()!.unscheduled} key={(row) => row.task_id}>
              {(row) => (
                <View class="min-h-[24px] flex-row items-center gap-[8px] px-[4px]">
                  <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground line-clamp-1">
                    {row().title}
                  </Text>
                  <If when={row().reason !== ""}>
                    <Text class="shrink-0 text-[11px] text-muted-foreground line-clamp-1">
                      {row().reason}
                    </Text>
                  </If>
                </View>
              )}
            </Each>
          </View>
        </If>
      </View>
    </Dialog>
  );
}

/** 新建项目：标题 + 8 色板。 */
export function NewProjectDialog() {
  const title = linkedSignal(() => {
    newProjectOpen();
    return "";
  });
  const color = linkedSignal(() => {
    newProjectOpen();
    return PROJECT_COLORS[0];
  });

  return (
    <Dialog
      open={newProjectOpen()}
      title="新建项目"
      cancelText="取消"
      confirmText="创建"
      onOpenChange={(e) => newProjectOpen.set(e.open)}
      onConfirm={async () => {
        if (!title().trim()) return;
        if (await createProject(title(), color())) newProjectOpen.set(false);
      }}
    >
      <View class="flex-col gap-[10px]">
        <TextField
          label="名称"
          accessibilityLabel="项目名称"
          value={title()}
          onChange={(e) => title.set(e.value)}
        />
        <View class="flex-col gap-[6px]">
          <UiText textType="body2" tone="secondary">
            颜色
          </UiText>
          <ColorPalette
            value={color()}
            rows={4}
            hueColumns={8}
            showPreview
            showHex
            accessibilityLabel="项目颜色"
            onChange={(e) => color.set(e.value.slice(0, 7))}
          />
        </View>
      </View>
    </Dialog>
  );
}

/** 新建标签：标题 + 8 色板。 */
export function NewLabelDialog() {
  const title = linkedSignal(() => {
    newLabelOpen();
    return "";
  });
  const color = linkedSignal(() => {
    newLabelOpen();
    return PROJECT_COLORS[0];
  });

  return (
    <Dialog
      open={newLabelOpen()}
      title="新建标签"
      cancelText="取消"
      confirmText="创建"
      onOpenChange={(e) => newLabelOpen.set(e.open)}
      onConfirm={async () => {
        if (!title().trim()) return;
        if (await createLabel(title(), color())) newLabelOpen.set(false);
      }}
    >
      <View class="flex-col gap-[10px]">
        <TextField
          label="名称"
          accessibilityLabel="标签名称"
          value={title()}
          onChange={(e) => title.set(e.value)}
        />
        <ColorPalette
          value={color()}
          rows={4}
          hueColumns={8}
          showPreview
          showHex
          accessibilityLabel="标签颜色"
          onChange={(e) => color.set(e.value.slice(0, 7))}
        />
      </View>
    </Dialog>
  );
}

/** 快捷键速查弹层（`?` 键与设置页共用同一份 SHORTCUT_GROUPS）。 */
export function ShortcutHelpDialog() {
  return (
    <Dialog
      open={shortcutHelpOpen()}
      title="快捷键速查"
      cancelText="关闭"
      onOpenChange={(e) => shortcutHelpOpen.set(e.open)}
    >
      <View class="flex-col gap-[8px]">
        <ScrollArea class="max-h-[420px] w-full">
          <View class="flex-col gap-[8px]">
            <Each of={SHORTCUT_GROUPS} key={(group) => group.title}>
              {(group) => (
                <View class="flex-col gap-[4px]">
                  <Text class="text-[12px] font-semibold text-muted-foreground">
                    {group().title}
                  </Text>
                  <Each of={group().items} key={(item) => item.keys}>
                    {(item) => (
                      <View class="h-[28px] flex-row items-center gap-[10px]">
                        <View class="min-w-[132px] shrink-0 rounded-[10px] border border-border bg-muted px-[8px] py-[2px]">
                          <Text class="text-[12px] text-foreground">{item().keys}</Text>
                        </View>
                        <Text class="flex-1 text-[12px] text-foreground">{item().action}</Text>
                      </View>
                    )}
                  </Each>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
        <Text class="text-[12px] text-muted-foreground">{SHORTCUT_PLATFORM_NOTE}</Text>
      </View>
    </Dialog>
  );
}

/** 编辑项目：侧栏右键菜单 / 项目操作入口共用（标题 / 颜色 / 上级文件夹 / 回顾周期）。 */
export function EditProjectDialog() {
  const title = linkedSignal(() => editProjectTarget()?.title ?? "");
  const color = linkedSignal(() => editProjectTarget()?.hex_color ?? PROJECT_COLORS[0]);
  const parentUuid = linkedSignal(() => editProjectTarget()?.parent_uuid ?? null);
  const reviewDays = linkedSignal(() => editProjectTarget()?.review_interval_days ?? null);

  const parentCandidates = () => {
    const editing = editProjectTarget();
    if (!editing) return projects().filter((p) => p.is_archived === 0);
    const scope = projectScopeMap().get(editing.id) ?? [editing.id];
    return projects().filter((p) => p.is_archived === 0 && !scope.includes(p.id));
  };
  const reviewLabel = (days: number | null) => {
    if (days == null || days <= 0) return "关闭";
    if (days === 1) return "每天";
    if (days === 7) return "每周";
    if (days === 14) return "每两周";
    if (days === 30) return "每月";
    return `每 ${days} 天`;
  };

  return (
    <Dialog
      open={editProjectTarget() != null}
      title="编辑项目"
      cancelText="取消"
      confirmText="保存"
      onOpenChange={(e) => {
        if (!e.open) editProjectTarget.set(null);
      }}
      onConfirm={async () => {
        const editing = editProjectTarget();
        if (!editing || !title().trim()) return;
        // 先取值再清空目标：linkedSignal 依赖 editProjectTarget，清空后会立即回到初值。
        const input = {
          title: title().trim(),
          hex_color: color(),
          parent_uuid: parentUuid(),
          review_interval_days: reviewDays(),
        };
        editProjectTarget.set(null);
        await updateProject(editing, input);
      }}
    >
      <View class="flex-col gap-[10px]">
        <TextField
          label="名称"
          accessibilityLabel="编辑项目名称"
          value={title()}
          onChange={(e) => title.set(e.value)}
        />
        <View class="flex-col gap-[6px]">
          <UiText textType="body2" tone="secondary">
            颜色
          </UiText>
          <ColorPalette
            value={color()}
            rows={4}
            hueColumns={8}
            showPreview
            showHex
            accessibilityLabel="编辑项目颜色"
            onChange={(e) => color.set(e.value.slice(0, 7))}
          />
        </View>
        <DropdownMenu
          trigger={
            <FieldTrigger
              label="上级"
              value={
                parentUuid() == null
                  ? "顶层项目"
                  : (projects().find((p) => p.uuid === parentUuid())?.title ?? "顶层项目")
              }
            />
          }
        >
          <DropdownMenuItem checked={parentUuid() == null} onSelect={() => parentUuid.set(null)}>
            顶层项目
          </DropdownMenuItem>
          <Each of={parentCandidates()} key={(project) => project.id}>
            {(project) => (
              <DropdownMenuItem
                checked={parentUuid() === project().uuid}
                onSelect={() => parentUuid.set(project().uuid)}
              >
                {project().title}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
        <DropdownMenu
          trigger={<FieldTrigger label="回顾" value={reviewLabel(reviewDays())} />}
        >
          <DropdownMenuItem checked={reviewDays() == null} onSelect={() => reviewDays.set(null)}>
            关闭回顾
          </DropdownMenuItem>
          <Each of={[1, 7, 14, 30]} key={(days) => days}>
            {(days) => (
              <DropdownMenuItem
                checked={reviewDays() === days()}
                onSelect={() => reviewDays.set(days())}
              >
                {reviewLabel(days())}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>
      </View>
    </Dialog>
  );
}
