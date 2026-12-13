// 右侧详情面板：字段编辑、子任务、评论、标签与删除确认。
import { effect, signal, Text, View, windowSize } from "nsh";
import {
  Button,
  Checkbox,
  Dialog,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuSeparator,
  HorizontalDivider,
  Icon,
  IconButton,
  MiuixText,
  ScrollArea,
  SmallTitle,
  TextField,
} from "nsh-miuix";
import {
  addAttachment,
  addComment,
  addReminder,
  addSubtask,
  attachments,
  detail,
  labels,
  loadAttachments,
  patchTask,
  projects,
  quickDue,
  removeAttachment,
  removeReminder,
  REPEAT_LABELS,
  selectTask,
  setRepeat,
  setStartDate,
  toggleLabel,
  toggleSubtask,
  toggleTask,
  todayZero,
  deleteComment,
  deleteSubtask,
  deleteTask,
  duplicateTask,
  formatBytes,
} from "./store";
import type { Label, Subtask, TaskDetail, Comment } from "./types";
import {
  formatDateTime,
  formatDue,
  formatDueTime,
  isOverdue,
  PRIORITY_COLOR,
  PRIORITY_LABEL,
  DAY,
} from "./format";

function FieldTrigger(props: { label: string; value: string }) {
  return (
    <View class="h-[36px] w-full flex-row items-center gap-[8px] px-[8px] rounded-[8px] active:bg-muted">
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

function Meta(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center gap-[8px] px-[8px] h-[28px]">
      <Text class="w-[52px] text-[11px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[11px] text-muted-foreground">{props.value}</Text>
    </View>
  );
}

function SubtaskRow(props: { subtask: Subtask }) {
  return (
    <View class="h-[30px] flex-row items-center gap-[8px] px-[4px] rounded-[8px] active:bg-muted">
      <Checkbox
        checked={props.subtask.done !== 0}
        onChange={() => toggleSubtask(props.subtask)}
        accessibilityLabel={`完成子任务 ${props.subtask.title}`}
      />
      <Text
        class={
          props.subtask.done !== 0
            ? "flex-1 text-[12px] text-muted-foreground line-through"
            : "flex-1 text-[12px] text-foreground"
        }
      >
        {props.subtask.title}
      </Text>
      <IconButton
        icon="Delete"
        size="xs"
        accessibilityLabel="删除子任务"
        onPress={() => deleteSubtask(props.subtask)}
      />
    </View>
  );
}

function CommentRow(props: { comment: Comment }) {
  return (
    <View class="flex-row items-start gap-[8px] px-[4px] py-[4px]">
      <View class="flex-1 flex-col gap-[2px]">
        <Text class="text-[12px] text-foreground">{props.comment.content}</Text>
        <Text class="text-[10px] text-muted-foreground">
          {formatDateTime(props.comment.created_at)}
        </Text>
      </View>
      <IconButton
        icon="Delete"
        size="xs"
        accessibilityLabel="删除评论"
        onPress={() => deleteComment(props.comment)}
      />
    </View>
  );
}

function LabelToggle(props: { task: TaskDetail; label: Label; checked: boolean }) {
  return (
    <Checkbox
      checked={props.checked}
      onChange={() => toggleLabel(props.task, props.label)}
    >
      {props.label.title}
    </Checkbox>
  );
}

/** 348 宽详情面板；未选中任务时显示占位。 */
export function DetailPanel() {
  const titleDraft = signal("");
  const subtaskDraft = signal("");
  const commentDraft = signal("");
  const descriptionDraft = signal("");
  const labelsOpen = signal(false);
  const descriptionOpen = signal(false);
  const confirmDelete = signal(false);

  effect(() => {
    const current = detail();
    if (current) {
      titleDraft.set(current.title);
      descriptionDraft.set(current.description ?? "");
      void loadAttachments(current.id);
    } else {
      titleDraft.set("");
      descriptionDraft.set("");
    }
  });

  const wide = () => windowSize().width >= 760;

  return (
    <View
      class={
        wide()
          ? "w-[348px] h-full shrink-0 flex-col bg-card border-l border-border"
          : "flex-1 min-h-0 flex-col bg-card"
      }
    >
      <View class="h-[40px] w-full shrink-0 flex-row items-center gap-[6px] px-[12px] border-b border-border">
        <Text class="flex-1 text-[12px] font-semibold text-foreground">任务详情</Text>
        <IconButton
          icon="Back"
          size="sm"
          glass={false}
          accessibilityLabel="关闭详情"
          onPress={() => selectTask(null)}
        />
      </View>
      <If when={detail() == null}>
        <View class="flex-1 items-center justify-center gap-[6px]">
          <Icon name="Tasks" size="lg" />
          <MiuixText textType="body2" tone="muted">
            选择任务查看详情
          </MiuixText>
        </View>
      </If>

      <If when={detail()}>
        {(current) => (
          <ScrollArea class="flex-1 min-h-0">
            <View class="p-[14px] flex-col gap-[10px]">
              <View class="flex-row items-start gap-[8px]">
                <View class="pt-[10px]">
                  <Checkbox
                    checked={current().done !== 0}
                    onChange={() => toggleTask(current())}
                    accessibilityLabel="完成当前任务"
                  />
                </View>
                <View class="flex-1 min-w-0 flex-col gap-[4px]">
                  <TextField
                    label="标题"
                    testID="detail-title"
                    accessibilityLabel="任务标题"
                    value={titleDraft()}
                    onChange={(e) => titleDraft.set(e.value)}
                    onSubmit={(e) => {
                      const next = e.value.trim();
                      if (next && next !== current().title) {
                        patchTask(current().id, { title: next });
                      }
                    }}
                  />
                  <View class="flex-row items-center gap-[2px]">
                    <IconButton
                      icon="Star"
                      glass={false}
                      accessibilityLabel="收藏"
                      onPress={() =>
                        patchTask(current().id, {
                          is_favorite: current().is_favorite === 1 ? 0 : 1,
                        })
                      }
                    />
                    <IconButton
                      icon="HomeScreen"
                      glass={false}
                      accessibilityLabel="加入我的一天"
                      onPress={() =>
                        patchTask(current().id, {
                          my_day_date: current().my_day_date == null ? todayZero() : null,
                        })
                      }
                    />
                    <View class="flex-1" />
                    <IconButton
                      icon="Copy"
                      glass={false}
                      accessibilityLabel="复制任务"
                      onPress={() => void duplicateTask(current())}
                    />
                    <IconButton
                      icon="Delete"
                      glass={false}
                      accessibilityLabel="删除任务"
                      onPress={() => confirmDelete.set(true)}
                    />
                  </View>
                </View>
              </View>

              <HorizontalDivider inset={0} />

              <DropdownMenu trigger={<FieldTrigger label="项目" value={projectName(current())} />}>
                <DropdownMenuItem onSelect={() => patchTask(current().id, { project_id: null })}>
                  收件箱
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <Each of={projects()} key={(project) => project.id}>
                  {(project) => (
                    <DropdownMenuItem
                      checked={current().project_id === project().id}
                      onSelect={() => patchTask(current().id, { project_id: project().id })}
                    >
                      {project().title}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>

              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="截止"
                    value={
                      current().due_date == null
                        ? "未设置"
                        : `${formatDue(current().due_date, todayZero())} ${formatDueTime(current().due_date)}`
                    }
                  />
                }
              >
                <DropdownMenuItem onSelect={() => quickDue(current(), 0)}>今天 18:00</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => quickDue(current(), 1)}>明天 18:00</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => quickDue(current(), 7)}>下周 18:00</DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => quickDue(current(), null)}>清除截止</DropdownMenuItem>
              </DropdownMenu>

              <DropdownMenu
                trigger={<FieldTrigger label="优先级" value={PRIORITY_LABEL[current().priority] ?? "无"} />}
              >
                <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
                  {(level) => (
                    <DropdownMenuItem
                      checked={current().priority === level()}
                      onSelect={() => patchTask(current().id, { priority: level() })}
                    >
                      {PRIORITY_LABEL[level()]}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>

              <DropdownMenu
                trigger={<FieldTrigger label="开始" value={startLabel(current())} />}
              >
                <DropdownMenuItem onSelect={() => void setStartDate(current(), todayZero())}>
                  今天
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void setStartDate(current(), todayZero() + DAY)}>
                  明天
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => void setStartDate(current(), null)}>
                  清除开始日期
                </DropdownMenuItem>
              </DropdownMenu>

              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="重复"
                    value={REPEAT_LABELS[current().repeat_mode] ?? "不重复"}
                  />
                }
              >
                <Each of={[0, 1, 2, 3, 4]} key={(mode) => mode}>
                  {(mode) => (
                    <DropdownMenuItem
                      checked={current().repeat_mode === mode()}
                      onSelect={() => void setRepeat(current(), mode())}
                    >
                      {REPEAT_LABELS[mode()]}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>

              <View class="flex-row items-center">
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      label="标签"
                      value={current().labels.length ? `${current().labels.length} 个` : "未设置"}
                    />
                  }
                >
                  <DropdownMenuItem onSelect={() => labelsOpen.set(true)}>管理标签…</DropdownMenuItem>
                </DropdownMenu>
              </View>

              <DropdownMenu
                trigger={<FieldTrigger label="描述" value={current().description ? "已填写" : "添加描述"} />}
              >
                <DropdownMenuItem onSelect={() => descriptionOpen.set(true)}>编辑描述…</DropdownMenuItem>
              </DropdownMenu>

              <View class="h-[2px]" />
              <SmallTitle text="提醒" />
              <Each of={current().reminders} key={(reminder) => reminder.id}>
                {(reminder) => (
                  <View class="h-[30px] flex-row items-center gap-[8px] px-[4px]">
                    <Icon name="Schedule" size="xs" />
                    <Text class="flex-1 text-[12px] text-foreground">
                      {formatDateTime(reminder().remind_at)}
                    </Text>
                    <If when={reminder().is_constant === 1}>
                      <Text class="text-[10px] text-primary">持续</Text>
                    </If>
                    <IconButton
                      icon="Delete"
                      size="xs"
                      accessibilityLabel="删除提醒"
                      onPress={() => void removeReminder(current().id, reminder().id)}
                    />
                  </View>
                )}
              </Each>
              <DropdownMenu trigger={<FieldTrigger label="提醒" value="添加提醒时间" />}>
                <DropdownMenuItem
                  onSelect={() => void addReminder(current().id, Date.now() + 3_600_000)}
                >
                  1 小时后
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => void addReminder(current().id, todayAt(0, 18))}
                >
                  今天 18:00
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => void addReminder(current().id, todayAt(1, 9))}
                >
                  明天 09:00
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => void addReminder(current().id, todayAt(1, 18))}
                >
                  明天 18:00
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onSelect={() => void addReminder(current().id, Date.now() + 3_600_000, true)}
                >
                  1 小时后（持续提醒）
                </DropdownMenuItem>
              </DropdownMenu>

              <SmallTitle text="子任务" />
              <Each of={current().subtasks} key={(subtask) => subtask.id}>
                {(subtask) => <SubtaskRow subtask={subtask()} />}
              </Each>
              <View class="flex-row items-center gap-[6px]">
                <View class="flex-1">
                  <TextField
                    placeholder="添加子任务"
                    value={subtaskDraft()}
                    onChange={(e) => subtaskDraft.set(e.value)}
                    onSubmit={(e) => {
                      if (e.value.trim()) {
                        void addSubtask(current().id, e.value);
                        subtaskDraft.set("");
                      }
                    }}
                  />
                </View>
                <IconButton
                  icon="Add"
                  accessibilityLabel="添加子任务"
                  onPress={() => {
                    if (subtaskDraft().trim()) {
                      void addSubtask(current().id, subtaskDraft());
                      subtaskDraft.set("");
                    }
                  }}
                />
              </View>

              <SmallTitle text="评论" />
              <Each of={current().comments} key={(comment) => comment.id}>
                {(comment) => <CommentRow comment={comment()} />}
              </Each>
              <View class="flex-row items-center gap-[6px]">
                <View class="flex-1">
                  <TextField
                    placeholder="添加评论"
                    value={commentDraft()}
                    onChange={(e) => commentDraft.set(e.value)}
                    onSubmit={(e) => {
                      if (e.value.trim()) {
                        void addComment(current().id, e.value);
                        commentDraft.set("");
                      }
                    }}
                  />
                </View>
                <IconButton
                  icon="Add"
                  accessibilityLabel="添加评论"
                  onPress={() => {
                    if (commentDraft().trim()) {
                      void addComment(current().id, commentDraft());
                      commentDraft.set("");
                    }
                  }}
                />
              </View>

              <SmallTitle text="附件" />
              <Each of={attachments()} key={(row) => row.link_id}>
                {(row) => (
                  <View class="h-[30px] flex-row items-center gap-[8px] px-[4px]">
                    <Icon name="Folder" size="xs" />
                    <Text class="flex-1 min-w-0 text-[12px] text-foreground">
                      {row().original_name}
                    </Text>
                    <Text class="text-[10px] text-muted-foreground">
                      {formatBytes(row().size_bytes)}
                    </Text>
                    <IconButton
                      icon="Delete"
                      size="xs"
                      accessibilityLabel={`删除附件 ${row().original_name}`}
                      onPress={() => void removeAttachment(current().id, row().link_id)}
                    />
                  </View>
                )}
              </Each>
              <View class="flex-row items-center gap-[6px] px-[4px]">
                <Button size="sm" onPress={() => void addAttachment(current().id)}>
                  添加附件
                </Button>
                <MiuixText textType="footnote2" tone="muted">
                  内容寻址 · 单文件 ≤ 20MB
                </MiuixText>
              </View>

              <HorizontalDivider inset={0} />
              <Meta label="创建" value={formatDateTime(current().created_at)} />
              <Meta label="更新" value={formatDateTime(current().updated_at)} />
              <If when={current().due_date != null}>
                <Meta
                  label="状态"
                  value={isOverdue(current().due_date, todayZero()) ? "已逾期" : "未逾期"}
                />
              </If>
            </View>
          </ScrollArea>
        )}
      </If>

      <Dialog
        open={labelsOpen()}
        title="标签"
        cancelText="关闭"
        onOpenChange={(e) => labelsOpen.set(e.open)}
      >
        <View class="flex-col gap-[2px]">
          <If when={labels().length === 0}>
            <MiuixText textType="body2" tone="muted">
              还没有标签，可在设置中新建
            </MiuixText>
          </If>
          <Each of={labels()} key={(label) => label.id}>
            {(label) => (
              <LabelToggle
                task={detail()!}
                label={label()}
                checked={(detail()?.labels ?? []).some((row) => row.id === label().id)}
              />
            )}
          </Each>
        </View>
      </Dialog>

      <Dialog
        open={descriptionOpen()}
        title="描述"
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => descriptionOpen.set(e.open)}
        onConfirm={() => {
          const current = detail();
          if (current) {
            void patchTask(current.id, { description: descriptionDraft() || null });
          }
          descriptionOpen.set(false);
        }}
      >
        <TextField
          placeholder="写下描述"
          value={descriptionDraft()}
          onChange={(e) => descriptionDraft.set(e.value)}
        />
      </Dialog>

      <Dialog
        open={confirmDelete()}
        title="删除任务"
        summary="任务会进入回收站，可在回收站恢复。"
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => confirmDelete.set(e.open)}
        onConfirm={() => {
          const current = detail();
          confirmDelete.set(false);
          if (current) void deleteTask(current);
        }}
      />
    </View>
  );
}

function projectName(task: TaskDetail): string {
  if (task.project_id == null) return "收件箱";
  return projects().find((project) => project.id === task.project_id)?.title ?? "收件箱";
}

function startLabel(task: TaskDetail): string {
  if (task.start_date == null) return "未设置";
  return formatDue(task.start_date, todayZero());
}

function todayAt(offsetDays: number, hour: number): number {
  const date = new Date(todayZero() + offsetDays * DAY);
  date.setHours(hour, 0, 0, 0);
  return date.getTime();
}
