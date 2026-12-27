// 右侧详情面板：字段编辑、子任务、评论、标签与删除确认。
import { computed, effect, Image, keymap, linkedSignal, signal, Text, untracked, View, windowSize } from "nsh";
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
  ProgressIndicator,
  UiText,
  ScrollArea,
  SmallTitle,
  TextField,
} from "./kit";
import { describeActivity } from "./activity";
import {
  activities,
  addAttachment,
  addComment,
  addReminder,
  addSubtask,
  addTaskRelation,
  attachments,
  addDroppedFiles,
  openAttachment,
  constantReminderDefaultMinutes,
  createLabelForTask,
  setTaskStatus,
  detail,
  detailLoading,
  detailResetEpoch,
  labels,
  loadAttachments,
  patchTask,
  projects,
  readAttachment,
  relationsForTask,
  removeAttachment,
  removeReminder,
  removeTaskRelation,
  REPEAT_LABELS,
  REPEAT_END_LABELS,
  runSyncNow,
  selectTask,
  setRepeat,
  setStartDate,
  showToast,
  snoozeReminder,
  syncRunning,
  taskById,
  tasks,
  toggleLabel,
  toggleSubtask,
  toggleTask,
  todayZero,
  deleteComment,
  deleteSubtask,
  deleteTask,
  duplicateTask,
  exportAttachment,
  formatBytes,
  pasteAttachment,
  promoteSubtask,
  renameSubtask,
  updateReminder,
  updateSubtaskParent,
} from "./store";
import type { Attachment, Label, Subtask, TaskDetail, Comment } from "./types";
import {
  DAY,
  formatConstantInterval,
  formatDateTime,
  formatDue,
  formatDueTime,
  isOverdue,
  localDayZero,
  parseLocalDateTime,
  PRIORITY_LABEL,
} from "./format";
import { DatePickerDialog } from "./date_picker";
import { MarkdownView } from "./markdown";
import {
  buildQuickDateTimeOptions,
  buildReminderOptionGroups,
  reminderEndMs,
} from "./quickdates";
import {
  nthWeekLabel,
  repeatLabel,
  REPEAT_MODE,
  WEEKDAY_CHIPS,
  weekdayBitForMs,
} from "./repeat";
import { cacheThumb } from "./thumb_cache";

function FieldTrigger(props: { label: string; value: string; testID?: string }) {
  return (
    <View
      testID={props.testID}
      class="h-[32px] w-full flex-row items-center gap-[8px] px-[10px] rounded-[12px] hover:bg-accent active:bg-accent"
    >
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[14px] text-foreground">{props.value}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

function Meta(props: { label: string; value: string }) {
  return (
    <View class="flex-row items-center gap-[8px] px-[10px] h-[30px] rounded-[10px] hover:bg-accent">
      <Text class="w-[52px] text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="flex-1 text-[12px] text-muted-foreground">{props.value}</Text>
    </View>
  );
}

function CommentRow(props: { comment: Comment; onDelete: (comment: Comment) => void }) {
  return (
    <View class="flex-row items-start gap-[8px] px-[4px] py-[4px]">
      <View class="flex-1 flex-col gap-[2px]">
        <Text class="text-[12px] text-foreground">{props.comment.content}</Text>
        <Text class="text-[12px] text-muted-foreground">
          {formatDateTime(props.comment.created_at)}
        </Text>
      </View>
      <IconButton
        icon="Delete"
        size="xs"
        accessibilityLabel="删除评论"
        onPress={() => props.onDelete(props.comment)}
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

/** 关联候选：未完成、非自身，最多 30 条（菜单长度有界；computed 供长度/列表共用一次扫描）。 */
const relationCandidates = computed(() => {
  const self = detail()?.id ?? null;
  return tasks()
    .filter((task) => task.id !== self && task.done === 0)
    .slice(0, 30);
});

/** 随任务 id / 撤销纪元重置的草稿信号：同任务刷新不覆盖用户编辑，撤销后回读真值。 */
function createTaskDraft<T>(fallback: T, read: (row: TaskDetail) => T) {
  const state = signal<{ id: number; epoch: number; value: T } | null>(null);
  const get = () => {
    const current = detail();
    if (current == null) return fallback;
    const saved = state();
    return saved != null && saved.id === current.id && saved.epoch === detailResetEpoch()
      ? saved.value
      : read(current);
  };
  effect(() => {
    const id = detail()?.id ?? null;
    const epoch = detailResetEpoch();
    untracked(() => {
      const saved = state();
      if (saved != null && (saved.id !== id || saved.epoch !== epoch)) state.set(null);
    });
  });
  const draft = get as (() => T) & { set: (value: T) => void };
  draft.set = (value: T) => {
    const current = detail();
    if (current != null) {
      state.set({ id: current.id, epoch: detailResetEpoch(), value });
    }
  };
  return draft;
}

const attachmentThumbCache = new Map<string, string>();
const ATTACHMENT_THUMB_MAX_BYTES = 2 * 1024 * 1024;

/** 附件行缩略图：已缓存图片 ≤2MB 读 base64 展示 32×32 缩略图；失败/未缓存/大图回落文件图标。 */
function AttachmentThumb(props: { row: () => Attachment }) {
  const encoded = signal<string | null>(null);
  const failed = signal(false);
  let loadedHash: string | null = null;
  let requestedHash: string | null = null;
  effect(() => {
    const row = props.row();
    // 虚拟列表复用单元格：换行/换任务时重置状态，避免上一张图的失败态或旧图残留。
    if (row.hash !== loadedHash) {
      loadedHash = row.hash;
      requestedHash = null;
      untracked(() => {
        encoded.set(null);
        failed.set(false);
      });
    }
    if (
      row.is_local_cached !== 1 ||
      !row.mime_type.startsWith("image/") ||
      row.size_bytes > ATTACHMENT_THUMB_MAX_BYTES
    ) {
      return;
    }
    const cached = attachmentThumbCache.get(row.hash);
    if (cached != null) {
      untracked(() => {
        if (attachmentThumbCache.has(row.hash)) encoded.set(cached);
      });
      return;
    }
    if (requestedHash === row.hash || failed()) return;
    requestedHash = row.hash;
    void readAttachment(row.hash)
      .then((value) => {
        if (props.row().hash !== row.hash) return;
        if (value == null) {
          failed.set(true);
          return;
        }
        cacheThumb(attachmentThumbCache, row.hash, value);
        untracked(() => encoded.set(value));
      })
      .catch(() => {
        if (props.row().hash === row.hash) failed.set(true);
      });
  });
  return (
    <View class="w-[32px] h-[32px] shrink-0 items-center justify-center rounded-[8px] bg-muted overflow-hidden">
      <If when={encoded() != null && !failed()} else={<Icon name="Folder" size="xs" />}>
        <Image
          src={`data:${props.row().mime_type};base64,${encoded()}`}
          accessibilityLabel="附件缩略图"
          class="w-[32px] h-[32px]"
        />
      </If>
    </View>
  );
}

/** 348 宽详情面板；未选中任务时显示占位。 */
export function DetailPanel() {
  // 标题/描述草稿仅在切换任务（id 变化）时重算；同任务的刷新不覆盖用户编辑。
  const titleDraft = createTaskDraft("", (row) => row.title ?? "");
  const subtaskDraft = signal("");
  const commentDraft = signal("");
  const descriptionDraft = createTaskDraft("", (row) => row.description ?? "");
  const labelsOpen = signal(false);
  const newLabelTitle = signal("");
  const descriptionOpen = signal(false);
  const duePickerOpen = signal(false);
  const startPickerOpen = signal(false);
  const confirmDelete = signal(false);
  const pendingDeleteComment = signal<Comment | null>(null);
  const pendingDeleteSubtask = signal<Subtask | null>(null);
  const removeTarget = signal<{ taskId: number; linkId: number; name: string } | null>(null);
  const syncingAttachment = signal<number | null>(null);
  /** 附件预览：图片走 `attachment.read` → data URL；其它类型只提示不支持。 */
  const preview = signal<{ name: string; url: string | null } | null>(null);
  const previewError = signal(false);
  const editingSubtaskId = signal<number | null>(null);
  const subtaskEditDraft = signal("");
  const subtaskParentUuid = linkedSignal<string | null>(() => {
    detail()?.id;
    return null;
  });
  const editingReminderId = signal<number | null>(null);
  const reminderTimeDraft = signal("");
  const reminderConstantDraft = signal(0);
  const reminderIntervalDraft = signal(5);
  const reminderError = signal("");
  const customReminderDraft = signal("");
  const customReminderConstant = signal(0);
  const customReminderError = signal("");
  const relationPickerOpen = signal(false);
  const relationQuery = signal("");
  // 重复规则草稿：仅随任务 id 重置，连续点选（星期/序数）立即生效且不被中间 refresh 覆盖。
  const repeatWeekdaysDraft = createTaskDraft(0, (row) => row.repeat_weekdays ?? 0);
  const repeatMonthModeDraft = createTaskDraft(0, (row) => row.repeat_month_mode ?? 0);
  const repeatNthWeekDraft = createTaskDraft(0, (row) => row.repeat_nth_week ?? 0);
  const repeatExtra = () => ({
    repeat_weekdays: repeatWeekdaysDraft(),
    repeat_month_mode: repeatMonthModeDraft(),
    repeat_nth_week: repeatNthWeekDraft(),
    repeat_from_done: detail()?.repeat_from_done ?? 0,
  });

  const relationSearchResults = computed(() => {
    const current = detail();
    if (current == null) return [];
    const q = relationQuery().trim().toLowerCase();
    const linked = new Set(relationsForTask(current.id).map((row) => row.otherId));
    return tasks()
      .filter(
        (task) =>
          task.id !== current.id &&
          !linked.has(task.id) &&
          (q === "" || task.title.toLowerCase().includes(q)),
      )
      .slice(0, 60);
  });

  const submitCustomReminder = () => {
    const current = detail();
    if (current == null) return;
    const parsed = parseLocalDateTime(customReminderDraft());
    if (parsed == null) {
      customReminderError.set("提醒时间格式应为 YYYY-MM-DD HH:mm");
      return;
    }
    customReminderError.set("");
    customReminderDraft.set("");
    void addReminder(current.id, parsed, customReminderConstant() === 1);
  };

  const startReminderEdit = (reminder: { id: number; remind_at: number; is_constant?: number; constant_interval_ms?: number }) => {
    editingReminderId.set(reminder.id);
    reminderTimeDraft.set(formatDateTime(reminder.remind_at));
    reminderConstantDraft.set(reminder.is_constant ?? 0);
    reminderIntervalDraft.set(
      Math.max(
        1,
        Math.round(
          (reminder.constant_interval_ms ?? constantReminderDefaultMinutes() * 60_000) / 60_000,
        ),
      ),
    );
    reminderError.set("");
  };

  const saveReminderEdit = (reminderId: number) => {
    const current = detail();
    if (current == null) return;
    const parsed = parseLocalDateTime(reminderTimeDraft());
    if (parsed == null) {
      reminderError.set("提醒时间格式应为 YYYY-MM-DD HH:mm");
      return;
    }
    reminderError.set("");
    void updateReminder(
      current.id,
      reminderId,
      parsed,
      reminderConstantDraft() === 1,
      reminderIntervalDraft() * 60_000,
    ).then((ok) => {
      if (ok) editingReminderId.set(null);
    });
  };

  /** 描述保存（弹层按钮与 Ctrl+Enter 共用；5000 上限由 TextField maxLength + 计数兜底）。 */
  const saveDescription = () => {
    const current = detail();
    if (current) {
      void patchTask(current.id, { description: descriptionDraft().slice(0, 5000) || null });
    }
    descriptionOpen.set(false);
  };

  effect(() => {
    if (!descriptionOpen()) return;
    const off = keymap.bind("mod+enter", () => saveDescription(), { when: "always" });
    return () => off();
  });

  /** 子任务下的后代数量（删除确认文案用）。 */
  const subtaskDescendantCount = (subtask: Subtask): number => {
    const rows = detail()?.subtasks ?? [];
    let count = 0;
    const queue = [subtask.uuid];
    while (queue.length > 0) {
      const parent = queue.shift();
      for (const row of rows) {
        if (row.uuid !== subtask.uuid && row.parent_uuid === parent) {
          count += 1;
          queue.push(row.uuid);
        }
      }
    }
    return count;
  };

  const saveSubtaskEdit = (subtask: Subtask) => {
    const text = subtaskEditDraft().trim();
    if (!text) return;
    editingSubtaskId.set(null);
    void renameSubtask(subtask, text);
  };

  let attachmentsTaskId: number | null = null;
  effect(() => {
    const id = detail()?.id ?? null;
    if (id != null && id !== attachmentsTaskId) {
      attachmentsTaskId = id;
      untracked(() => void loadAttachments(id));
    } else if (id == null) {
      attachmentsTaskId = null;
    }
  });

  const syncAttachmentNow = async (taskId: number, linkId: number) => {
    if (syncingAttachment() != null) return;
    syncingAttachment.set(linkId);
    try {
      const outcome = await runSyncNow(true, "now", "manual");
      if (outcome.skipped) showToast("已有同步任务在进行中，请稍后再试");
      else if (!outcome.ok) showToast(`同步失败：${outcome.error ?? "未知错误"}`);
      else showToast("已触发同步，附件清单已刷新");
      await loadAttachments(taskId);
    } finally {
      syncingAttachment.set(null);
    }
  };

  const wide = () => windowSize().width >= 760;

  return (
    <View
      class={
        wide()
          ? "w-[348px] h-full shrink-0 flex-col py-[8px] pr-[8px]"
          : "flex-1 min-h-0 flex-col p-[8px]"
      }
    >
      <View class="flex-1 min-h-0 flex-col rounded-[26px] border border-border bg-card shadow-[0_8px_18px_rgba(17,17,20,0.05)] overflow-hidden">
      <View class="h-[44px] w-full shrink-0 flex-row items-center gap-[6px] px-[16px]">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">任务详情</Text>
        <IconButton
          icon="Close"
          size="sm"
          accessibilityLabel="关闭详情"
          onPress={() => selectTask(null)}
        />
      </View>
      <If when={detail() == null && detailLoading()}>
        <View class="flex-1 items-center justify-center gap-[8px]">
          <ProgressIndicator variant="infinite" class="w-[120px]" />
          <UiText textType="body2" tone="muted">
            正在加载任务…
          </UiText>
        </View>
      </If>
      <If when={detail() == null && !detailLoading()}>
        <View class="flex-1 items-center justify-center gap-[6px]">
          <Icon name="Tasks" size="lg" />
          <UiText textType="body2" tone="muted">
            选择任务查看详情
          </UiText>
        </View>
      </If>

      <If when={detail()}>
        {(current) => (
          <ScrollArea class="flex-1 min-h-0" testID="detail-scroll">
            <View class="p-[16px] flex-col gap-[12px]">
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
                      selected={current().is_favorite === 1}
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
                      selected={current().my_day_date != null}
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

              <View class="flex-col gap-[2px] rounded-[18px] border border-border bg-[var(--tile)] p-[8px]">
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
                <Each of={buildQuickDateTimeOptions()} key={(option) => option.key}>
                  {(option) => (
                    <DropdownMenuItem
                      hint={option().hint}
                      onSelect={() => {
                        const task = current();
                        if (task) void patchTask(task.id, { due_date: option().value.getTime() });
                      }}
                    >
                      {option().label}
                    </DropdownMenuItem>
                  )}
                </Each>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => duePickerOpen.set(true)}>
                  选择日期和时间…
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => {
                    const task = current();
                    if (task) void patchTask(task.id, { due_date: null });
                  }}
                >
                  清除截止
                </DropdownMenuItem>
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
                <DropdownMenuItem onSelect={() => startPickerOpen.set(true)}>
                  自定义日期…
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void setStartDate(current(), null)}>
                  清除开始日期
                </DropdownMenuItem>
              </DropdownMenu>

              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="状态"
                    value={
                      current().done !== 0
                        ? "已完成"
                        : current().status === "doing"
                          ? "进行中"
                          : "待办"
                    }
                  />
                }
              >
                <DropdownMenuItem
                  checked={current().done === 0 && current().status !== "doing"}
                  onSelect={() => void setTaskStatus(current(), "pending")}
                >
                  待办
                </DropdownMenuItem>
                <DropdownMenuItem
                  checked={current().done === 0 && current().status === "doing"}
                  onSelect={() => void setTaskStatus(current(), "doing")}
                >
                  进行中
                </DropdownMenuItem>
                <DropdownMenuItem
                  checked={current().done !== 0}
                  onSelect={() => void setTaskStatus(current(), "done")}
                >
                  已完成
                </DropdownMenuItem>
              </DropdownMenu>

              <DropdownMenu
                trigger={
                  <FieldTrigger
                    label="时长"
                    value={
                      current().duration_minutes != null
                        ? `${current().duration_minutes} 分钟`
                        : "未设置"
                    }
                  />
                }
              >
                <Each of={[15, 30, 45, 60, 90, 120]} key={(mins) => mins}>
                  {(mins) => (
                    <DropdownMenuItem
                      checked={current().duration_minutes === mins()}
                      onSelect={() => patchTask(current().id, { duration_minutes: mins() })}
                    >
                      {mins() >= 60 && mins() % 60 === 0
                        ? `${mins() / 60} 小时`
                        : `${mins()} 分钟`}
                    </DropdownMenuItem>
                  )}
                </Each>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => patchTask(current().id, { duration_minutes: null })}>
                  清除时长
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
                    onSelect={() => void setRepeat(current(), mode(), 0, 0, repeatExtra())}
                  >
                    {REPEAT_LABELS[mode()]}
                  </DropdownMenuItem>
                )}
              </Each>
              </DropdownMenu>

              {/* 结束条件（core：0 永不 / 1 按日期 param=ms / 2 按次数 param=剩余次数） */}
              <If when={current().repeat_mode !== 0}>
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      label="结束"
                      value={REPEAT_END_LABELS[current().repeat_end_type ?? 0] ?? "永不"}
                    />
                  }
                >
                  <DropdownMenuItem
                    checked={current().repeat_end_type === 0}
                    onSelect={() => void setRepeat(current(), current().repeat_mode, 0, 0, repeatExtra())}
                  >
                    永不结束
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    checked={current().repeat_end_type === 1}
                    onSelect={() =>
                      void setRepeat(
                        current(),
                        current().repeat_mode,
                        1,
                        todayZero() + 30 * DAY,
                        repeatExtra(),
                      )
                    }
                  >
                    指定日期
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    checked={current().repeat_end_type === 2}
                    onSelect={() => void setRepeat(current(), current().repeat_mode, 2, 5, repeatExtra())}
                  >
                    指定次数
                  </DropdownMenuItem>
                </DropdownMenu>
                <If when={current().repeat_end_type === 1}>
                  <DropdownMenu
                    trigger={
                      <FieldTrigger
                        label="结束日"
                        value={formatDue(current().repeat_end_param, todayZero())}
                      />
                    }
                  >
                    <Each of={[7, 30, 90, 365]} key={(days) => days}>
                      {(days) => (
                        <DropdownMenuItem
                          onSelect={() =>
                            void setRepeat(
                              current(),
                              current().repeat_mode,
                              1,
                              todayZero() + days() * DAY,
                              repeatExtra(),
                            )
                          }
                        >
                          {`${days()} 天后`}
                        </DropdownMenuItem>
                      )}
                    </Each>
                  </DropdownMenu>
                </If>
                <If when={current().repeat_end_type === 2}>
                  <DropdownMenu
                    trigger={
                      <FieldTrigger
                        label="次数"
                        value={`剩余 ${current().repeat_end_param} 次`}
                      />
                    }
                  >
                    <Each of={[3, 5, 10, 20]} key={(count) => count}>
                      {(count) => (
                        <DropdownMenuItem
                          onSelect={() =>
                            void setRepeat(
                              current(),
                              current().repeat_mode,
                              2,
                              count(),
                              repeatExtra(),
                            )
                          }
                        >
                          {`${count()} 次`}
                        </DropdownMenuItem>
                      )}
                    </Each>
                  </DropdownMenu>
                </If>
              </If>

              {/* 周重复：星期几位掩码（不选按截止日）；月重复：按日号 / 按第 N 个星期 */}
              <If when={current().repeat_mode === REPEAT_MODE.WEEKLY}>
                <View class="flex-col gap-[4px] px-[8px] py-[4px]">
                  <Text class="text-[12px] text-muted-foreground">重复星期（不选则按截止日）</Text>
                  <View class="flex-row flex-wrap gap-[4px]">
                    <Each of={WEEKDAY_CHIPS} key={(chip) => chip.bit}>
                      {(chip) => {
                        const active = () =>
                          (repeatWeekdaysDraft() & chip().bit) !== 0;
                        return (
                          <Button
                            size="xs"
                            accessibilityLabel={`星期${chip().label}`}
                            variant={active() ? "primary" : "default"}
                            selected={active()}
                            onPress={() => {
                              const next = repeatWeekdaysDraft() ^ chip().bit;
                              repeatWeekdaysDraft.set(next);
                              void setRepeat(
                                current(),
                                current().repeat_mode,
                                current().repeat_end_type ?? 0,
                                current().repeat_end_param ?? 0,
                                { ...repeatExtra(), repeat_weekdays: next },
                              );
                            }}
                          >
                            {chip().label}
                          </Button>
                        );
                      }}
                    </Each>
                  </View>
                </View>
              </If>
              <If when={current().repeat_mode === REPEAT_MODE.MONTHLY}>
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      label="每月方式"
                      value={repeatMonthModeDraft() === 1 ? "按第 N 个星期" : "按日号"}
                    />
                  }
                >
                  <DropdownMenuItem
                    checked={repeatMonthModeDraft() === 0}
                    onSelect={() => {
                      repeatMonthModeDraft.set(0);
                      repeatNthWeekDraft.set(0);
                      void setRepeat(
                        current(),
                        current().repeat_mode,
                        current().repeat_end_type ?? 0,
                        current().repeat_end_param ?? 0,
                        { ...repeatExtra(), repeat_month_mode: 0, repeat_nth_week: 0 },
                      );
                    }}
                  >
                    按日号
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    checked={repeatMonthModeDraft() === 1}
                    onSelect={() => {
                      const nextNth = repeatNthWeekDraft() || 1;
                      const nextWeekdays =
                        repeatWeekdaysDraft() ||
                        weekdayBitForMs(current().due_date ?? Date.now());
                      repeatMonthModeDraft.set(1);
                      repeatNthWeekDraft.set(nextNth);
                      repeatWeekdaysDraft.set(nextWeekdays);
                      void setRepeat(
                        current(),
                        current().repeat_mode,
                        current().repeat_end_type ?? 0,
                        current().repeat_end_param ?? 0,
                        {
                          ...repeatExtra(),
                          repeat_month_mode: 1,
                          repeat_nth_week: nextNth,
                          repeat_weekdays: nextWeekdays,
                        },
                      );
                    }}
                  >
                    按第 N 个星期
                  </DropdownMenuItem>
                </DropdownMenu>
                <If when={repeatMonthModeDraft() === 1}>
                  <DropdownMenu
                    trigger={
                      <FieldTrigger
                        label="第几个"
                        value={nthWeekLabel(repeatNthWeekDraft() || 1) ?? "第 1 个"}
                      />
                    }
                  >
                    <Each of={[1, 2, 3, 4, 5, 6]} key={(nth) => nth}>
                      {(nth) => (
                        <DropdownMenuItem
                          checked={(repeatNthWeekDraft() || 1) === nth()}
                          onSelect={() => {
                            repeatNthWeekDraft.set(nth());
                            void setRepeat(
                              current(),
                              current().repeat_mode,
                              current().repeat_end_type ?? 0,
                              current().repeat_end_param ?? 0,
                              { ...repeatExtra(), repeat_nth_week: nth() },
                            );
                          }}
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
                          const active = () => repeatWeekdaysDraft() === chip().bit;
                          return (
                            <Button
                              size="xs"
                              accessibilityLabel={`每月星期${chip().label}`}
                              variant={active() ? "primary" : "default"}
                              selected={active()}
                              onPress={() => {
                                repeatWeekdaysDraft.set(chip().bit);
                                void setRepeat(
                                  current(),
                                  current().repeat_mode,
                                  current().repeat_end_type ?? 0,
                                  current().repeat_end_param ?? 0,
                                  { ...repeatExtra(), repeat_weekdays: chip().bit },
                                );
                              }}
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
              <If when={current().repeat_mode !== 0}>
                <View class="px-[8px] py-[4px] flex-col gap-[2px]">
                  <Text class="text-[12px] text-muted-foreground">重复预览</Text>
                  <Text class="text-[13px] text-foreground">
                    {repeatLabel(current().repeat_mode, current().repeat_after ?? 1, {
                      weekdays: repeatWeekdaysDraft(),
                      endType: current().repeat_end_type,
                      endParam: current().repeat_end_param,
                      fromDone: current().repeat_from_done,
                      monthMode: repeatMonthModeDraft(),
                      nthWeek: repeatNthWeekDraft(),
                    })}
                  </Text>
                </View>
              </If>

              <View class="flex-row items-center">
                <DropdownMenu
                  trigger={
                    <FieldTrigger
                      testID="detail-labels-trigger"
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
              <If when={(current().description ?? "").trim() !== ""}>
                <View class="px-[8px] py-[6px] rounded-[12px] bg-card border border-border">
                  <MarkdownView text={current().description ?? ""} />
                </View>
              </If>
              </View>

              <View class="h-[2px]" />
              <SmallTitle text="提醒" />
              <Each of={current().reminders} key={(reminder) => reminder.id}>
                {(reminder) => (
                  <View class="flex-col">
                    <View class="h-[30px] flex-row items-center gap-[6px] px-[4px]">
                      <Icon name="Schedule" size="xs" />
                      <Text class="flex-1 text-[12px] text-foreground">
                        {formatDateTime(reminder().remind_at)}
                      </Text>
                      <If when={reminder().is_constant === 1}>
                        <Text class="text-[12px] text-primary">持续</Text>
                        <Text class="text-[12px] text-muted-foreground">
                          {formatConstantInterval(
                            reminder().constant_interval_ms ??
                              constantReminderDefaultMinutes() * 60_000,
                          )}
                        </Text>
                      </If>
                      <IconButton
                        icon="Edit"
                        size="xs"
                        accessibilityLabel="编辑提醒"
                        onPress={() => startReminderEdit(reminder())}
                      />
                      <DropdownMenu
                        trigger={
                          <IconButton
                            icon="Schedule"
                            size="xs"
                            accessibilityLabel="推迟提醒"
                          />
                        }
                      >
                        <Each of={[10, 30, 60]} key={(minutes) => minutes}>
                          {(minutes) => (
                            <DropdownMenuItem
                              onSelect={() =>
                                void snoozeReminder(current().id, reminder(), minutes())
                              }
                            >
                              {`${minutes()} 分钟后`}
                            </DropdownMenuItem>
                          )}
                        </Each>
                      </DropdownMenu>
                      <IconButton
                        icon="Delete"
                        size="xs"
                        accessibilityLabel="删除提醒"
                        onPress={() => void removeReminder(current().id, reminder().id)}
                      />
                    </View>
                    <If when={editingReminderId() === reminder().id}>
                      <View class="mb-[6px] flex-col gap-[6px] rounded-[16px] border border-border px-[10px] py-[10px]">
                        <TextField
                          size="sm"
                          accessibilityLabel="提醒时间"
                          value={reminderTimeDraft()}
                          onChange={(e) => reminderTimeDraft.set(e.value)}
                          onSubmit={() => saveReminderEdit(reminder().id)}
                        />
                        <View class="flex-row items-center gap-[8px] flex-wrap">
                          <Checkbox
                            checked={reminderConstantDraft() === 1}
                            accessibilityLabel="持续提醒"
                            onChange={(e) =>
                              reminderConstantDraft.set(e.checked ? 1 : 0)
                            }
                          >
                            持续提醒
                          </Checkbox>
                          <If when={reminderConstantDraft() === 1}>
                            <DropdownMenu
                              trigger={
                                <Button size="xs" accessibilityLabel="提醒间隔">
                                  {`间隔 ${reminderIntervalDraft()} 分钟`}
                                </Button>
                              }
                            >
                              <Each of={[1, 5, 10, 15, 30, 60]} key={(minutes) => minutes}>
                                {(minutes) => (
                                  <DropdownMenuItem
                                    checked={reminderIntervalDraft() === minutes()}
                                    onSelect={() => reminderIntervalDraft.set(minutes())}
                                  >
                                    {`${minutes()} 分钟`}
                                  </DropdownMenuItem>
                                )}
                              </Each>
                            </DropdownMenu>
                          </If>
                        </View>
                        <If when={reminderError() !== ""}>
                          <Text class="text-[12px] text-destructive">{reminderError()}</Text>
                        </If>
                        <View class="flex-row items-center gap-[6px]">
                          <Button
                            size="sm"
                            variant="primary"
                            onPress={() => saveReminderEdit(reminder().id)}
                          >
                            保存提醒
                          </Button>
                          <Button
                            size="sm"
                            onPress={() => {
                              editingReminderId.set(null);
                              reminderError.set("");
                            }}
                          >
                            取消编辑
                          </Button>
                        </View>
                      </View>
                    </If>
                  </View>
                )}
              </Each>
              <DropdownMenu trigger={<FieldTrigger label="提醒" value="添加提醒时间" />}>
                <If when={reminderGroups(current()).relative.length > 0}>
                  <Each of={reminderGroups(current()).relative} key={(option) => option.key}>
                    {(option) => (
                      <DropdownMenuItem
                        hint={option().hint}
                        onSelect={() => {
                          const task = current();
                          if (task) void addReminder(task.id, option().value.getTime());
                        }}
                      >
                        {option().label}
                      </DropdownMenuItem>
                    )}
                  </Each>
                  <DropdownMenuSeparator />
                </If>
                <Each of={reminderGroups(current()).general} key={(option) => option.key}>
                  {(option) => (
                    <DropdownMenuItem
                      hint={option().hint}
                      onSelect={() => {
                        const task = current();
                        if (task) void addReminder(task.id, option().value.getTime());
                      }}
                    >
                      {option().label}
                    </DropdownMenuItem>
                  )}
                </Each>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onSelect={() => {
                    const task = current();
                    if (task) void addReminder(task.id, Date.now() + 3_600_000, true);
                  }}
                >
                  1 小时后（持续提醒）
                </DropdownMenuItem>
              </DropdownMenu>
              <View class="flex-row items-center gap-[6px] px-[4px]">
                <View class="flex-1">
                  <TextField
                    size="sm"
                    placeholder="YYYY-MM-DD HH:mm"
                    accessibilityLabel="自定义提醒时间"
                    value={customReminderDraft()}
                    onChange={(e) => customReminderDraft.set(e.value)}
                    onSubmit={submitCustomReminder}
                  />
                </View>
                <Checkbox
                  checked={customReminderConstant() === 1}
                  accessibilityLabel="自定义提醒持续"
                  onChange={(e) => customReminderConstant.set(e.checked ? 1 : 0)}
                >
                  持续
                </Checkbox>
                <IconButton
                  icon="Add"
                  accessibilityLabel="添加自定义提醒"
                  onPress={submitCustomReminder}
                />
              </View>
              <If when={customReminderError() !== ""}>
                <Text class="px-[4px] text-[12px] text-destructive">{customReminderError()}</Text>
              </If>

              <SmallTitle text="子任务" />
              <Each of={flattenSubtasks(current().subtasks)} key={(row) => row.subtask.id}>
                {(row) => (
                  <View class="flex-col">
                    <View
                      class="h-[30px] flex-row items-center gap-[4px] rounded-[12px] active:bg-muted"
                      style={{ paddingLeft: 6 + row().depth * 16, paddingRight: 6 }}
                    >
                      <Checkbox
                        checked={row().subtask.done !== 0}
                        onChange={() => toggleSubtask(row().subtask)}
                        accessibilityLabel={`完成子任务 ${row().subtask.title}`}
                      />
                      <Text
                        class={
                          row().subtask.done !== 0
                            ? "flex-1 min-w-0 text-[12px] text-muted-foreground line-through line-clamp-1"
                            : "flex-1 min-w-0 text-[12px] text-foreground line-clamp-1"
                        }
                      >
                        {row().subtask.title}
                      </Text>
                      <IconButton
                        icon="Add"
                        size="xs"
                        accessibilityLabel={`添加子项 ${row().subtask.title}`}
                        onPress={() => subtaskParentUuid.set(row().subtask.uuid)}
                      />
                      <If when={row().depth > 0}>
                        <IconButton
                          icon="ChevronUp"
                          size="xs"
                          accessibilityLabel={`移至顶层 ${row().subtask.title}`}
                          onPress={() => void updateSubtaskParent(row().subtask, null)}
                        />
                      </If>
                      <IconButton
                        icon="Edit"
                        size="xs"
                        accessibilityLabel="重命名子任务"
                        onPress={() => {
                          subtaskEditDraft.set(row().subtask.title);
                          editingSubtaskId.set(row().subtask.id);
                        }}
                      />
                      <IconButton
                        icon="Promote"
                        size="xs"
                        accessibilityLabel="提升为任务"
                        onPress={() => void promoteSubtask(row().subtask)}
                      />
                      <IconButton
                        icon="Delete"
                        size="xs"
                        accessibilityLabel="删除子任务"
                        onPress={() => pendingDeleteSubtask.set(row().subtask)}
                      />
                    </View>
                    <If when={editingSubtaskId() === row().subtask.id}>
                      <View class="min-h-[32px] flex-row items-center gap-[6px] px-[4px] pb-[4px]">
                        <View class="flex-1">
                          <TextField
                            size="sm"
                            accessibilityLabel="子任务标题"
                            value={subtaskEditDraft()}
                            onChange={(e) => subtaskEditDraft.set(e.value)}
                            onSubmit={() => saveSubtaskEdit(row().subtask)}
                          />
                        </View>
                        <IconButton
                          icon="Check"
                          size="xs"
                          accessibilityLabel="保存子任务"
                          onPress={() => saveSubtaskEdit(row().subtask)}
                        />
                        <IconButton
                          icon="Close"
                          size="xs"
                          accessibilityLabel="取消重命名子任务"
                          onPress={() => editingSubtaskId.set(null)}
                        />
                      </View>
                    </If>
                  </View>
                )}
              </Each>
              <If when={subtaskParentUuid() != null}>
                <View class="flex-row items-center gap-[6px] px-[4px]">
                  <Text class="flex-1 text-[12px] text-primary">
                    将添加到「
                    {current().subtasks.find((item) => item.uuid === subtaskParentUuid())?.title ?? ""}
                    」下
                  </Text>
                  <IconButton
                    icon="Close"
                    size="xs"
                    accessibilityLabel="取消添加子项"
                    onPress={() => subtaskParentUuid.set(null)}
                  />
                </View>
              </If>
              <View class="flex-row items-center gap-[6px]">
                <View class="flex-1">
                  <TextField
                    placeholder={subtaskParentUuid() != null ? "添加子项…" : "添加子任务"}
                    accessibilityLabel="新子任务"
                    value={subtaskDraft()}
                    onChange={(e) => subtaskDraft.set(e.value)}
                    onSubmit={(e) => {
                      if (e.value.trim()) {
                        void addSubtask(current().id, e.value, subtaskParentUuid());
                        subtaskDraft.set("");
                        subtaskParentUuid.set(null);
                      }
                    }}
                  />
                </View>
                <IconButton
                  icon="Add"
                  accessibilityLabel="添加子任务"
                  onPress={() => {
                    if (subtaskDraft().trim()) {
                      void addSubtask(current().id, subtaskDraft(), subtaskParentUuid());
                      subtaskDraft.set("");
                      subtaskParentUuid.set(null);
                    }
                  }}
                />
              </View>

              <SmallTitle text="评论" />
              <Each of={current().comments} key={(comment) => comment.id}>
                {(comment) => (
                  <CommentRow
                    comment={comment()}
                    onDelete={(target) => pendingDeleteComment.set(target)}
                  />
                )}
              </Each>
              <View class="flex-row items-end gap-[6px]">
                <View class="flex-1">
                  <TextField
                    placeholder="添加评论（支持多行）"
                    accessibilityLabel="添加评论"
                    multiline
                    maxLength={2000}
                    value={commentDraft()}
                    onChange={(e) => commentDraft.set(e.value)}
                  />
                </View>
                <IconButton
                  icon="Add"
                  accessibilityLabel="发送评论"
                  onPress={() => {
                    const text = commentDraft();
                    if (!text.trim()) return;
                    commentDraft.set("");
                    void addComment(current().id, text).then((ok) => {
                      if (!ok) commentDraft.set(text);
                    });
                  }}
                />
              </View>

              <SmallTitle text="附件" />
              <View
                class="flex-col gap-[2px] rounded-[14px] border border-dashed border-border p-[4px]"
                onFileDrop={(event) => {
                  void addDroppedFiles(current().id, event.uris);
                }}
              >
                <If when={attachments().length === 0}>
                  <View class="py-[10px] items-center">
                    <UiText textType="footnote2" tone="muted">
                      拖放文件到这里，或点下方按钮添加（支持 Ctrl+V 粘贴截图）
                    </UiText>
                  </View>
                </If>
                <Each of={attachments()} key={(row) => row.link_id}>
                  {(row) => (
                    <View class="min-h-[38px] flex-row items-center gap-[8px] px-[4px] py-[2px] rounded-[10px] hover:bg-muted/60">
                      <AttachmentThumb row={row} />
                      <View
                        class="flex-1 min-w-0"
                        role="button"
                        accessibilityLabel={`预览附件 ${row().original_name}`}
                        onPress={async () => {
                          if (row().is_local_cached === 0) {
                            showToast(
                              "附件尚未从云端同步到本机：可点行尾「立即同步」手动拉取，或稍后等待后台同步",
                            );
                            return;
                          }
                          const isImage = row().mime_type.startsWith("image/");
                          const encoded = isImage ? await readAttachment(row().hash) : null;
                          previewError.set(false);
                          preview.set({
                            name: row().original_name,
                            url:
                              encoded == null
                                ? null
                                : `data:${row().mime_type};base64,${encoded}`,
                          });
                        }}
                      >
                        <Text class="text-[12px] text-foreground line-clamp-1">
                          {row().original_name}
                        </Text>
                      </View>
                      <If when={row().is_local_cached === 0}>
                        <Button
                          size="xs"
                          disabled={syncingAttachment() === row().link_id || syncRunning()}
                          onPress={() => void syncAttachmentNow(current().id, row().link_id)}
                        >
                          {syncingAttachment() === row().link_id ? "同步中…" : "立即同步"}
                        </Button>
                      </If>
                      <If when={row().is_local_cached !== 0}>
                        <Text class="text-[12px] text-muted-foreground">
                          {formatBytes(row().size_bytes)}
                        </Text>
                      </If>
                      <IconButton
                        icon="ExternalLink"
                        size="xs"
                        accessibilityLabel={`打开附件 ${row().original_name}`}
                        onPress={() => void openAttachment(row())}
                      />
                      <IconButton
                        icon="Download"
                        size="xs"
                        accessibilityLabel={`导出附件 ${row().original_name}`}
                        onPress={() => void exportAttachment(row())}
                      />
                      <IconButton
                        icon="Delete"
                        size="xs"
                        accessibilityLabel={`删除附件 ${row().original_name}`}
                        onPress={() =>
                          removeTarget.set({
                            taskId: current().id,
                            linkId: row().link_id,
                            name: row().original_name,
                          })
                        }
                      />
                    </View>
                  )}
                </Each>
              </View>
              <View class="flex-row items-center gap-[6px] px-[4px] flex-wrap">
                <Button size="sm" onPress={() => void addAttachment(current().id)}>
                  添加附件
                </Button>
                <Button size="sm" onPress={() => void pasteAttachment(current().id)}>
                  粘贴图片
                </Button>
                <UiText textType="footnote2" tone="muted">
                  内容寻址 · 单文件 ≤ 50MB · 可拖放 · Ctrl+V 粘贴
                </UiText>
              </View>

              <HorizontalDivider inset={0} />
              <SmallTitle text="关联任务" />
              <Each of={relationsForTask(current().id)} key={(row) => row.link.id}>
                {(row) => (
                  <View class="h-[26px] flex-row items-center gap-[6px] px-[4px]">
                    <Icon name="Link" size="xs" />
                    <Text class="flex-1 text-[12px] text-foreground">
                      {taskById().get(row().otherId)?.title ?? "任务"}
                    </Text>
                    <IconButton
                      icon="Delete"
                      size="xs"
                      accessibilityLabel="移除关联"
                      onPress={() => void removeTaskRelation(current().id, row().link.id)}
                    />
                  </View>
                )}
              </Each>
              <DropdownMenu
                trigger={<FieldTrigger label="关联" value="添加关联任务" />}
              >
                <DropdownMenuItem
                  onSelect={() => {
                    relationQuery.set("");
                    relationPickerOpen.set(true);
                  }}
                >
                  搜索任务…
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <If when={relationCandidates().length === 0}>
                  <DropdownMenuItem disabled>没有可关联的任务</DropdownMenuItem>
                </If>
                <Each of={relationCandidates()} key={(task) => task.id}>
                  {(task) => (
                    <DropdownMenuItem
                      onSelect={() => void addTaskRelation(current().id, task().id)}
                    >
                      {task().title}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>

              <SmallTitle text="活动" />
              <If when={activities().length === 0}>
                <UiText textType="footnote2" tone="muted">
                  暂无操作记录
                </UiText>
              </If>
              <Each of={activities()} key={(row) => row.id}>
                {(row) => (
                  <View class="min-h-[26px] flex-row items-start gap-[8px] px-[4px] py-[3px]">
                    <Text class="flex-1 min-w-0 text-[12px] leading-[17px] text-foreground">
                      {describeActivity(row().action, row().detail)}
                    </Text>
                    <Text class="shrink-0 text-[12px] leading-[17px] text-muted-foreground">
                      {formatDateTime(row().created_at)}
                    </Text>
                  </View>
                )}
              </Each>

              <HorizontalDivider inset={0} />
              <If when={(current().percent_done ?? 0) > 0}>
                <Meta label="进度" value={`${Math.round(current().percent_done ?? 0)}%`} />
              </If>
              <If when={current().done_at != null}>
                <Meta label="完成时间" value={formatDateTime(current().done_at!)} />
              </If>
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
        testID="detail-labels-dialog"
        cancelText="关闭"
        onOpenChange={(e) => {
          labelsOpen.set(e.open);
          if (!e.open) newLabelTitle.set("");
        }}
      >
        <View class="flex-col gap-[2px]">
          <View class="flex-row items-center gap-[6px] pb-[6px]">
            <View class="flex-1">
              <TextField
                size="sm"
                placeholder="新建标签，回车添加"
                accessibilityLabel="新建并挂载标签"
                value={newLabelTitle()}
                onChange={(e) => newLabelTitle.set(e.value)}
                onSubmit={(e) => {
                  const current = detail();
                  const text = e.value.trim();
                  if (!current || !text) return;
                  newLabelTitle.set("");
                  void createLabelForTask(current.id, text);
                }}
              />
            </View>
            <Button
              size="xs"
              variant="primary"
              accessibilityLabel="新建并添加标签"
              onPress={() => {
                const current = detail();
                const text = newLabelTitle().trim();
                if (!current || !text) return;
                newLabelTitle.set("");
                void createLabelForTask(current.id, text);
              }}
            >
              新建并添加
            </Button>
          </View>
          <If when={labels().length === 0}>
            <UiText textType="body2" tone="muted">
              还没有标签，可在上方直接新建
            </UiText>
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
        testID="detail-description-dialog"
        cancelText="取消"
        confirmText="保存"
        onOpenChange={(e) => descriptionOpen.set(e.open)}
        onConfirm={saveDescription}
      >
        <TextField
          placeholder="写下描述（支持多行，Ctrl+Enter 保存）"
          accessibilityLabel="详情描述"
          multiline
          maxLength={5000}
          value={descriptionDraft()}
          onChange={(e) => descriptionDraft.set(e.value)}
        />
        <Text class="self-end text-[12px] text-muted-foreground">
          {descriptionDraft().length}/5000
        </Text>
      </Dialog>

      <DatePickerDialog
        open={duePickerOpen()}
        title="选择截止日期"
        testID="due-date-picker"
        withTime
        defaultHour={18}
        defaultMinute={0}
        clearable
        value={detail()?.due_date ?? null}
        onOpenChange={(open) => duePickerOpen.set(open)}
        onPick={(ms) => {
          const current = detail();
          if (current) void patchTask(current.id, { due_date: ms });
        }}
      />

      <DatePickerDialog
        open={startPickerOpen()}
        title="选择开始日期"
        testID="start-date-picker"
        clearable
        value={detail()?.start_date ?? null}
        onOpenChange={(open) => startPickerOpen.set(open)}
        onPick={(ms) => {
          const current = detail();
          if (current) {
            void patchTask(current.id, {
              start_date: ms == null ? null : localDayZero(ms),
            });
          }
        }}
      />

      <Dialog
        open={preview() != null}
        title={preview()?.name ?? "附件预览"}
        cancelText="关闭"
        onOpenChange={(e) => {
          if (!e.open) preview.set(null);
        }}
      >
        <View class="items-center justify-center gap-[8px]">
          <If when={preview()?.url != null && !previewError()}>
            <Image
              src={preview()!.url!}
              accessibilityLabel="附件预览图"
              class="max-w-[520px] max-h-[420px] rounded-[20px]"
              onError={() => previewError.set(true)}
            />
          </If>
          <If when={previewError()}>
            <UiText textType="body2" tone="muted">
              图片加载失败
            </UiText>
          </If>
          <If when={preview()?.url == null}>
            <UiText textType="body2" tone="muted">
              该附件类型不支持预览（仅图片可预览）
            </UiText>
          </If>
        </View>
      </Dialog>

      <Dialog
        open={relationPickerOpen()}
        testID="relation-picker-dialog"
        title="关联任务"
        cancelText="关闭"
        onOpenChange={(event) => relationPickerOpen.set(event.open)}
      >
        <TextField
          placeholder="搜索任务…"
          accessibilityLabel="搜索关联任务"
          value={relationQuery()}
          onChange={(event) => relationQuery.set(event.value)}
        />
        <ScrollArea class="max-h-[260px] w-full">
          <View class="flex-col gap-[2px]">
            <If when={relationSearchResults().length === 0}>
              <Text class="px-[4px] py-[12px] text-[12px] text-muted-foreground">
                没有匹配的任务
              </Text>
            </If>
            <Each of={relationSearchResults()} key={(task) => task.id}>
              {(task) => (
                <View
                  class="h-[32px] flex-row items-center gap-[6px] px-[8px] rounded-[10px] hover:bg-muted active:bg-accent"
                  role="button"
                  accessibilityLabel={`关联 ${task().title}`}
                  onPress={() => {
                    const current = detail();
                    if (current) void addTaskRelation(current.id, task().id);
                    relationPickerOpen.set(false);
                  }}
                >
                  <Icon name="Link" size="xs" />
                  <Text class="flex-1 text-[13px] text-foreground line-clamp-1">
                    {task().title}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </ScrollArea>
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
      <Dialog
        open={pendingDeleteSubtask() != null}
        title="删除子任务"
        testID="detail-delete-subtask-dialog"
        summary={
          pendingDeleteSubtask() == null
            ? ""
            : subtaskDescendantCount(pendingDeleteSubtask()!) > 0
              ? `确定要删除「${pendingDeleteSubtask()!.title}」吗？其下 ${subtaskDescendantCount(pendingDeleteSubtask()!)} 个子任务将一并删除，且无法恢复。`
              : `确定要删除「${pendingDeleteSubtask()!.title}」吗？删除后无法恢复。`
        }
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) pendingDeleteSubtask.set(null);
        }}
        onConfirm={() => {
          const target = pendingDeleteSubtask();
          pendingDeleteSubtask.set(null);
          if (target) void deleteSubtask(target);
        }}
      />
      <Dialog
        open={pendingDeleteComment() != null}
        title="删除评论"
        testID="detail-delete-comment-dialog"
        summary={`确定要删除这条评论吗？删除后无法恢复。`}
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) pendingDeleteComment.set(null);
        }}
        onConfirm={() => {
          const target = pendingDeleteComment();
          pendingDeleteComment.set(null);
          if (target) void deleteComment(target);
        }}
      />
      <Dialog
        open={removeTarget() != null}
        title="移除附件"
        summary={`确定要移除「${removeTarget()?.name ?? ""}」吗？仅解除与任务的关联。`}
        cancelText="取消"
        confirmText="移除"
        destructive
        onOpenChange={(e) => {
          if (!e.open) removeTarget.set(null);
        }}
        onConfirm={() => {
          const target = removeTarget();
          removeTarget.set(null);
          if (target) void removeAttachment(target.taskId, target.linkId);
        }}
      />
      </View>
    </View>
  );
}

/** 子任务树扁平化（DFS 序 + 缩进深度；断链/环回落顶层兜底）。 */
function flattenSubtasks(subtasks: Subtask[]): { subtask: Subtask; depth: number }[] {
  const ids = new Set(subtasks.map((item) => item.uuid));
  const children = new Map<string | null, Subtask[]>();
  for (const sub of subtasks) {
    const parent =
      sub.parent_uuid != null && sub.parent_uuid !== sub.uuid && ids.has(sub.parent_uuid)
        ? sub.parent_uuid
        : null;
    const bucket = children.get(parent) ?? [];
    bucket.push(sub);
    children.set(parent, bucket);
  }
  const out: { subtask: Subtask; depth: number }[] = [];
  const seen = new Set<number>();
  const visit = (parent: string | null, depth: number) => {
    for (const sub of children.get(parent) ?? []) {
      if (seen.has(sub.id)) continue;
      seen.add(sub.id);
      out.push({ subtask: sub, depth });
      visit(sub.uuid, depth + 1);
    }
  };
  visit(null, 0);
  for (const sub of subtasks) {
    if (!seen.has(sub.id)) out.push({ subtask: sub, depth: 0 });
  }
  return out;
}

function projectName(task: TaskDetail): string {
  if (task.project_id == null) return "收件箱";
  return projects().find((project) => project.id === task.project_id)?.title ?? "收件箱";
}

function startLabel(task: TaskDetail): string {
  if (task.start_date == null) return "未设置";
  return formatDue(task.start_date, todayZero());
}

function reminderGroups(task: TaskDetail | null) {
  return buildReminderOptionGroups({
    dueMs: task?.due_date ?? null,
    endMs: task
      ? reminderEndMs({
          start_date: task.start_date,
          due_date: task.due_date,
          duration_minutes: task.duration_minutes,
        })
      : null,
  });
}
