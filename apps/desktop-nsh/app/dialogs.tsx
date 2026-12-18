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
  dayPlan,
  loadDayPlan,
  loadDayPlanPrefs,
  newLabelOpen,
  newProjectOpen,
  newTaskOpen,
  parseTemplate,
  projects,
  selectTask,
  shortcutHelpOpen,
  templates,
  todayZero,
  view,
} from "./store";
import { DAY, formatDueTime, PRIORITY_LABEL } from "./format";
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

/** 新建任务：标题 + 模板 + 项目 + 截止 + 优先级 + 提醒。 */
export function NewTaskDialog() {
  // 打开弹层时重置草稿：linkedSignal 随 newTaskOpen 变化重算，用户编辑后保持到下一次切换。
  const title = linkedSignal(() => {
    newTaskOpen();
    return "";
  });
  const projectId = linkedSignal<number | null>(() => {
    if (!newTaskOpen()) return null;
    return view() === "project" ? activeProjectId() : null;
  });
  const dueOffset = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const priority = linkedSignal(() => {
    newTaskOpen();
    return 0;
  });
  const templateId = linkedSignal<number | null>(() => {
    newTaskOpen();
    return null;
  });
  const remindChoice = linkedSignal(() => {
    newTaskOpen();
    return 0;
  });

  const applyTemplate = (id: number | null) => {
    templateId.set(id);
    if (id == null) return;
    const template = templates().find((row) => row.id === id);
    if (!template) return;
    const payload = parseTemplate(template);
    title.set(payload.title ?? template.name);
    priority.set(payload.priority ?? 0);
    dueOffset.set(payload.due_offset_days ?? null);
  };

  const submit = async () => {
    const withDue = dueOffset();
    const due =
      withDue == null
        ? null
        : new Date(
            new Date().setHours(0, 0, 0, 0) + withDue * 86_400_000,
          ).setHours(18, 0, 0, 0);
    const created = await createTask({
      title: title(),
      project_id: projectId(),
      due_date: due,
      priority: priority(),
    });
    if (created) {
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
      onOpenChange={(e) => newTaskOpen.set(e.open)}
      onConfirm={submit}
    >
      <View class="flex-col gap-[8px]">
        <TextField
          label="标题"
          testID="new-task-title"
          accessibilityLabel="任务标题"
          value={title()}
          onChange={(e) => title.set(e.value)}
          onSubmit={() => void submit()}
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
          <DropdownMenuItem onSelect={() => projectId.set(null)}>收件箱</DropdownMenuItem>
          <DropdownMenuSeparator />
          <Each of={projects()} key={(project) => project.id}>
            {(project) => (
              <DropdownMenuItem
                checked={projectId() === project().id}
                onSelect={() => projectId.set(project().id)}
              >
                {project().title}
              </DropdownMenuItem>
            )}
          </Each>
        </DropdownMenu>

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

  effect(() => {
    if (!planDayOpen()) return;
    void loadDayPlanPrefs();
    void loadDayPlan();
  });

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
        <UiText textType="body2" tone="secondary">
          {dayPlan()
            ? `可用 ${dayPlan()!.capacity_minutes} 分钟 · 负载 ${dayPlan()!.load_minutes} 分钟${
                dayPlan()!.overloaded ? " · 已超载" : ""
              }`
            : "正在计算…"}
        </UiText>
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
        <Text class="text-[12px] text-muted-foreground">{SHORTCUT_PLATFORM_NOTE}</Text>
      </View>
    </Dialog>
  );
}
