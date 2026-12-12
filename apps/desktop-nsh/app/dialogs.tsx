// 新建任务 / 新建项目：miuix Dialog + 字段原语，不手搓弹层。
import { effect, signal, Text, View } from "nsh";
import {
  Button,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  Icon,
  MiuixText,
  TextField,
} from "nsh-miuix";
import {
  activeProjectId,
  createLabel,
  createProject,
  createTask,
  newLabelOpen,
  newProjectOpen,
  newTaskOpen,
  projects,
  selectTask,
  view,
} from "./store";
import { PRIORITY_LABEL } from "./format";

const PROJECT_COLORS = [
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
    <View class="h-[36px] w-full flex-row items-center gap-[8px] px-[8px] rounded-[8px] active:bg-muted">
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

/** 新建任务：标题 + 项目 + 截止 + 优先级。 */
export function NewTaskDialog() {
  const title = signal("");
  const projectId = signal<number | null>(null);
  const dueOffset = signal<number | null>(null);
  const priority = signal(0);

  effect(() => {
    if (!newTaskOpen()) return;
    title.set("");
    projectId.set(view() === "project" ? activeProjectId() : null);
    dueOffset.set(null);
    priority.set(0);
  });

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
          <Text class="px-[4px] text-[11px] text-muted-foreground">截止</Text>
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
      </View>
    </Dialog>
  );
}

/** 新建项目：标题 + 8 色板。 */
export function NewProjectDialog() {
  const title = signal("");
  const color = signal(PROJECT_COLORS[0]);

  effect(() => {
    if (!newProjectOpen()) return;
    title.set("");
    color.set(PROJECT_COLORS[0]);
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
          <MiuixText textType="body2" tone="secondary">
            颜色
          </MiuixText>
          <View class="flex-row gap-[8px]">
            <Each of={PROJECT_COLORS} key={(hex) => hex}>
              {(hex) => (
                <View
                  class={
                    color() === hex()
                      ? "w-[24px] h-[24px] rounded-full border-[3px] border-foreground"
                      : "w-[24px] h-[24px] rounded-full"
                  }
                  style={{ backgroundColor: hex() }}
                  onPress={() => color.set(hex())}
                />
              )}
            </Each>
          </View>
        </View>
      </View>
    </Dialog>
  );
}

/** 新建标签：标题 + 8 色板。 */
export function NewLabelDialog() {
  const title = signal("");
  const color = signal(PROJECT_COLORS[0]);

  effect(() => {
    if (!newLabelOpen()) return;
    title.set("");
    color.set(PROJECT_COLORS[0]);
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
        <View class="flex-row gap-[8px]">
          <Each of={PROJECT_COLORS} key={(hex) => hex}>
            {(hex) => (
              <View
                class={
                  color() === hex()
                    ? "w-[24px] h-[24px] rounded-full border-[3px] border-foreground"
                    : "w-[24px] h-[24px] rounded-full"
                }
                style={{ backgroundColor: hex() }}
                onPress={() => color.set(hex())}
              />
            )}
          </Each>
        </View>
      </View>
    </Dialog>
  );
}
