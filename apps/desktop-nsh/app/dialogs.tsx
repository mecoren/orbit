// 新建任务 / 新建项目：app/kit 的 Dialog + 字段原语，不手搓弹层。
import { effect, linkedSignal, signal, Text, View } from "nsh";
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
import { DAY, formatDateTime, formatDueTime, parseLocalDateTime, PRIORITY_LABEL } from "./format";
import { parseQuickInput } from "./nlp";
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
    <View class="h-[36px] w-full flex-row items-center gap-[8px] px-[10px] rounded-[14px] active:bg-muted">
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

/** 新建任务：标题（支持 NLP 快捷语法）+ 描述 + 模板 + 项目 + 开始/截止 + 优先级 + 时长 + 重复 + 标签 + 提醒。 */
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
  const projectId = linkedSignal<number | null>(() => {
    if (!newTaskOpen()) return null;
    return view() === "project" ? activeProjectId() : null;
  });
  const projectTouched = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const startOffset = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const dueOffset = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const customDue = linkedSignal(() => {
    if (!newTaskOpen()) return "";
    const preset = newTaskPresetDue();
    if (preset != null) return formatDateTime(preset);
    const viewDue = viewDefaultDueMs(view());
    return viewDue != null ? formatDateTime(viewDue) : "";
  });
  const dueTouched = linkedSignal(() => {
    newTaskOpen();
    return false;
  });
  const priority = linkedSignal(() => {
    newTaskOpen();
    return 0;
  });
  const durationChoice = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const repeatMode = linkedSignal(() => {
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
  const templateSubtasks = linkedSignal<string[]>(() => {
    newTaskOpen();
    return [];
  });
  const remindChoice = linkedSignal(() => {
    newTaskOpen();
    return 0;
  });

  const toggleLabel = (id: number) => {
    labelIds.update((list) =>
      list.includes(id) ? list.filter((item) => item !== id) : [...list, id],
    );
  };

  const applyTemplate = (id: number | null) => {
    templateId.set(id);
    if (id == null) {
      templateSubtasks.set([]);
      return;
    }
    const template = templates().find((row) => row.id === id);
    if (!template) return;
    const payload = parseTemplate(template);
    title.set(payload.title ?? template.name);
    if (payload.notes != null) description.set(payload.notes);
    priority.set(payload.priority ?? 0);
    dueOffset.set(payload.due_offset_days ?? null);
    templateSubtasks.set(payload.subtasks ?? []);
  };

  const submit = async () => {
    const rawTitle = title();
    const parsed = parseQuickInput(rawTitle, {
      projects: projects().map((p) => ({ id: p.id, title: p.title })),
      labels: labels().map((l) => ({ id: l.id, title: l.title })),
      now: new Date(),
    });
    const finalTitle = parsed.title.trim() || rawTitle.trim();
    if (!finalTitle) return;
    let due: number | null = null;
    if (dueOffset() != null) {
      due = new Date(todayZero() + dueOffset()! * DAY).setHours(18, 0, 0, 0);
    } else if (dueTouched() && customDue().trim() !== "") {
      due = parseLocalDateTime(customDue());
    } else if (parsed.dueDate != null) {
      due = parsed.dueHasTime
        ? parsed.dueDate.getTime()
        : new Date(parsed.dueDate).setHours(18, 0, 0, 0);
    } else if (customDue().trim() !== "") {
      due = parseLocalDateTime(customDue());
    } else {
      due = viewDefaultDueMs(view());
    }
    const start =
      startOffset() == null ? null : new Date(todayZero() + startOffset()! * DAY).setHours(9, 0, 0, 0);
    const chosenRepeat = repeatMode() > 0 ? repeatMode() : (parsed.repeat?.mode ?? 0);
    const mergedLabels = [...new Set([...labelIds(), ...parsed.labelIds])];
    const created = await createTask({
      title: finalTitle,
      description: description().trim() || null,
      project_id: projectTouched() ? projectId() : (parsed.projectId ?? projectId()),
      start_date: start,
      due_date: due,
      priority: priority() > 0 ? priority() : parsed.priority,
      duration_minutes: durationChoice() ?? parsed.durationMinutes,
      repeat_mode: chosenRepeat,
      repeat_after: parsed.repeat?.after ?? 1,
      repeat_weekdays: chosenRepeat === parsed.repeat?.mode ? (parsed.repeat?.weekdays ?? 0) : 0,
      my_day_date: view() === "myday" ? todayZero() : null,
      is_favorite: view() === "favorite" ? 1 : undefined,
      label_ids: mergedLabels,
    });
    if (created) {
      for (const subtaskTitle of templateSubtasks()) {
        try {
          await request("subtask.create", { task_id: created.id, title: subtaskTitle });
        } catch {
          // 单个子任务失败不阻断任务创建
        }
      }
      if (remindChoice() === 1) {
        await addReminder(created.id, Date.now() + 3_600_000);
      } else if (remindChoice() === 2) {
        const date = new Date(todayZero());
        date.setHours(18, 0, 0, 0);
        await addReminder(created.id, date.getTime());
      } else if (remindChoice() === 3) {
        const date = new Date(todayZero() + DAY);
        date.setHours(9, 0, 0, 0);
        await addReminder(created.id, date.getTime());
      }
      newTaskPresetDue.set(null);
      newTaskOpen.set(false);
      selectTask(created.id);
    }
  };

  return (
    <Dialog
      open={newTaskOpen()}
      title="新建任务"
      cancelText="取消"
      confirmText="创建"
      onOpenChange={(e) => {
        newTaskOpen.set(e.open);
        if (!e.open) newTaskPresetDue.set(null);
      }}
      onConfirm={submit}
    >
      <ScrollArea class="max-h-[420px] w-full">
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

          <TextField
            label="描述"
            accessibilityLabel="任务描述"
            placeholder="补充说明（可选）"
            multiline
            value={description()}
            onChange={(e) => description.set(e.value)}
          />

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
              <DropdownMenuItem checked={templateId() == null} onSelect={() => applyTemplate(null)}>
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
            trigger={
              <FieldTrigger
                label="项目"
                value={
                  projectId() == null
                    ? "收件箱"
                    : projects().find((project) => project.id === projectId())?.title ?? "收件箱"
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

          <View class="flex-col gap-[4px]">
            <Text class="px-[4px] text-[12px] text-muted-foreground">开始</Text>
            <View class="flex-row gap-[6px]">
              <Button
                size="sm"
                variant={startOffset() == null ? "primary" : "default"}
                onPress={() => startOffset.set(null)}
              >
                无
              </Button>
              <Button
                size="sm"
                variant={startOffset() === 0 ? "primary" : "default"}
                onPress={() => startOffset.set(0)}
              >
                今天
              </Button>
              <Button
                size="sm"
                variant={startOffset() === 1 ? "primary" : "default"}
                onPress={() => startOffset.set(1)}
              >
                明天
              </Button>
            </View>
          </View>

          <View class="flex-col gap-[4px]">
            <Text class="px-[4px] text-[12px] text-muted-foreground">截止</Text>
            <View class="flex-row gap-[6px]">
              <Button
                size="sm"
                variant={dueOffset() == null ? "primary" : "default"}
                onPress={() => dueOffset.set(null)}
              >
                无
              </Button>
              <Button
                size="sm"
                variant={dueOffset() === 0 ? "primary" : "default"}
                onPress={() => dueOffset.set(0)}
              >
                今天
              </Button>
              <Button
                size="sm"
                variant={dueOffset() === 1 ? "primary" : "default"}
                onPress={() => dueOffset.set(1)}
              >
                明天
              </Button>
              <Button
                size="sm"
                variant={dueOffset() === 7 ? "primary" : "default"}
                onPress={() => dueOffset.set(7)}
              >
                下周
              </Button>
            </View>
            <View class="mt-[2px]">
              <TextField
                size="sm"
                placeholder="自定义 YYYY-MM-DD HH:mm"
                accessibilityLabel="自定义截止时间"
                value={customDue()}
                onChange={(e) => {
                  customDue.set(e.value);
                  dueTouched.set(true);
                }}
              />
            </View>
          </View>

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
            <View class="flex-row gap-[6px]">
              <Button
                size="sm"
                variant={durationChoice() == null ? "primary" : "default"}
                onPress={() => durationChoice.set(null)}
              >
                无
              </Button>
              <Each of={[30, 60, 120]} key={(mins) => mins}>
                {(mins) => (
                  <Button
                    size="sm"
                    variant={durationChoice() === mins() ? "primary" : "default"}
                    onPress={() => durationChoice.set(mins())}
                  >
                    {mins() >= 60 ? `${mins() / 60} 小时` : `${mins()} 分钟`}
                  </Button>
                )}
              </Each>
            </View>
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

          <DropdownMenu
            trigger={
              <FieldTrigger
                label="提醒"
                value={
                  remindChoice() === 0
                    ? "不提醒"
                    : remindChoice() === 1
                      ? "1 小时后"
                      : remindChoice() === 2
                        ? "今天 18:00"
                        : "明天 09:00"
                }
              />
            }
          >
            <DropdownMenuItem checked={remindChoice() === 0} onSelect={() => remindChoice.set(0)}>
              不提醒
            </DropdownMenuItem>
            <DropdownMenuItem checked={remindChoice() === 1} onSelect={() => remindChoice.set(1)}>
              1 小时后
            </DropdownMenuItem>
            <DropdownMenuItem checked={remindChoice() === 2} onSelect={() => remindChoice.set(2)}>
              今天 18:00
            </DropdownMenuItem>
            <DropdownMenuItem checked={remindChoice() === 3} onSelect={() => remindChoice.set(3)}>
              明天 09:00
            </DropdownMenuItem>
          </DropdownMenu>
        </View>
      </ScrollArea>
    </Dialog>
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
            {dayPlan()
              ? `可用 ${dayPlan()!.capacity_minutes} 分钟 · 负载 ${dayPlan()!.load_minutes} 分钟${
                  dayPlan()!.overloaded ? " · 已超载" : ""
                }`
              : "正在计算…"}
          </UiText>
          <Button size="xs" onPress={() => showPrefs.update((v) => !v)}>
            {showPrefs() ? "收起作息" : "排程作息"}
          </Button>
        </View>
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
              <Each of={[7 * 60, 8 * 60, 9 * 60, 10 * 60]} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.work_start_minute === minute()}
                    onSelect={() => void patchPrefs({ work_start_minute: minute() })}
                  >
                    {hm(minute())}
                  </DropdownMenuItem>
                )}
              </Each>
            </DropdownMenu>
            <DropdownMenu
              trigger={
                <FieldTrigger label="结束" value={hm(dayPlanPrefs()!.work_end_minute)} />
              }
            >
              <Each of={[17 * 60, 18 * 60, 19 * 60, 20 * 60, 21 * 60]} key={(minute) => minute}>
                {(minute) => (
                  <DropdownMenuItem
                    checked={dayPlanPrefs()!.work_end_minute === minute()}
                    onSelect={() => void patchPrefs({ work_end_minute: minute() })}
                  >
                    {hm(minute())}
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
              <Each of={[15, 30, 60]} key={(minute) => minute}>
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
              <Each of={[15, 30, 45, 60, 90]} key={(minute) => minute}>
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
        <If when={dayPlan()?.slots.length === 0}>
          <UiText textType="body2" tone="muted">
            今天没有可排的任务
          </UiText>
        </If>
        <ScrollArea class="max-h-[340px]">
          <View class="flex-col gap-[2px]">
          <Each of={dayPlan()?.slots ?? []} key={(slot) => slot.task_id}>
            {(slot) => (
              <View class="h-[30px] flex-row items-center gap-[8px] px-[4px]">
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
                <Text class="flex-1 text-[12px] text-foreground">{slot().title}</Text>
                <Text class="text-[12px] text-muted-foreground">
                  {formatDueTime(slot().start_ms)}
                </Text>
              </View>
            )}
          </Each>
          </View>
        </ScrollArea>
        <If when={(dayPlan()?.unscheduled.length ?? 0) > 0}>
          <UiText textType="footnote2" tone="muted">
            {dayPlan()!.unscheduled.length} 项未排入（容量不足或无可排时段）
          </UiText>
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
        await createProject(title(), color());
        newProjectOpen.set(false);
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
        await createLabel(title(), color());
        newLabelOpen.set(false);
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
