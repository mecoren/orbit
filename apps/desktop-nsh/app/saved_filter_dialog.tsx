// 保存筛选器共享编辑/删除弹层（设置页 / 侧栏筛选行 / 列表过滤菜单共用）：
// 对齐 Tauri saved-filter-dialog 的预填、损坏条件禁写、日期校验与删除确认；
// 草稿打开时一次性从 store 捕获，提交成功才关闭，失败保留用户输入允许重试。
import { signal, Text, View } from "nsh";
import {
  Button,
  Checkbox,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  Icon,
  PreferenceSwitch,
  ScrollArea,
  TextField,
  UiText,
} from "./kit";
import { buildFilterConditions, parseDateInputMs } from "./filterform";
import { PRIORITY_LABEL } from "./format";
import {
  closeSavedFilterDelete,
  closeSavedFilterEditor,
  deleteSavedFilter,
  labels,
  projects,
  saveSavedFilter,
  savedFilterDeleteTarget,
  savedFilterEditor,
} from "./store";

function FormRow(props: { title: string; summary?: string; children?: unknown }) {
  return (
    <View class="min-h-[52px] py-[6px] flex-row items-center gap-[10px] px-[10px]">
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[14px] text-foreground">{props.title}</Text>
        <If when={props.summary != null}>
          <Text class="text-[12px] text-muted-foreground">{props.summary}</Text>
        </If>
      </View>
      {props.children as never}
    </View>
  );
}

function msToDateText(ms: number | null | undefined): string {
  if (ms == null) return "";
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function SavedFilterEditorDialog() {
  const initial = savedFilterEditor();
  const initialConditions = initial?.conditions ?? {};
  const editingId = signal<number | null>(initial?.id ?? null);
  const name = signal(initial?.name ?? "");
  const status = signal<"pending" | "doing" | "done" | "">(initialConditions.status ?? "");
  const priorityMin = signal(initialConditions.priority_min ?? 0);
  const dueWithin = signal(initialConditions.due_within_days ?? 0);
  const overdue = signal(initialConditions.due_overdue === true);
  const favoriteOnly = signal(initialConditions.favorite_only === true);
  const projectIds = signal<number[]>([...(initialConditions.project_ids ?? [])]);
  const labelIds = signal<number[]>([...(initialConditions.label_ids ?? [])]);
  const hasReminder = signal<"" | "yes" | "no">(
    initialConditions.has_reminder == null
      ? ""
      : initialConditions.has_reminder
        ? "yes"
        : "no",
  );
  const hasAttachment = signal<"" | "yes" | "no">(
    initialConditions.has_attachment == null
      ? ""
      : initialConditions.has_attachment
        ? "yes"
        : "no",
  );
  const hasOpenSubtask = signal<"" | "yes" | "no">(
    initialConditions.has_open_subtask == null
      ? ""
      : initialConditions.has_open_subtask
        ? "yes"
        : "no",
  );
  const dueFromText = signal(msToDateText(initialConditions.due_from));
  const dueUntilText = signal(msToDateText(initialConditions.due_until));
  const createdFromText = signal(msToDateText(initialConditions.created_from));
  const doneFromText = signal(msToDateText(initialConditions.done_from));
  const conditionsBroken = signal(initial?.conditionsBroken === true);
  const formError = signal("");
  const submitting = signal(false);

  const dueRangeInvalid = () => {
    const from = parseDateInputMs(dueFromText()).value;
    const until = parseDateInputMs(dueUntilText()).value;
    return from != null && until != null && from >= until;
  };
  const triRule = (value: "" | "yes" | "no"): boolean | undefined =>
    value === "" ? undefined : value === "yes";
  const toggleLabel = (id: number) => {
    labelIds.update((list) =>
      list.includes(id) ? list.filter((row) => row !== id) : [...list, id],
    );
  };
  const toggleProject = (id: number) => {
    projectIds.update((list) =>
      list.includes(id) ? list.filter((row) => row !== id) : [...list, id],
    );
  };

  const submit = async () => {
    if (submitting()) return;
    if (conditionsBroken()) {
      formError.set("筛选条件数据损坏，已禁止保存；请删除后重新创建该筛选器");
      return;
    }
    if (!name().trim()) {
      formError.set("请填写筛选器名称");
      return;
    }
    const dueFrom = parseDateInputMs(dueFromText());
    const dueUntil = parseDateInputMs(dueUntilText());
    const createdFrom = parseDateInputMs(createdFromText());
    const doneFrom = parseDateInputMs(doneFromText());
    if (dueFrom.invalid || dueUntil.invalid || createdFrom.invalid || doneFrom.invalid) {
      formError.set("日期格式无效，请填写 YYYY-MM-DD（例如 2026-12-31）");
      return;
    }
    if (dueFrom.value != null && dueUntil.value != null && dueFrom.value >= dueUntil.value) {
      formError.set("截止区间起始不早于结束，该维度恒无命中（左闭右开）");
      return;
    }
    const conditions = buildFilterConditions({
      status: status(),
      priorityMin: priorityMin(),
      dueWithinDays: dueWithin(),
      overdueOnly: overdue(),
      favoriteOnly: favoriteOnly(),
      projectIds: projectIds(),
      labelIds: labelIds(),
      hasReminder: triRule(hasReminder()) ?? null,
      hasAttachment: triRule(hasAttachment()) ?? null,
      hasOpenSubtask: triRule(hasOpenSubtask()) ?? null,
      dueFrom: dueFrom.value,
      dueUntil: dueUntil.value,
      createdFrom: createdFrom.value,
      doneFrom: doneFrom.value,
    });
    formError.set("");
    submitting.set(true);
    const ok = await saveSavedFilter({ id: editingId() ?? undefined, name: name(), conditions });
    submitting.set(false);
    if (ok) closeSavedFilterEditor();
  };

  return (
    <Dialog
      open
      testID="saved-filter-dialog"
      title={editingId() == null ? "新建筛选器" : "编辑筛选器"}
      cancelText="取消"
      confirmText="保存"
      onOpenChange={(e) => {
        if (!e.open) {
          formError.set("");
          closeSavedFilterEditor();
        }
      }}
      onCancel={() => {
        formError.set("");
        closeSavedFilterEditor();
      }}
      onConfirm={() => void submit()}
    >
      <ScrollArea class="max-h-[420px] w-full">
        <View class="flex-col gap-[8px]">
          <If when={conditionsBroken()}>
            <Text class="px-[2px] text-[12px] text-destructive">
              该筛选器的条件数据已损坏。为避免用空条件覆盖原设置，已禁止保存；请删除后重新创建。
            </Text>
          </If>
          <TextField label="名称" value={name()} onChange={(e) => name.set(e.value)} />
          <DropdownMenu
            trigger={
              <FormRow
                title="状态"
                summary={
                  status() === ""
                    ? "不限"
                    : status() === "pending"
                      ? "待办"
                      : status() === "doing"
                        ? "进行中"
                        : "已完成"
                }
              >
                <Icon name="ChevronRight" size="xs" />
              </FormRow>
            }
          >
            <DropdownMenuItem checked={status() === ""} onSelect={() => status.set("")}>
              不限
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "pending"} onSelect={() => status.set("pending")}>
              待办
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "doing"} onSelect={() => status.set("doing")}>
              进行中
            </DropdownMenuItem>
            <DropdownMenuItem checked={status() === "done"} onSelect={() => status.set("done")}>
              已完成
            </DropdownMenuItem>
          </DropdownMenu>
          <DropdownMenu
            trigger={
              <FormRow title="最低优先级" summary={PRIORITY_LABEL[priorityMin()]}>
                <Icon name="ChevronRight" size="xs" />
              </FormRow>
            }
          >
            <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
              {(level) => (
                <DropdownMenuItem
                  checked={priorityMin() === level()}
                  onSelect={() => priorityMin.set(level())}
                >
                  {PRIORITY_LABEL[level()]}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <DropdownMenu
            trigger={
              <FormRow
                title="截止范围"
                summary={dueWithin() === 0 ? "不限" : `${dueWithin()} 天内`}
              >
                <Icon name="ChevronRight" size="xs" />
              </FormRow>
            }
          >
            <Each of={[0, 1, 3, 7, 14, 30]} key={(days) => days}>
              {(days) => (
                <DropdownMenuItem
                  checked={dueWithin() === days()}
                  onSelect={() => {
                    dueWithin.set(days());
                    if (days() > 0) {
                      overdue.set(false);
                      dueFromText.set("");
                      dueUntilText.set("");
                    }
                  }}
                >
                  {days() === 0 ? "不限" : `${days()} 天内`}
                </DropdownMenuItem>
              )}
            </Each>
          </DropdownMenu>
          <View class="flex-col gap-[4px]">
            <UiText textType="body2">项目（可多选）</UiText>
            <Each of={projects()} key={(project) => project.id}>
              {(project) => (
                <Checkbox
                  checked={projectIds().includes(project().id)}
                  accessibilityLabel={`筛选项目 ${project().title}`}
                  onChange={() => toggleProject(project().id)}
                >
                  {project().title}
                </Checkbox>
              )}
            </Each>
          </View>
          <PreferenceSwitch
            title="仅逾期"
            checked={overdue()}
            onChange={(e) => {
              overdue.set(e.checked);
              if (e.checked) {
                dueWithin.set(0);
                dueFromText.set("");
                dueUntilText.set("");
              }
            }}
          />
          <PreferenceSwitch
            title="仅收藏"
            checked={favoriteOnly()}
            onChange={(e) => favoriteOnly.set(e.checked)}
          />
          <Each
            of={[
              {
                title: "有提醒",
                value: hasReminder,
                set: (v: "" | "yes" | "no") => hasReminder.set(v),
              },
              {
                title: "有附件",
                value: hasAttachment,
                set: (v: "" | "yes" | "no") => hasAttachment.set(v),
              },
              {
                title: "有未完成子任务",
                value: hasOpenSubtask,
                set: (v: "" | "yes" | "no") => hasOpenSubtask.set(v),
              },
            ]}
            key={(item) => item.title}
          >
            {(item) => (
              <DropdownMenu
                trigger={
                  <FormRow
                    title={item().title}
                    summary={
                      item().value() === ""
                        ? "不限"
                        : item().value() === "yes"
                          ? "仅有"
                          : "仅无"
                    }
                  >
                    <Icon name="ChevronRight" size="xs" />
                  </FormRow>
                }
              >
                <DropdownMenuItem checked={item().value() === ""} onSelect={() => item().set("")}>
                  不限
                </DropdownMenuItem>
                <DropdownMenuItem checked={item().value() === "yes"} onSelect={() => item().set("yes")}>
                  仅有
                </DropdownMenuItem>
                <DropdownMenuItem checked={item().value() === "no"} onSelect={() => item().set("no")}>
                  仅无
                </DropdownMenuItem>
              </DropdownMenu>
            )}
          </Each>
          <View class="flex-row items-center justify-between px-[2px]">
            <UiText textType="body2">日期范围（YYYY-MM-DD，留空不限）</UiText>
            <If when={dueFromText().trim() !== "" || dueUntilText().trim() !== ""}>
              <Button
                size="xs"
                onPress={() => {
                  dueFromText.set("");
                  dueUntilText.set("");
                  formError.set("");
                }}
              >
                清除截止区间
              </Button>
            </If>
          </View>
          <View class="flex-row flex-wrap gap-[6px]">
            <View class="w-[48%]">
              <TextField
                label="截止起（YYYY-MM-DD）"
                size="sm"
                value={dueFromText()}
                onChange={(e) => {
                  dueFromText.set(e.value);
                  formError.set("");
                  if (e.value.trim() !== "") {
                    overdue.set(false);
                    dueWithin.set(0);
                  }
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="截止止（不含当日）"
                size="sm"
                value={dueUntilText()}
                onChange={(e) => {
                  dueUntilText.set(e.value);
                  formError.set("");
                  if (e.value.trim() !== "") {
                    overdue.set(false);
                    dueWithin.set(0);
                  }
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="创建起（YYYY-MM-DD）"
                size="sm"
                value={createdFromText()}
                onChange={(e) => {
                  createdFromText.set(e.value);
                  formError.set("");
                }}
              />
            </View>
            <View class="w-[48%]">
              <TextField
                label="完成起（YYYY-MM-DD）"
                size="sm"
                value={doneFromText()}
                onChange={(e) => {
                  doneFromText.set(e.value);
                  formError.set("");
                }}
              />
            </View>
          </View>
          <If when={dueRangeInvalid()}>
            <Text class="px-[2px] text-[12px] text-destructive">
              截止区间起始不早于结束，该维度恒无命中（左闭右开）
            </Text>
          </If>
          <If when={formError() !== ""}>
            <Text class="px-[2px] text-[12px] text-destructive">{formError()}</Text>
          </If>
          <View class="flex-col gap-[4px]">
            <UiText textType="body2">标签（可多选）</UiText>
            <Each of={labels()} key={(label) => label.id}>
              {(label) => (
                <Checkbox
                  checked={labelIds().includes(label().id)}
                  accessibilityLabel={`筛选标签 ${label().title}`}
                  onChange={() => toggleLabel(label().id)}
                >
                  {label().title}
                </Checkbox>
              )}
            </Each>
          </View>
        </View>
      </ScrollArea>
    </Dialog>
  );
}

export function SavedFilterDeleteDialog() {
  const target = savedFilterDeleteTarget();
  if (target == null) return null;
  return (
    <Dialog
      open
      testID="saved-filter-delete-dialog"
      title="删除筛选器"
      summary={`确定要删除「${target.name}」吗？删除后将从侧栏移除。`}
      cancelText="取消"
      confirmText="删除"
      destructive
      onOpenChange={(e) => {
        if (!e.open) closeSavedFilterDelete();
      }}
      onCancel={() => closeSavedFilterDelete()}
      onConfirm={() => {
        const current = savedFilterDeleteTarget();
        closeSavedFilterDelete();
        if (current) void deleteSavedFilter(current.id);
      }}
    />
  );
}
