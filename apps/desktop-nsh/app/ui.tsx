// 壳层与列表：标题栏、侧栏、视图头、任务行/分组、空态、轻提示宿主。
import { appInfo, computed, effect, Image, keymap, List, signal, Text, token, untracked, View, windowSize } from "nsh";
import appIcon from "../assets/icon.png";
import { TitleBar, Tooltip } from "nsh/base";
import { windowState } from "nsh/desktop";
import {
  Badge,
  Button,
  Checkbox,
  DropdownMenu,
  DropdownMenuItem,
  Dialog,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubTrigger,
  Icon,
  IconButton,
  NavigationBar,
  NavigationBarItem,
  ScrollArea,
  SearchBar,
  TextField,
} from "./kit";
import { toolbarToFilterConditions } from "./filterform";
import {
  activeFilterId,
  activeLabelId,
  activeProjectId,
  addComment,
  addReminder,
  appearanceMode,
  setWindowPinned,
  windowPinned,
  clearThemePreset,
  customThemeId,
  setAppearance,
  themePresetId,
  archivedProjects,
  applySavedFilter,
  batchMode,
  capacityBudget,
  clearListFilters,
  clearSelection,
  clearStatusFilters,
  commandPaletteOpen,
  counts,
  createTaskFromQuickInput,
  descPreviewDelayMs,
  descPreviewEnabled,
  listRowHeight,
  listRowHeightClass,
  dismissToast,
  archiveProject,
  deleteProject,
  detailPaneOpen,
  editProjectTarget,
  deleteTask,
  dropProject,
  dropTaskOnList,
  duplicateTask,
  globalSearchOpen,
  triageOpen,
  weeklyReviewOpen,
  weeklyReviewProjectId,
  priorityFilter,
  quickDue,
  refresh as refreshData,
  setMyDay,
  setPriorityFilter,
  statusFilters,
  tasks,
  tasksTruncated,
  toggleFavorite,
  toggleStatusFilter,
  toggleTaskLabelById,
  labels,
  labelsByTask,
  logbookFiltersActive,
  logbookProject,
  logbookRange,
  logbookSummary,
  resetLogbookFilters,
  setLogbookProject,
  setLogbookRange,
  listDoneProgress,
  listRows,
  masterPasswordEnabled,
  newLabelOpen,
  overdueBarCollapsed,
  setOverdueBarCollapsed,
  newProjectOpen,
  newTaskOpen,
  openSavedFilterDelete,
  openSavedFilterEditor,
  openSettings,
  patchTask,
  perfProbeActive,
  reportPerfScroll,
  projectCount,
  projects,
  projectTree,
  restoreProject,
  rolloverOverdue,
  savedFilters,
  selectedIds,
  selectView,
  selectedTaskId,
  selectTask,
  setSidebarCollapsed,
  setCapacityBudget,
  setLayoutMode,
  setShowDone,
  setSortDir,
  setSortKey,
  showDone,
  sidebarCollapsed,
  syncProgress,
  syncRunning,
  REPEAT_LABELS,
  searchQuery,
  showToast,
  sortDir,
  sortKey,
  layout,
  syncConfig,
  syncCrypto,
  syncError,
  syncRunPhase,
  syncState,
  runSyncNow,
  request,
  taskById,
  taskContextMenu,
  taskHasFlag,
  taskReminders,
  toast,
  toggleSelectTask,
  toggleTask,
  todayZero,
  view,
  viewDefaultDueMs,
  viewTitle,
  visibleTasks,
} from "./store";
import type { ListRow, ViewKey } from "./store";
import type { Project, SavedFilter, SyncCryptoStatus, Task } from "./types";
import { DAY, formatDateTime, formatDue, formatDueTime, isOverdue, priorityColor, PRIORITY_LABEL, tagBg, tagFg } from "./format";
import { parseQuickInput } from "./nlp";
import { listColumnsVisible, shortLayout, workspaceWidth } from "./layout";
import { syncProgressLabel } from "./syncprogress";
import {
  deriveSyncStatus,
  estimateNextSyncAt,
  formatLastSynced,
  formatNextSync,
  syncStatusLabel,
} from "./syncstatus";
import { BatchActionBar } from "./batch_bar";
import { planDayOpen } from "./dialogs";
import { MarkdownView } from "./markdown";
import {
  buildQuickDateOptions,
  buildQuickDateTimeOptions,
  buildReminderOptionGroups,
  reminderEndMs,
} from "./quickdates";
import { DatePickerDialog } from "./date_picker";
import {
  parseProjectDrag,
  parseTaskDrag,
  placementForY,
  type DropPlacement,
  type ProjectDropMode,
} from "./drag";
import {
  capacityHint,
  capacityStatus,
  doneTodayCount,
  formatMinutesShort,
  parseCapacityBudget,
  todayLoadMinutes,
} from "./capacity";
import type { ListRef, Signal } from "nsh";

/** 列表行拖拽落点提示（虚拟化行共享的瞬态信号；拖拽结束/离开即清）。 */
const taskDropHint = signal<{ taskId: number; placement: DropPlacement } | null>(null);
/** 项目树拖拽落点提示：before/after 行内指示线、nest 高亮目标行、root 高亮分区头。 */
const projectDropHint = signal<{ id: number; mode: ProjectDropMode } | null>(null);
/** 列表键盘导航当前行（j/k/↑/↓ 移动，Enter/Space 打开详情；切换视图清空）。 */
const listActiveTaskId = signal<number | null>(null);
/** 侧栏项目文件夹折叠集合（会话内态，按项目 uuid 记账，对齐 Tauri）。 */
const collapsedFolders = signal<ReadonlySet<string>>(new Set());
/** 项目右键菜单锚点（活跃或已归档项目共用）。 */
const projectContextMenu = signal<{
  x: number;
  y: number;
  projectId: number;
  archived?: boolean;
} | null>(null);

/** 关闭项目右键菜单（根级 Esc 与外部动作复用）。 */
export function closeProjectContextMenu() {
  projectContextMenu.set(null);
}

const NAV_ITEMS: { key: ViewKey; label: string; icon: string; countKey?: keyof Counts }[] = [
  { key: "myday", label: "我的一天", icon: "HomeScreen", countKey: "myDay" },
  { key: "all", label: "全部任务", icon: "All", countKey: "all" },
  { key: "undone", label: "未完成", icon: "ListTodo", countKey: "undone" },
  { key: "done", label: "已完成", icon: "Logbook", countKey: "done" },
  { key: "today", label: "今天", icon: "Schedule", countKey: "today" },
  { key: "planned", label: "计划内", icon: "Calendar", countKey: "planned" },
  { key: "week", label: "近7天", icon: "Date", countKey: "week" },
  { key: "favorite", label: "收藏", icon: "Favorites", countKey: "favorite" },
  { key: "review", label: "回顾", icon: "Review" },
];

const BOTTOM_ITEMS: { key: ViewKey; label: string; icon: string; countKey?: keyof Counts }[] = [
  { key: "myday", label: "我的一天", icon: "HomeScreen", countKey: "myDay" },
  { key: "today", label: "今天", icon: "Schedule", countKey: "today" },
  { key: "inbox", label: "收件箱", icon: "Email", countKey: "inbox" },
  { key: "all", label: "全部任务", icon: "All", countKey: "undone" },
  { key: "settings", label: "设置", icon: "Settings" },
];

type Counts = {
  all: number;
  undone: number;
  done: number;
  today: number;
  week: number;
  favorite: number;
  myDay: number;
  inbox: number;
  planned: number;
};

let titlebarSearchInput: { focus(): void } | null = null;

/** 聚焦标题栏搜索框（Ctrl+F 等快捷键入口）。 */
export function focusTitlebarSearch() {
  try {
    titlebarSearchInput?.focus();
  } catch {
    // 输入框未挂载/无窗口环境
  }
}

/** 标题栏搜索宽：280–480 随视口 30% 伸缩（GPUI chrome 同口径）。 */
function titlebarSearchWidth(): number {
  return Math.round(Math.max(280, Math.min(480, windowSize().width * 0.30)));
}

/** 窗口控制按钮（Arke caption）：32×32 圆角 8、间距 2；图标 16 muted，关闭 hover 主题 danger 底 + on_danger。 */
function WindowButton(props: {
  control: "minimize" | "maximize" | "close";
  icon: () => string;
  label: () => string;
}) {
  const hover = signal(false);
  const danger = props.control === "close";
  const background = () => {
    if (!hover()) return "transparent";
    return danger ? token("destructive") : token("tile");
  };
  const iconColor = () => {
    if (hover() && danger) return token("destructive-foreground");
    return token("muted-foreground");
  };
  return (
    <View
      desktop={{ windowControl: props.control }}
      class="w-[32px] h-[32px] shrink-0 items-center justify-center rounded-[8px]"
      style={{ backgroundColor: background() }}
      role="button"
      accessibilityLabel={props.label()}
      onMouseEnter={() => hover.set(true)}
      onMouseLeave={() => hover.set(false)}
    >
      <Icon name={props.icon()} size="md" color={iconColor()} />
    </View>
  );
}

/** 窗口置顶钮：GPUI caption 第 4 钮（位于三窗控之前，开启时强调色图标）。 */
function WindowPinButton() {
  const hover = signal(false);
  const label = () => (windowPinned() ? "取消窗口置顶" : "窗口置顶");
  return (
    <View
      testID="window-pin"
      class="w-[32px] h-[32px] shrink-0 items-center justify-center rounded-[8px]"
      style={{ backgroundColor: hover() ? token("tile") : "transparent" }}
      role="button"
      accessibilityLabel={label()}
      tooltip={
        <View class="rounded-[8px] bg-primary px-[8px] py-[4px]">
          <Text class="text-[12px] text-primary-foreground">{label()}</Text>
        </View>
      }
      onMouseEnter={() => hover.set(true)}
      onMouseLeave={() => hover.set(false)}
      onPress={() => setWindowPinned(!windowPinned())}
    >
      <Icon
        name="Pin"
        size="md"
        color={windowPinned() ? token("primary") : token("muted-foreground")}
      />
    </View>
  );
}

/** 顶部 48 高自绘标题栏（GPUI chrome：品牌 248 + 居中搜索 + 动作钮 + 窗控 32×32 圆角）。 */
/** 标题栏云同步状态钮（对齐 Tauri SyncStatusButton：状态派生 + 悬浮详情 + 点击立即同步/前往设置）。 */
function SyncStatusButton() {
  const status = () =>
    deriveSyncStatus({
      hasConfig: syncConfig() != null,
      hasPassword: syncCrypto().hasPassword,
      isUnlocked: syncCrypto().unlocked,
      runPhase: syncRunning() ? "syncing" : syncRunPhase(),
    });
  const label = () => syncStatusLabel(status(), syncCrypto().hasPassword);
  const nextAt = () => estimateNextSyncAt(syncConfig());
  const lastSynced = () =>
    syncConfig()?.last_synced_at ?? syncState()?.last_synced_at ?? null;
  const dotColor = () => {
    switch (status()) {
      case "success":
      case "syncing":
        return token("primary");
      case "error":
        return token("destructive");
      case "locked":
        return token("titanium");
      default:
        return token("titanium-2");
    }
  };
  const onPress = async () => {
    if (syncRunning()) {
      showToast("已有同步任务在进行中（可在设置页取消）");
      return;
    }
    if (syncConfig() == null) {
      openSettings("sync");
      return;
    }
    let crypto = syncCrypto();
    try {
      crypto = await request<SyncCryptoStatus>("sync.crypto.status");
    } catch {
      // 读状态失败按本地态判定
    }
    if (!crypto.hasPassword || !crypto.unlocked) {
      openSettings("sync");
      return;
    }
    await runSyncNow();
  };
  return (
    <View
      testID="sync-status-button"
      role="button"
      accessibilityLabel={`云同步：${label()}`}
      tooltip={
        <View class="max-w-[300px] flex-col gap-[2px] p-[10px] rounded-[14px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.12)]">
          <Text class="text-[13px] font-semibold text-foreground">{label()}</Text>
          <Text class="text-[12px] text-muted-foreground">
            上次同步：{formatLastSynced(lastSynced())}
          </Text>
          <Text class="text-[12px] text-muted-foreground">
            下次自动同步：{formatNextSync(nextAt())}
          </Text>
          <If when={status() === "error" && syncError() !== ""}>
            <Text class="text-[12px] text-destructive">原因：{syncError()}</Text>
          </If>
          <Text class="text-[12px] text-muted-foreground">
            {status() === "syncing"
              ? "同步进行中…"
              : status() === "unconfigured" || status() === "locked"
                ? "点击前往设置"
                : "点击立即同步"}
          </Text>
        </View>
      }
      onPress={() => void onPress()}
      class="h-[28px] w-[28px] items-center justify-center rounded-full border border-border bg-card hover:bg-muted active:bg-accent transition duration-150 ease-out motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
    >
      <View class="relative h-[16px] w-[16px] items-center justify-center">
        <Icon name="Refresh" size="xs" />
        <View
          class="absolute right-[0px] bottom-[0px] h-[6px] w-[6px] rounded-full border border-card"
          style={{ backgroundColor: dotColor() }}
        />
      </View>
    </View>
  );
}

export function Titlebar() {
  const searchWidth = () => titlebarSearchWidth();
  const searchLeft = () => Math.round((windowSize().width - searchWidth()) / 2);
  const maximized = () => windowState()?.mode === "maximized";
  return (
    <TitleBar testID="titlebar" class="relative h-[48px] w-full flex-row items-center bg-transparent">
      <View class="w-[248px] shrink-0 flex-row items-center gap-[10px] pl-[16px]">
        <Image src={appIcon} class="w-[24px] h-[24px] shrink-0" />
        <Text class="text-[14px] text-foreground">循迹</Text>
      </View>
      <View class="flex-1" />
      <View class="flex-row items-center gap-[2px] pr-[4px]">
        <SyncStatusButton />
        <IconButton
          icon="Refresh"
          size="sm"
          glass={false}
          accessibilityLabel="刷新数据"
          onPress={() => void refreshData()}
        />
        <IconButton
          icon={
            appearanceMode() === "light"
              ? "Sun"
              : appearanceMode() === "dark"
                ? "Moon"
                : "Monitor"
          }
          size="sm"
          glass={false}
          accessibilityLabel={`切换主题（当前${
            appearanceMode() === "system" ? "跟随系统" : appearanceMode() === "light" ? "浅色" : "深色"
          }）`}
          onPress={() => {
            const next =
              appearanceMode() === "system"
                ? "light"
                : appearanceMode() === "light"
                  ? "dark"
                  : "system";
            setAppearance(next);
          }}
        />
      </View>
      <View class="h-[20px] w-[1px] mx-[6px] bg-border" />
      <View testID="window-controls" class="h-[48px] flex-row items-center gap-[2px] pr-[8px]">
        <WindowPinButton />
        <WindowButton
          control="minimize"
          icon={() => "Minus"}
          label={() => "最小化"}
        />
        <WindowButton
          control="maximize"
          icon={() => (maximized() ? "Copy" : "Square")}
          label={() => (maximized() ? "还原" : "最大化")}
        />
        <WindowButton
          control="close"
          icon={() => "Close"}
          label={() => "关闭"}
        />
      </View>
      <If when={windowSize().width >= 840}>
        <View
          testID="titlebar-search"
          class="absolute"
          style={{
            left: searchLeft(),
            top: 8,
            width: searchWidth(),
          }}
        >
          <SearchBar
            value={searchQuery()}
            placeholder="搜索任务名称、项目或标签"
            shortcut="Ctrl+F"
            accessibilityLabel="全局搜索"
            inputRef={(ref) => {
              titlebarSearchInput = ref;
            }}
            onChange={(e) => searchQuery.set(e.value)}
            onSearch={(e) => searchQuery.set(e.value)}
          />
        </View>
      </If>
    </TitleBar>
  );
}

/** 项目/标签行：Argus 30 高、圆角 12、色点 7；选中用 accent 软底。 */
function DataRow(props: {
  label: string;
  dotColor: string;
  selected: boolean;
  count?: number;
  indent?: number;
  projectId?: number;
  testID?: string;
  hasChildren?: boolean;
  collapsed?: boolean;
  onToggleCollapse?: () => void;
  onContextMenu?: (event: { pagePosition: { x: number; y: number } }) => void;
  onPress: () => void;
}) {
  const hintMode = () => {
    const hint = projectDropHint();
    return props.projectId != null && hint != null && hint.id === props.projectId
      ? hint.mode
      : null;
  };
  const rowStyle = () => {
    const base: Record<string, unknown> = { paddingLeft: 8 + (props.indent ?? 0) * 12 };
    const mode = hintMode();
    if (mode === "before") {
      return { ...base, boxShadow: `inset 0 2px 0 0 ${token("primary")}` };
    }
    if (mode === "after") {
      return { ...base, boxShadow: `inset 0 -2px 0 0 ${token("primary")}` };
    }
    if (mode === "nest") {
      return { ...base, boxShadow: `inset 0 0 0 2px ${token("primary")}` };
    }
    return base;
  };
  const acceptsProject = (value: unknown) => {
    if (props.projectId == null) return false;
    const payload = parseProjectDrag(value);
    return payload != null && payload.id !== props.projectId;
  };
  return (
    <View
      testID={props.testID}
      dragValue={
        props.projectId != null
          ? { kind: "project", id: props.projectId }
          : undefined
      }
      dragPreview={
        props.projectId != null ? (
          <View class="h-[26px] flex-row items-center gap-[6px] px-[10px] rounded-full bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.18)]">
            <View
              class="w-[7px] h-[7px] rounded-full"
              style={{ backgroundColor: props.dotColor }}
            />
            <Text class="text-[12px] text-foreground">{props.label}</Text>
          </View>
        ) : undefined
      }
      canDrop={props.projectId != null ? acceptsProject : undefined}
      onDragOver={
        props.projectId == null
          ? undefined
          : (event) => {
              // 行内右移（过宽度的 62%）判为嵌套子项，否则按上下半区判前置/后置重排。
              const mode: ProjectDropMode =
                event.width > 0 && event.x >= event.width * 0.62
                  ? "nest"
                  : placementForY(event.y, event.height) === "after"
                    ? "after"
                    : "before";
              const previous = projectDropHint();
              if (previous == null || previous.id !== props.projectId || previous.mode !== mode) {
                projectDropHint.set({ id: props.projectId!, mode });
              }
            }
      }
      onDragLeave={
        props.projectId == null
          ? undefined
          : () => {
              if (projectDropHint()?.id === props.projectId) projectDropHint.set(null);
            }
      }
      onDrop={
        props.projectId == null
          ? undefined
          : (event) => {
              const payload = parseProjectDrag(event.value);
              const mode: ProjectDropMode =
                event.width > 0 && event.x >= event.width * 0.62
                  ? "nest"
                  : placementForY(event.y, event.height) === "after"
                    ? "after"
                    : "before";
              projectDropHint.set(null);
              if (payload == null || payload.id === props.projectId) return;
              void dropProject(payload.id, props.projectId!, mode);
            }
      }
      class={
        props.selected
          ? "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] pr-[8px] rounded-[8px] border border-border bg-[var(--surface-container-high)] data-dragging:opacity-45 transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
          : "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] pr-[8px] rounded-[8px] hover:bg-muted active:bg-accent data-dragging:opacity-45 transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      }
      style={rowStyle()}
      role="button"
      accessibilityLabel={props.label}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
      onContextMenu={props.onContextMenu}
    >
      <View
        class="w-[24px] h-[24px] shrink-0 items-center justify-center"
        style={{ backgroundColor: "transparent" }}
      >
        <Icon name="Folder" size="sm" color={props.dotColor} />
      </View>
      <Text
        class={
          props.selected
            ? "flex-1 min-w-0 text-[14px] font-medium text-foreground line-clamp-1"
            : "flex-1 min-w-0 text-[14px] text-foreground line-clamp-1"
        }
      >
        {props.label}
      </Text>
      <If when={(props.count ?? 0) > 0}>
        <Text
          class="shrink-0 text-[12px] text-muted-foreground"
        >
          {props.count}
        </Text>
      </If>
      {/* 折叠箭头钉在行尾最右（对齐 Tauri：叶子行零占位，不在图标前留死带）。 */}
      <If when={props.hasChildren === true}>
        <View
          class="w-[20px] h-[22px] shrink-0 items-center justify-center rounded-[6px] hover:bg-muted active:bg-muted"
          role="button"
          accessibilityLabel={`${props.collapsed === true ? "展开" : "折叠"}项目 ${props.label}`}
          onPress={() => props.onToggleCollapse?.()}
        >
          <Icon name={props.collapsed === true ? "ChevronRight" : "ChevronDown"} size="xs" />
        </View>
      </If>
    </View>
  );
}

function SidebarSection(props: {
  title: string;
  action?: () => void;
  actionLabel?: string;
  dropRoot?: boolean;
}) {
  const rootOver = () => {
    const hint = projectDropHint();
    return props.dropRoot === true && hint?.id === 0 && hint.mode === "root";
  };
  return (
    <View
      class={
        rootOver()
          ? "h-[32px] flex-row items-center justify-between px-[8px] rounded-[8px] bg-accent"
          : "h-[32px] flex-row items-center justify-between px-[8px]"
      }
      testID={`sidebar-section-${props.title}`}
      canDrop={
        props.dropRoot === true
          ? (value: unknown) => parseProjectDrag(value) != null
          : undefined
      }
      onDragOver={
        props.dropRoot === true
          ? () => {
              const previous = projectDropHint();
              if (previous?.id !== 0 || previous.mode !== "root") {
                projectDropHint.set({ id: 0, mode: "root" });
              }
            }
          : undefined
      }
      onDragLeave={
        props.dropRoot === true
          ? () => {
              if (projectDropHint()?.id === 0) projectDropHint.set(null);
            }
          : undefined
      }
      onDrop={
        props.dropRoot === true
          ? (event) => {
              const payload = parseProjectDrag(event.value);
              projectDropHint.set(null);
              if (payload != null) void dropProject(payload.id, 0, "root");
            }
          : undefined
      }
    >
      <Text class="text-[14px] font-semibold text-muted-foreground">{props.title}</Text>
      <If when={props.action != null}>
        <IconButton
          icon="Add"
          size="xs"
          accessibilityLabel={props.actionLabel ?? "新建"}
          onPress={() => props.action?.()}
        />
      </If>
    </View>
  );
}

/**
 * 官方三档响应式断点（`AdaptiveUtils.kt`，与 GPUI 三档同源）：
 * ≥840 显示侧栏（≥1200 展开 184，840–1199 折叠 48），<840 隐藏侧栏改底部 `NavigationBar`。
 */
export function railVisible(): boolean {
  // GPUI 口径：侧栏常驻（窄窗仍显示折叠 rail，不再隐藏侧栏也没有底部导航）。
  return true;
}

/** ≥1200 才允许展开侧栏（`EXPAND_RAIL_WIDTH`）；以下宽度强制折叠 48。 */
export function railExpanded(): boolean {
  return windowSize().width >= 1200;
}

/** 单个导航目标（GPUI `shell::nav_row`）：32 高、mx 8、px 8、gap 8、圆角 8；
 * 选中 = 中性纸面填充 + 1px hairline，图标 16，标签 14，计数 11。 */
function NavRow(props: {
  label: string;
  icon: string;
  selected: boolean;
  count?: number;
  collapsed: boolean;
  onPress: () => void;
}) {
  if (props.collapsed) {
    return (
      <View
        class={
          props.selected
            ? "w-[36px] h-[36px] shrink-0 items-center justify-center rounded-[8px] bg-[var(--surface-container-high)] border border-border transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
            : "w-[36px] h-[36px] shrink-0 items-center justify-center rounded-[8px] hover:bg-muted active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
        }
        accessibilityLabel={props.label}
        accessibilityState={{ selected: props.selected }}
        onPress={props.onPress}
      >
        <Icon
          name={props.icon as never}
          size="sm"
          color={props.selected ? token("primary") : token("muted-foreground")}
        />
      </View>
    );
  }
  return (
    <View
      class={
        props.selected
          ? "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[8px] border border-border bg-[var(--surface-container-high)] transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
          : "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[8px] hover:bg-muted active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      }
      accessibilityLabel={props.label}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
    >
      <Icon
        name={props.icon as never}
        size="sm"
        color={props.selected ? token("on-surface") : token("muted-foreground")}
      />
      <Text
        class={
          props.selected
            ? "flex-1 min-w-0 text-[14px] font-medium text-foreground line-clamp-1"
            : "flex-1 min-w-0 text-[14px] text-foreground line-clamp-1"
        }
      >
        {props.label}
      </Text>
      <If when={(props.count ?? 0) > 0}>
        <Text
          class={
            props.selected
              ? "shrink-0 text-[11px] text-primary"
              : "shrink-0 text-[11px] text-muted-foreground"
          }
        >
          {props.count}
        </Text>
      </If>
    </View>
  );
}

/** 侧栏筛选器行：hover / 键盘焦点显出编辑与删除，激活行整行强调色；删除走全局确认弹层。 */
function FilterRow(props: { filter: SavedFilter }) {
  const hover = signal(false);
  const active = () => activeFilterId() === props.filter.id;
  const actionsVisible = () => hover() || active();
  return (
    <View
      testID={`filter-row-${props.filter.id}`}
      class={
        active()
          ? "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[8px] border border-border bg-[var(--surface-container-high)] transition-colors duration-150 motion-reduce:transition-none"
          : "h-[32px] mx-[8px] shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[8px] hover:bg-muted active:bg-accent transition-colors duration-150 motion-reduce:transition-none"
      }
      onMouseEnter={() => hover.set(true)}
      onMouseLeave={() => hover.set(false)}
    >
      <View
        class="flex-1 min-w-0 h-full flex-row items-center gap-[8px] rounded-[8px] focus-visible:ring-2 focus-visible:ring-primary/50"
        role="button"
        accessibilityLabel={props.filter.name}
        accessibilityState={{ selected: active() }}
        onPress={() => {
          selectView("all");
          applySavedFilter(props.filter.id);
        }}
      >
        <View
          class="w-[24px] h-[24px] shrink-0 items-center justify-center"
        >
          <Icon name="Filter" size="sm" color={token("muted-foreground")} />
        </View>
        <Text
          class={
            active()
              ? "flex-1 min-w-0 text-[14px] font-medium text-foreground line-clamp-1"
              : "flex-1 min-w-0 text-[14px] text-foreground line-clamp-1"
          }
        >
          {props.filter.name}
        </Text>
      </View>
      <View
        class={
          actionsVisible()
            ? "shrink-0 flex-row items-center gap-[1px] opacity-100 focus-within:opacity-100 transition-opacity duration-150 motion-reduce:transition-none"
            : "shrink-0 flex-row items-center gap-[1px] opacity-0 focus-within:opacity-100 transition-opacity duration-150 motion-reduce:transition-none"
        }
      >
        <IconButton
          icon="Edit"
          size="xs"
          accessibilityLabel={`编辑筛选器 ${props.filter.name}`}
          onPress={() => openSavedFilterEditor({ filter: props.filter })}
        />
        <IconButton
          icon="Delete"
          size="xs"
          accessibilityLabel={`删除筛选器 ${props.filter.name}`}
          onPress={() => openSavedFilterDelete(props.filter)}
        />
      </View>
    </View>
  );
}

/**
 * Argus 侧导航：展开 184 / 折叠 48（自绘，完全对齐 GPUI 几何）
 * 无法覆写）；智能视图 + 项目/标签树 + 底部统计·回收站·设置。
 */
export function Sidebar() {
  const collapsed = () => sidebarCollapsed() || !railExpanded();
  const archivedOpen = signal(false);

  const hasProjectChildren = (project: Project) =>
    projects().some((row) => row.parent_uuid === project.uuid);

  const toggleFolder = (uuid: string) => {
    const next = new Set(collapsedFolders());
    if (next.has(uuid)) next.delete(uuid);
    else next.add(uuid);
    collapsedFolders.set(next);
  };

  // 展开态项目树：沿用 store.projectTree 口径，折叠文件夹的后代隐藏。
  const sidebarTree = computed(() => {
    const list = projects()
      .slice()
      .sort((a, b) => a.sort_order - b.sort_order || a.id - b.id);
    const byUuid = new Map(list.map((project) => [project.uuid, project]));
    const children = new Map<string | null, Project[]>();
    for (const project of list) {
      const parent =
        project.parent_uuid != null && byUuid.has(project.parent_uuid)
          ? project.parent_uuid
          : null;
      const bucket = children.get(parent) ?? [];
      bucket.push(project);
      children.set(parent, bucket);
    }
    const out: { project: Project; depth: number }[] = [];
    const seen = new Set<number>();
    const folded = collapsedFolders();
    const visit = (parent: string | null, depth: number, hidden: boolean) => {
      for (const project of children.get(parent) ?? []) {
        if (seen.has(project.id)) continue;
        seen.add(project.id);
        if (!hidden) out.push({ project, depth });
        visit(project.uuid, depth + 1, hidden || folded.has(project.uuid));
      }
    };
    visit(null, 0, false);
    return out;
  });

  return (
    <View
      class={
        collapsed()
          ? "w-[52px] h-full shrink-0 flex-col px-[4px] py-[4px]"
          : "w-[248px] h-full shrink-0 flex-col"
      }
    >
      <View class="flex-1 min-h-0 w-full flex-col">
      <View
        class={
          collapsed()
            ? "flex-1 min-h-0 w-full flex-col items-center gap-[2px] pt-[6px]"
            : "flex-1 min-h-0 w-full flex-col gap-[2px] pt-[6px] pb-[4px]"
        }
      >
        <ScrollArea class="flex-1 min-h-0 w-full" testID="sidebar-scroll">
          <View
            class={
              collapsed()
                ? "w-full flex-col items-center gap-[2px] pb-[6px]"
                : "pb-[6px] flex-col gap-[2px]"
            }
          >
          <If when={collapsed() && railExpanded()}>
            <IconButton
              icon="SidebarExpand"
              size="sm"
              glass={false}
              accessibilityLabel="展开侧栏"
              onPress={() => setSidebarCollapsed(false)}
            />
          </If>
          <If when={!collapsed()}>
            <View
              testID="sidebar-section-视图"
              class="h-[32px] flex-row items-center justify-between px-[8px]"
            >
              <Text class="text-[14px] font-semibold text-muted-foreground">视图</Text>
              <IconButton
                icon="SidebarCollapse"
                size="xs"
                glass={false}
                accessibilityLabel="折叠侧栏"
                onPress={() => setSidebarCollapsed(true)}
              />
            </View>
          </If>
          <Each of={NAV_ITEMS} key={(item) => item.key}>
              {(item) => (
                <NavRow
                  label={item().label}
                  icon={item().icon}
                  selected={view() === item().key}
                  count={item().countKey ? counts()[item().countKey!] : undefined}
                  collapsed={collapsed()}
                  onPress={() => selectView(item().key)}
                />
              )}
            </Each>
            <If when={!collapsed()}>
              <SidebarSection
                title="筛选器"
                actionLabel="保存当前筛选"
                action={() => openSavedFilterEditor()}
              />
              <Each of={savedFilters()} key={(filter) => filter.id}>
                {(filter) => <FilterRow filter={filter()} />}
              </Each>
              <SidebarSection
                title="项目"
                actionLabel="新建项目"
                action={() => newProjectOpen.set(true)}
                dropRoot
              />
              <Each of={sidebarTree()} key={(node) => node.project.id}>
                {(node) => (
                  <DataRow
                    testID={`project-row-${node().project.id}`}
                    projectId={node().project.id}
                    label={node().project.title}
                    dotColor={node().project.hex_color}
                    selected={view() === "project" && activeProjectId() === node().project.id}
                    count={projectCount(node().project.id)}
                    indent={node().depth}
                    hasChildren={hasProjectChildren(node().project)}
                    collapsed={collapsedFolders().has(node().project.uuid)}
                    onToggleCollapse={() => toggleFolder(node().project.uuid)}
                    onContextMenu={(event) =>
                      projectContextMenu.set({
                        x: event.pagePosition.x,
                        y: event.pagePosition.y,
                        projectId: node().project.id,
                      })
                    }
                    onPress={() => selectView("project", node().project.id)}
                  />
                )}
              </Each>
              <NavRow
                label="未分组"
                icon="Inbox"
                selected={view() === "ungrouped"}
                count={counts().inbox}
                collapsed={collapsed()}
                onPress={() => selectView("ungrouped")}
              />

              <If when={archivedProjects().length > 0}>
                <View
                  testID="sidebar-archived-header"
                  class="h-[28px] flex-row items-center gap-[4px] px-[8px] pt-[6px] rounded-[10px] hover:bg-muted active:bg-muted transition-colors duration-150 motion-reduce:transition-none"
                  role="button"
                  accessibilityLabel="已归档项目"
                  onPress={() => archivedOpen.set(!archivedOpen())}
                >
                  <Icon name={archivedOpen() ? "ChevronDown" : "ChevronRight"} size="xs" />
                  <Text class="flex-1 text-[12px] font-semibold text-muted-foreground">已归档</Text>
                  <Text class="text-[12px] text-muted-foreground">
                    {archivedProjects().length}
                  </Text>
                </View>
                <If when={archivedOpen()}>
                  <Each of={archivedProjects()} key={(project) => project.id}>
                    {(project) => (
                      <DataRow
                        label={project().title}
                        dotColor={project().hex_color}
                        selected={false}
                        onContextMenu={(event) =>
                          projectContextMenu.set({
                            x: event.pagePosition.x,
                            y: event.pagePosition.y,
                            projectId: project().id,
                            archived: true,
                          })
                        }
                        onPress={() => selectView("project", project().id)}
                      />
                    )}
                  </Each>
                </If>
              </If>

            </If>
          </View>
        </ScrollArea>

        <View
          class={
            collapsed()
              ? "w-full shrink-0 flex-col items-center gap-[2px] px-[4px] pt-[4px] pb-[4px]"
              : "w-full shrink-0 flex-row items-center gap-[2px] px-[8px] pt-[4px] pb-[4px]"
          }
        >
          <IconButton
            icon="Settings"
            size="sm"
            glass={false}
            accessibilityLabel="设置"
            onPress={() => selectView("settings")}
          />
          <IconButton
            icon="Info"
            size="sm"
            glass={false}
            accessibilityLabel="关于"
            onPress={() => selectView("about")}
          />
          <IconButton
            icon="DigitalStatistics"
            size="sm"
            glass={false}
            accessibilityLabel="统计"
            onPress={() => selectView("stats")}
          />
          <If when={!collapsed()}>
            <View class="flex-1" />
          </If>
          <IconButton
            icon="Delete"
            size="sm"
            glass={false}
            accessibilityLabel="回收站"
            onPress={() => selectView("trash")}
          />
        </View>
      </View>
      </View>
    </View>
  );
}


/** <840 官方底部导航：五个常驻目的地；其余视图与项目/标签走页头「更多」的窄窗补位条目。 */
export function BottomNav() {
  return (
    <NavigationBar displayMode="iconWithSelectedLabel">
      <Each of={BOTTOM_ITEMS} key={(item) => item.key}>
        {(item) => (
          <NavigationBarItem
            label={item().label}
            icon={item().icon as never}
            selected={view() === item().key}
            badge={
              item().countKey != null && counts()[item().countKey!] > 0 ? (
                <Badge variant="secondary" text={String(counts()[item().countKey!])} />
              ) : undefined
            }
            onPress={() => selectView(item().key)}
          />
        )}
      </Each>
    </NavigationBar>
  );
}

/** 主区顶栏：标题 + 搜索 / 新建 / 更多。 */
/** 列表工具条控件：排序 / 过滤 / 批量（GPUI 页工具行口径；原卡内 40px 头已撤）。 */
function ListToolbarControls() {
  const rowCount = () => listRows().filter((row) => row.kind === "task").length;
  return (
    <View class="flex-row items-center gap-[2px]">
      <DropdownMenu
        trigger={
          <Button size="sm" variant={sortKey() !== "manual" ? "primary" : "default"}>
            排序
          </Button>
        }
      >
        <Each
          of={[
            { key: "manual", label: "手工顺序" },
            { key: "due", label: "截止日期" },
            { key: "start", label: "开始时间" },
            { key: "priority", label: "优先级" },
            { key: "title", label: "标题" },
            { key: "created", label: "创建时间" },
            { key: "done_at", label: "完成时间" },
          ]}
          key={(item) => item.key}
        >
          {(item) => (
            <DropdownMenuItem
              checked={sortKey() === item().key}
              onSelect={() => setSortKey(item().key as never)}
            >
              {item().label}
            </DropdownMenuItem>
          )}
        </Each>
        <DropdownMenuSeparator />
        <DropdownMenuItem checked={sortDir() === "asc"} onSelect={() => setSortDir("asc")}>
          升序
        </DropdownMenuItem>
        <DropdownMenuItem checked={sortDir() === "desc"} onSelect={() => setSortDir("desc")}>
          降序
        </DropdownMenuItem>
      </DropdownMenu>
      <DropdownMenu
        trigger={
          <Button
            size="sm"
            variant={statusFilters().length > 0 || priorityFilter() != null ? "primary" : "default"}
            accessibilityLabel="列表过滤"
          >
            过滤
          </Button>
        }
      >
        <Text class="px-[10px] pb-[2px] text-[12px] text-muted-foreground">状态（可多选）</Text>
        <Each
          of={[
            { key: "pending", label: "待办" },
            { key: "doing", label: "进行中" },
            { key: "done", label: "已完成" },
          ]}
          key={(item) => item.key}
        >
          {(item) => (
            <DropdownMenuItem
              checked={statusFilters().includes(item().key as never)}
              closeOnSelect={false}
              onSelect={() => toggleStatusFilter(item().key as never)}
            >
              {item().label}
            </DropdownMenuItem>
          )}
        </Each>
        <DropdownMenuItem
          disabled={statusFilters().length === 0}
          onSelect={() => clearStatusFilters()}
        >
          全部状态
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <Text class="px-[10px] pb-[2px] text-[12px] text-muted-foreground">优先级</Text>
        <DropdownMenuItem
          checked={priorityFilter() == null}
          role="menuitemradio"
          onSelect={() => setPriorityFilter(null)}
        >
          全部优先级
        </DropdownMenuItem>
        <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
          {(level) => (
            <DropdownMenuItem
              checked={priorityFilter() === level()}
              role="menuitemradio"
              onSelect={() => setPriorityFilter(level())}
            >
              {PRIORITY_LABEL[level()]}
            </DropdownMenuItem>
          )}
        </Each>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          disabled={statusFilters().length === 0 && priorityFilter() == null}
          onSelect={() => clearListFilters()}
        >
          清除过滤
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onSelect={() =>
            openSavedFilterEditor({
              conditions: toolbarToFilterConditions({
                statusFilters: statusFilters(),
                priorityFilter: priorityFilter(),
                favoriteOnly: view() === "favorite",
              }),
            })
          }
        >
          保存当前筛选…
        </DropdownMenuItem>
      </DropdownMenu>
      <Button
        size="sm"
        variant={batchMode() ? "primary" : "default"}
        onPress={() => {
          if (batchMode()) clearSelection();
          else batchMode.set(true);
        }}
      >
        批量
      </Button>
      <Text class="text-[12px] text-muted-foreground">{rowCount()} 项</Text>
    </View>
  );
}

export function ViewHeader() {
  const confirmProjectDelete = signal(false);
  const compactHeight = () => shortLayout(windowSize().height);
  const currentProject = () => projects().find((project) => project.id === activeProjectId()) ?? null;
  return (
    <View class="w-full flex-col shrink-0">
      <View class="h-[44px] w-full flex-row items-center gap-[8px] px-[16px]">
        <Text class="flex-1 min-w-0 text-[15px] font-semibold text-foreground">
          {viewTitle()}
        </Text>
        <View class="flex-row items-center gap-[2px]">
          <ListToolbarControls />
          {/* 极短窄窗（<840 且高 <420pt）：搜索行让位给列表，收成页头搜索图标打开全局搜索。 */}
          <If when={windowSize().width < 840 && compactHeight()}>
            <IconButton
              icon="Search"
              accessibilityLabel="全局搜索"
              onPress={() => globalSearchOpen.set(true)}
            />
          </If>
          <DropdownMenu
            trigger={
              <Button
                size="sm"
                variant={activeFilterId() != null ? "primary" : "default"}
              >
                筛选
              </Button>
            }
          >
            <DropdownMenuItem
              checked={activeFilterId() == null}
              onSelect={() => applySavedFilter(null)}
            >
              无筛选
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <Each of={savedFilters()} key={(filter) => filter.id}>
              {(filter) => (
                <DropdownMenuItem
                  checked={activeFilterId() === filter().id}
                  onSelect={() => applySavedFilter(filter().id)}
                >
                  {filter().name}
                </DropdownMenuItem>
              )}
            </Each>
            <If when={savedFilters().length === 0}>
              <DropdownMenuItem disabled>还没有保存的筛选器</DropdownMenuItem>
            </If>
            <DropdownMenuSeparator />
            <DropdownMenuItem
              onSelect={() =>
                openSavedFilterEditor({
                  conditions: toolbarToFilterConditions({
                    statusFilters: statusFilters(),
                    priorityFilter: priorityFilter(),
                    favoriteOnly: view() === "favorite",
                  }),
                })
              }
            >
              保存当前筛选…
            </DropdownMenuItem>
          </DropdownMenu>
          <IconButton
            icon="Add"
            accessibilityLabel="新建任务"
            onPress={() => newTaskOpen.set(true)}
          />
          <IconButton
            icon="PanelRight"
            accessibilityLabel="任务详情"
            selected={detailPaneOpen()}
            onPress={() => {
              // 侧栏弹出时再次点击同一按钮 = 收起返回；关闭时打开空态详情栏。
              if (detailPaneOpen()) selectTask(null);
              else detailPaneOpen.set(true);
            }}
          />
          <If when={view() === "project"}>
            <DropdownMenu
              trigger={
                <IconButton icon="More" accessibilityLabel="项目操作" />
              }
            >
              <DropdownMenuItem
                onSelect={() => {
                  const project = currentProject();
                  if (project) void archiveProject(project);
                }}
              >
                归档 / 恢复项目
              </DropdownMenuItem>
              <DropdownMenuItem destructive onSelect={() => confirmProjectDelete.set(true)}>
                删除项目
              </DropdownMenuItem>
            </DropdownMenu>
          </If>
          <DropdownMenu
            trigger={
              <IconButton icon="More" accessibilityLabel="更多操作" />
            }
          >
              <DropdownMenuItem
                checked={showDone()}
                onSelect={() => setShowDone(!showDone())}
              >
                显示已完成
              </DropdownMenuItem>
              <If when={railExpanded()}>
                <DropdownMenuItem
                  checked={sidebarCollapsed()}
                  onSelect={() => setSidebarCollapsed(!sidebarCollapsed())}
                >
                  折叠侧栏
                </DropdownMenuItem>
              </If>
              <DropdownMenuSeparator />
              <DropdownMenuItem checked={layout() === "list"} onSelect={() => setLayoutMode("list")}>
                列表
              </DropdownMenuItem>
              <DropdownMenuItem checked={layout() === "table"} onSelect={() => setLayoutMode("table")}>
                表格
              </DropdownMenuItem>
              <DropdownMenuItem checked={layout() === "board"} onSelect={() => setLayoutMode("board")}>
                看板
              </DropdownMenuItem>
              <DropdownMenuItem
                checked={layout() === "calendar"}
                onSelect={() => setLayoutMode("calendar")}
              >
                日历
              </DropdownMenuItem>
              <DropdownMenuItem
                checked={layout() === "matrix"}
                onSelect={() => setLayoutMode("matrix")}
              >
                四象限
              </DropdownMenuItem>
              {/* 折叠轨 / 窄窗（<840）缺完整侧栏：视图与项目/标签导航在此补位，展开态不重复。 */}
              <If when={!railExpanded() || sidebarCollapsed()}>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => selectView("week")}>最近 7 天</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => selectView("planned")}>计划内</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => selectView("undone")}>未完成</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => selectView("done")}>已完成</DropdownMenuItem>
                <DropdownMenuItem onSelect={() => selectView("favorite")}>收藏</DropdownMenuItem>
                <DropdownMenuSub
                  trigger={<DropdownMenuSubTrigger icon="Folder">项目</DropdownMenuSubTrigger>}
                >
                  <Each of={projects()} key={(project) => project.id}>
                    {(project) => (
                      <DropdownMenuItem onSelect={() => selectView("project", project().id)}>
                        {project().title}
                      </DropdownMenuItem>
                    )}
                  </Each>
                  <If when={projects().length === 0}>
                    <DropdownMenuItem disabled>还没有项目</DropdownMenuItem>
                  </If>
                </DropdownMenuSub>
                <DropdownMenuSub
                  trigger={<DropdownMenuSubTrigger icon="Tags">标签</DropdownMenuSubTrigger>}
                >
                  <Each of={labels()} key={(label) => label.id}>
                    {(label) => (
                      <DropdownMenuItem
                        onSelect={() => selectView("label", null, label().id)}
                      >
                        {label().title}
                      </DropdownMenuItem>
                    )}
                  </Each>
                  <If when={labels().length === 0}>
                    <DropdownMenuItem disabled>还没有标签</DropdownMenuItem>
                  </If>
                </DropdownMenuSub>
              </If>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => planDayOpen.set(true)}>规划今天</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => void rolloverOverdue()}>顺延逾期任务</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => triageOpen.set(true)}>分诊未分组</DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() => {
                  weeklyReviewProjectId.set(null);
                  weeklyReviewOpen.set(true);
                }}
              >
                周回顾
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("review")}>项目回顾</DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => globalSearchOpen.set(true)}>全局搜索（Ctrl+K）</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => commandPaletteOpen.set(true)}>命令面板（Ctrl+P）</DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => selectView("stats")}>统计</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("trash")}>回收站</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("settings")}>设置</DropdownMenuItem>
            </DropdownMenu>
        </View>
      </View>
      <If when={listDoneProgress() != null}>
        <View
          testID="list-done-progress"
          class="w-full h-[2px] shrink-0 bg-muted"
          tooltip={
            <Text class="text-[12px] text-foreground">
              已完成 {listDoneProgress()!.done} / {listDoneProgress()!.total}
            </Text>
          }
        >
          <View
            class="h-full bg-primary"
            style={{ width: `${Math.round((listDoneProgress()?.ratio ?? 0) * 100)}%` }}
          />
        </View>
      </If>
      {/* 窄窗（<840）标题栏搜索隐藏：主区页头补一条搜索框，保持可搜索；极短窗让位给列表。 */}
      <If when={windowSize().width < 840 && !compactHeight()}>
        <View class="px-[12px] pb-[6px]">
          <SearchBar
            value={searchQuery()}
            placeholder="搜索任务…"
            accessibilityLabel="搜索任务"
            onInput={(value) => searchQuery.set(value)}
          />
        </View>
      </If>
      <Dialog
        open={confirmProjectDelete()}
        title="删除项目"
        summary="项目会进入回收站；其下任务保留。"
        cancelText="取消"
        confirmText="删除"
        destructive
        onOpenChange={(e) => confirmProjectDelete.set(e.open)}
        onConfirm={() => {
          const project = currentProject();
          confirmProjectDelete.set(false);
          if (project) void deleteProject(project);
        }}
      />
    </View>
  );
}

function EmptyState(props: {
  title: string;
  subtitle?: string;
  actionLabel?: string;
  onAction?: () => void;
}) {
  return (
    <View class="flex-1 items-center justify-center gap-[8px] py-[48px]">
      <Icon name="Tasks" size="xl" color={token("on-surface-variant-actions")} />
      <Text class="text-[15px] font-medium text-muted-foreground">{props.title}</Text>
      <If when={props.subtitle != null}>
        <Text class="max-w-[320px] text-center text-[12px] text-[var(--on-surface-variant-actions)]">
          {props.subtitle ?? ""}
        </Text>
      </If>
      <If when={props.actionLabel != null}>
        <Button variant="primary" onPress={() => props.onAction?.()}>
          {props.actionLabel}
        </Button>
      </If>
    </View>
  );
}

/** Argus 30 高单行任务：勾选 18、标题 15、元信息内联 12，选中 accent 软底；批量态左侧改选择框。 */
/** 列表当前内容宽（扣侧栏/详情栏/页边距）是否够展示项目与截止列。 */
function listWide(): boolean {
  return listColumnsVisible(
    workspaceWidth(
      windowSize().width,
      railVisible(),
      railExpanded(),
      sidebarCollapsed(),
      detailPaneOpen(),
    ),
  );
}

/** 项目 id → 标题映射：任务行/详情渲染期 O(1) 取项目名，不再逐行线性扫 projects()。 */
const projectTitleById = computed(() => {
  const map = new Map<number, string>();
  for (const project of projects()) map.set(project.id, project.title);
  return map;
});

function TaskRow(props: { task: Task }) {
  const hovered = signal(false);
  const overdue = () => isOverdue(props.task.due_date, todayZero());
  const project = () => {
    if (props.task.project_id == null) return null;
    return projectTitleById().get(props.task.project_id) ?? "收件箱";
  };
  const selected = () => selectedIds().has(props.task.id);
  const keyboardActive = () => listActiveTaskId() === props.task.id;
  const labels = () => labelsByTask()[props.task.id] ?? [];
  const reminder = () => {
    const rows = taskReminders(props.task.id);
    if (rows.length === 0) return null;
    const now = Date.now();
    const future = rows
      .filter((row) => row.remind_at >= now)
      .sort((a, b) => a.remind_at - b.remind_at)[0];
    return future ?? rows.slice().sort((a, b) => a.remind_at - b.remind_at)[0];
  };
  const myDay = () => props.task.my_day_date != null;
  const favorite = () => props.task.is_favorite !== 0;
  const dropPlacement = () => {
    const hint = taskDropHint();
    return hint != null && hint.taskId === props.task.id ? hint.placement : null;
  };
  const rowStyle = () => {
    const placement = dropPlacement();
    const ring = keyboardActive() ? `inset 0 0 0 2px ${token("primary")}` : null;
    if (placement == null) return ring != null ? { boxShadow: ring } : undefined;
    const line =
      placement === "before"
        ? `inset 0 2px 0 0 ${token("primary")}`
        : `inset 0 -2px 0 0 ${token("primary")}`;
    return { boxShadow: ring != null ? `${line}, ${ring}` : line };
  };
  const acceptsTask = (value: unknown) => {
    const payload = parseTaskDrag(value);
    return !batchMode() && payload?.from === "list" && payload.id !== props.task.id;
  };
  const trailingAlways = () =>
    myDay() || favorite() || selected() || selectedTaskId() === props.task.id;
  return (
    <View
      testID={`task-row-${props.task.id}`}
      dragValue={batchMode() ? undefined : { kind: "task", id: props.task.id, from: "list" }}
      dragPreview={
        <View class="h-[28px] flex-row items-center gap-[6px] px-[10px] rounded-[8px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.18)]">
          <Text class="text-[13px] text-foreground">{props.task.title}</Text>
        </View>
      }
      canDrop={acceptsTask}
      onDragOver={(event) => {
        const placement = placementForY(event.y, event.height);
        const previous = taskDropHint();
        if (previous?.taskId !== props.task.id || previous.placement !== placement) {
          taskDropHint.set({ taskId: props.task.id, placement });
        }
      }}
      onDragLeave={() => {
        if (taskDropHint()?.taskId === props.task.id) taskDropHint.set(null);
      }}
      onDrop={(event) => {
        const payload = parseTaskDrag(event.value);
        taskDropHint.set(null);
        if (payload?.from !== "list" || payload.id === props.task.id) return;
        void dropTaskOnList(payload.id, props.task.id, placementForY(event.y, event.height));
      }}
      role="button"
      accessibilityLabel={props.task.title}
      class={
        `${listRowHeightClass()} relative w-full shrink-0 flex-row items-center gap-[8px] px-[16px] border-b border-border/40 ` +
        (selectedTaskId() === props.task.id
          ? "bg-accent active:bg-accent data-dragging:opacity-45 data-drag-over:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
          : selected()
            ? "bg-accent active:bg-accent data-dragging:opacity-45 data-drag-over:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
            : "hover:bg-muted active:bg-muted data-dragging:opacity-45 data-drag-over:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50")
      }
      style={rowStyle()}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      onPress={(event) => {
        if (batchMode()) toggleSelectTask(props.task.id, event.modifiers.shift);
        else void selectTask(props.task.id);
      }}
      onContextMenu={(event) => {
        taskContextMenu.set({
          x: event.pagePosition.x,
          y: event.pagePosition.y,
          taskId: props.task.id,
        });
      }}
    >
      <If when={batchMode()}>
        <View
          class="absolute left-0 top-[10px] bottom-[10px] w-[4px] rounded-full"
          style={{ backgroundColor: priorityColor(props.task.priority) }}
        />
      </If>
      <View class="w-[32px] shrink-0 items-center justify-center">
        <If when={batchMode()} else={<CheckboxHost task={props.task} />}>
          <Checkbox
            checked={selected()}
            onChange={() => toggleSelectTask(props.task.id)}
            accessibilityLabel={`选择 ${props.task.title}`}
          />
        </If>
      </View>
      <View class="flex-1 min-w-0 flex-col justify-center gap-[2px]">
        <Text
          class={
            props.task.done !== 0
              ? "text-[15px] font-medium text-muted-foreground line-through line-clamp-1"
              : "text-[15px] font-medium text-foreground line-clamp-1"
          }
        >
          {props.task.title}
        </Text>
        <View class="w-full min-w-0 flex-row items-center gap-[6px] overflow-hidden">
          <If when={overdue() && props.task.done === 0}>
            <View class="h-[18px] shrink-0 flex-row items-center rounded-[4px] bg-destructive/10 px-[5px]">
              <Text class="text-[11px] leading-none font-medium text-destructive">已逾期</Text>
            </View>
          </If>
          <Each of={labels().slice(0, 2)} key={(label) => label.id}>
            {(label) => (
              <View
                class="h-[18px] shrink min-w-[36px] max-w-[96px] flex-row items-center rounded-[4px] px-[6px]"
                style={{ backgroundColor: tagBg(label().hex_color) }}
              >
                <Text
                  class="text-[11px] font-medium line-clamp-1"
                  style={{ color: tagFg(label().hex_color) }}
                >
                  {label().title}
                </Text>
              </View>
            )}
          </Each>
          <If when={labels().length > 2}>
            <Text class="shrink-0 text-[11px] text-muted-foreground">
              +{labels().length - 2}
            </Text>
          </If>
          <If when={taskHasFlag("described", props.task.id)}>
            <View
              tooltip={
                descPreviewEnabled() && (props.task.description ?? "").trim() !== ""
                  ? (
                      <Tooltip
                        delay={descPreviewDelayMs()}
                        class="max-w-[300px] flex-col p-[10px] rounded-[12px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.12)]"
                      >
                        <MarkdownView text={props.task.description ?? ""} tone="muted" />
                      </Tooltip>
                    )
                  : undefined
              }
            >
              <Icon name="Wrap" size="xs" />
            </View>
          </If>
          <If when={props.task.repeat_mode > 0}>
            <Icon name="Repeat" size="xs" />
          </If>
          <If when={taskHasFlag("dependencies", props.task.id)}>
            <Icon name="Link" size="xs" />
          </If>
          <If when={project() != null}>
            <View class="shrink min-w-[48px] max-w-[140px] flex-row items-center gap-[3px]">
              <Icon name="Folder" size="xs" />
              <Text class="text-[12px] text-muted-foreground line-clamp-1">{project()}</Text>
            </View>
          </If>
          <If when={reminder() != null}>
            <View class="shrink-0 flex-row items-center gap-[2px]">
              <Icon
                name={reminder()!.remind_at <= Date.now() && props.task.done === 0 ? "BellRing" : "Bell"}
                size="xs"
                color={
                  reminder()!.remind_at <= Date.now() && props.task.done === 0
                    ? token("destructive")
                    : token("muted-foreground")
                }
              />
              <Text
                class={
                  reminder()!.remind_at <= Date.now() && props.task.done === 0
                    ? "text-[12px] text-destructive"
                    : "text-[12px] text-muted-foreground"
                }
              >
                {formatDueTime(reminder()!.remind_at)}
              </Text>
            </View>
          </If>
          <If when={props.task.due_date != null}>
            <View class="shrink-0 flex-row items-center gap-[3px]">
              <Icon
                name="Date"
                size="xs"
                color={
                  overdue() && props.task.done === 0
                    ? token("destructive")
                    : token("muted-foreground")
                }
              />
              <Text
                class={
                  overdue() && props.task.done === 0
                    ? "text-[12px] text-destructive line-clamp-1"
                    : props.task.done !== 0
                      ? "text-[12px] text-muted-foreground/60 line-clamp-1"
                      : "text-[12px] text-muted-foreground line-clamp-1"
                }
              >
                {formatDue(props.task.due_date, todayZero())}
                {formatDueTime(props.task.due_date) === "00:00"
                  ? ""
                  : ` ${formatDueTime(props.task.due_date)}`}
              </Text>
            </View>
          </If>
          <If when={(props.task.percent_done ?? 0) > 0 && (props.task.percent_done ?? 0) < 100}>
            <View class="shrink-0 flex-row items-center gap-[2px]">
              <Icon name="ListChecks" size="xs" />
              <Text class="text-[12px] text-muted-foreground tabular-nums">
                {Math.round(props.task.percent_done ?? 0)}%
              </Text>
            </View>
          </If>
          <If when={(props.task.duration_minutes ?? 0) > 0}>
            <View class="shrink-0 flex-row items-center gap-[2px]">
              <Icon name="Timer" size="xs" />
              <Text class="text-[12px] text-muted-foreground tabular-nums">
                {formatMinutesShort(props.task.duration_minutes!)}
              </Text>
            </View>
          </If>
        </View>
      </View>
      <View
        class="w-[56px] shrink-0 flex-row items-center justify-end gap-[8px]"
        style={{ opacity: trailingAlways() || hovered() ? 1 : 0 }}
      >
        <View
          class="w-[24px] h-[24px] items-center justify-center rounded-[8px] hover:bg-muted"
          role="button"
          accessibilityLabel={myDay() ? "移出我的一天" : "加入我的一天"}
          onPress={() => void setMyDay(props.task)}
        >
          <Icon
            name="Sun"
            size="xs"
            color={myDay() ? token("primary") : token("muted-foreground")}
          />
        </View>
        <View
          class="w-[24px] h-[24px] items-center justify-center rounded-[8px] hover:bg-muted"
          role="button"
          accessibilityLabel={favorite() ? "取消收藏" : "收藏"}
          onPress={() => void toggleFavorite(props.task)}
        >
          <Icon
            name="Star"
            size="xs"
            color={favorite() ? token("primary") : token("muted-foreground")}
          />
        </View>
      </View>
    </View>
  );
}

/** 任务行勾选框：nsh/base Checkbox（18 方）+ core 完成引擎。 */
function CheckboxHost(props: { task: Task }) {
  return (
    <Checkbox
      checked={props.task.done !== 0}
      onChange={() => toggleTask(props.task)}
      accessibilityLabel={`完成 ${props.task.title}`}
    />
  );
}

function TagChips(props: { taskId: number }) {
  const tags = (labelsByTask()[props.taskId] ?? []).slice(0, 2);
  return (
    <View class="flex-row items-center gap-[4px]">
      <Each of={tags} key={(label) => label.id}>
        {(label) => (
          <View class="flex-row items-center gap-[3px]">
            <View
              class="w-[5px] h-[5px] rounded-full"
              style={{ backgroundColor: label().hex_color }}
            />
            <Text class="text-[12px] text-muted-foreground">{label().title}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** 分组头（GPUI `group_header` 同口径）：30 高、accent 8% 底、下边线、
 *  chevron-down + 7px 点 + 12 semibold + 11px faint 计数；与行同用 16 内距。 */
function GroupHeader(props: { label: string; count: number }) {
  return (
    <View class="h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[16px] bg-accent border-b border-border">
      <Icon name="ChevronDown" size="xs" color={token("primary")} />
      <View class="w-[7px] h-[7px] rounded-full bg-primary" />
      <Text class="flex-1 min-w-0 text-[12px] font-semibold text-primary line-clamp-1">
        {props.label}
      </Text>
      <Text class="text-[11px] text-[var(--on-surface-variant-actions)]">{props.count}</Text>
    </View>
  );
}

/** 分组头单元：List 回收行，按 row 访问器读值（单元格复用时不串数据）。 */
function GroupHeaderCell(props: { row: () => ListRow }) {
  return <GroupHeader label={props.row().label} count={props.row().count} />;
}

/** 逾期处置头（GPUI `group_header(overdue)` 同口径）：danger 8% 底、警示三角、
 *  12 semibold「已逾期」+ 11px 计数 + 右侧 24 高「顺延」；保留展开/收起交互。 */
function OverdueBarCell(props: { row: () => ListRow }) {
  return (
    <View
      testID="overdue-bar"
      class="h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[16px] border-b border-border bg-destructive/10"
    >
      <Icon name="TriangleAlert" size="sm" color={token("destructive")} />
      <View
        testID="overdue-bar-toggle"
        role="button"
        class="flex-1 min-w-0 h-full flex-row items-center gap-[8px]"
        accessibilityLabel={`已逾期 ${props.row().count} 条`}
        accessibilityState={{ expanded: !overdueBarCollapsed() }}
        onPress={() => setOverdueBarCollapsed(!overdueBarCollapsed())}
      >
        <Text class="text-[12px] font-semibold text-destructive">已逾期</Text>
        <Text class="text-[11px] text-[var(--on-surface-variant-actions)] tabular-nums">
          {props.row().count}
        </Text>
        <Text class="text-[11px] text-muted-foreground">
          {overdueBarCollapsed() ? "展开" : "收起"}
        </Text>
      </View>
      <DropdownMenu
        trigger={
          <Button
            size="xs"
            variant="ghost"
            class="h-[24px] px-[8px] text-destructive"
            accessibilityLabel="顺延逾期任务"
          >
            顺延
          </Button>
        }
      >
        <DropdownMenuItem onSelect={() => void rolloverOverdue("today")}>
          顺延到今天
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => void rolloverOverdue("tomorrow")}>
          顺延到明天
        </DropdownMenuItem>
      </DropdownMenu>
    </View>
  );
}

/** 任务行单元：List 回收行，行内从 row 访问器读任务。 */
function TaskRowCell(props: { row: () => ListRow }) {
  return <TaskRow task={props.row().task!} />;
}

/** Logbook 行单元。 */
function LogbookRowCell(props: { row: () => ListRow }) {
  return <LogbookRow task={props.row().task!} />;
}

/** 全局快速添加条（Tauri QuickAddBar 同口径）：所有任务视图底部常驻；
 *  NLP 解析预览 + 内联日期/提醒/优先级/项目控件（NLP 显式命中 > 手动选择 > 视图默认）。 */
export function QuickAddBar() {
  let quickAddInput: { blur?: () => void } | null = null;
  const quickTitle = signal("");
  const quickDue = signal<number | null>(null);
  const quickRemind = signal<number | null>(null);
  const quickPriority = signal(0);
  const quickProject = signal<number | null | "default">("default");
  const quickDuePicker = signal(false);
  const quickRemindPicker = signal(false);
  // 15 个预览槽位共用一次解析结果；computed 只在文本/项目/标签变化时重算。
  const parsedQuick = computed(() => {
    const raw = quickTitle();
    if (!raw.trim()) return null;
    const parsed = parseQuickInput(raw, {
      projects: projects().map((p) => ({ id: p.id, title: p.title })),
      labels: labels().map((l) => ({ id: l.id, title: l.title })),
      now: new Date(),
    });
    const hasHits =
      parsed.dueDate != null ||
      parsed.priority > 0 ||
      parsed.projectId != null ||
      parsed.labelIds.length > 0 ||
      parsed.durationMinutes != null ||
      parsed.repeat != null;
    return hasHits ? parsed : null;
  });
  const hasInput = () => quickTitle().trim() !== "";
  const resetQuick = () => {
    quickTitle.set("");
    quickDue.set(null);
    quickRemind.set(null);
    quickPriority.set(0);
    quickProject.set("default");
  };
  const submitQuick = async (raw: string) => {
    const text = raw.trim();
    if (!text) return;
    const priority = quickPriority();
    const due = quickDue();
    const project = quickProject();
    const remindAt = quickRemind();
    resetQuick();
    await createTaskFromQuickInput(text, {
      priority,
      due,
      projectId: project === "default" ? undefined : project,
      remindAt,
    });
    // GPUI/Rune 同口径：提交即失焦，键盘导航（j/k/Enter）立刻回到 notEditing 上下文。
    quickAddInput?.blur?.();
  };
  const reminderGroups = () => {
    const dueMs = quickDue() ?? viewDefaultDueMs(view());
    return buildReminderOptionGroups({
      now: new Date(),
      dueMs,
      endMs: reminderEndMs({ due_date: dueMs }),
    });
  };
  const projectTriggerLabel = () => {
    const selected = quickProject();
    if (selected === "default") return "项目";
    if (selected == null) return "未分组";
    return projects().find((project) => project.id === selected)?.title ?? "项目";
  };
  return (
    <>
      <View class="w-full shrink-0 px-[16px] pb-[12px]">
        <View class="rounded-[18px] border border-border bg-card px-[10px] py-[6px] shadow-[0_8px_18px_rgba(17,17,20,0.05)]">
          <TextField
            placeholder="添加任务，回车创建"
            accessibilityLabel="快速添加"
            testID="quick-add-input"
            inputRef={(node) => {
              quickAddInput = node as { blur?: () => void } | null;
            }}
            value={quickTitle()}
            onChange={(e) => quickTitle.set(e.value)}
            onSubmit={(e) => void submitQuick(e.value)}
          />
          <If when={hasInput()}>
            <View class="flex-row items-center flex-wrap gap-[6px] mt-[6px] px-[4px]">
              <DropdownMenu
                trigger={
                  <Button
                    size="xs"
                    variant={quickDue() != null ? "primary" : "default"}
                    accessibilityLabel="快速添加截止"
                  >
                    截止
                  </Button>
                }
              >
                <Each of={buildQuickDateOptions(new Date())} key={(item) => item.key}>
                  {(item) => (
                    <DropdownMenuItem
                      hint={item().hint}
                      onSelect={() => quickDue.set(item().value.getTime())}
                    >
                      {item().label}
                    </DropdownMenuItem>
                  )}
                </Each>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => quickDuePicker.set(true)}>
                  自定义日期…
                </DropdownMenuItem>
                <DropdownMenuItem
                  disabled={quickDue() == null}
                  onSelect={() => quickDue.set(null)}
                >
                  清除截止
                </DropdownMenuItem>
              </DropdownMenu>
              <DropdownMenu
                trigger={
                  <Button
                    size="xs"
                    variant={quickRemind() != null ? "primary" : "default"}
                    accessibilityLabel="快速添加提醒"
                  >
                    提醒
                  </Button>
                }
              >
                <If when={reminderGroups().relative.length > 0}>
                  <Text class="px-[10px] pb-[2px] text-[12px] text-muted-foreground">
                    结束与截止
                  </Text>
                  <Each of={reminderGroups().relative} key={(item) => item.key}>
                    {(item) => (
                      <DropdownMenuItem
                        hint={item().hint}
                        onSelect={() => quickRemind.set(item().value.getTime())}
                      >
                        {item().label}
                      </DropdownMenuItem>
                    )}
                  </Each>
                  <DropdownMenuSeparator />
                </If>
                <Each of={reminderGroups().general} key={(item) => item.key}>
                  {(item) => (
                    <DropdownMenuItem
                      hint={item().hint}
                      onSelect={() => quickRemind.set(item().value.getTime())}
                    >
                      {item().label}
                    </DropdownMenuItem>
                  )}
                </Each>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => quickRemindPicker.set(true)}>
                  自定义时间…
                </DropdownMenuItem>
                <DropdownMenuItem
                  disabled={quickRemind() == null}
                  onSelect={() => quickRemind.set(null)}
                >
                  清除提醒
                </DropdownMenuItem>
              </DropdownMenu>
              <DropdownMenu
                trigger={
                  <Button
                    size="xs"
                    variant={quickPriority() > 0 ? "primary" : "default"}
                    accessibilityLabel="快速添加优先级"
                  >
                    {quickPriority() > 0 ? PRIORITY_LABEL[quickPriority()] : "优先级"}
                  </Button>
                }
              >
                <DropdownMenuItem
                  checked={quickPriority() === 0}
                  role="menuitemradio"
                  onSelect={() => quickPriority.set(0)}
                >
                  无
                </DropdownMenuItem>
                <Each of={[1, 2, 3, 4, 5]} key={(level) => level}>
                  {(level) => (
                    <DropdownMenuItem
                      checked={quickPriority() === level()}
                      role="menuitemradio"
                      onSelect={() => quickPriority.set(level())}
                    >
                      {PRIORITY_LABEL[level()]}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>
              <DropdownMenu
                trigger={
                  <Button
                    size="xs"
                    variant={quickProject() !== "default" ? "primary" : "default"}
                    accessibilityLabel="快速添加项目"
                  >
                    {projectTriggerLabel()}
                  </Button>
                }
              >
                <DropdownMenuItem
                  checked={quickProject() === "default"}
                  onSelect={() => quickProject.set("default")}
                >
                  默认（当前视图）
                </DropdownMenuItem>
                <DropdownMenuItem
                  checked={quickProject() === null}
                  onSelect={() => quickProject.set(null)}
                >
                  未分组
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <Each of={projects()} key={(project) => project.id}>
                  {(project) => (
                    <DropdownMenuItem
                      checked={quickProject() === project().id}
                      onSelect={() => quickProject.set(project().id)}
                    >
                      {project().title}
                    </DropdownMenuItem>
                  )}
                </Each>
              </DropdownMenu>
            </View>
          </If>
          <If when={parsedQuick() != null || (hasInput() && (quickDue() != null || quickRemind() != null || quickPriority() > 0 || quickProject() !== "default"))}>
            <View class="flex-row items-center flex-wrap gap-[6px] mt-[6px] px-[4px]">
              <If when={quickDue() != null}>
                <Text class="text-[12px] text-primary">
                  截止 {formatDue(quickDue(), todayZero())} {formatDueTime(quickDue())}
                </Text>
              </If>
              <If when={quickRemind() != null}>
                <Text class="text-[12px] text-muted-foreground">
                  提醒 {formatDateTime(quickRemind()!)}
                </Text>
              </If>
              <If when={quickPriority() > 0}>
                <Text class="text-[12px] text-destructive">
                  优先级 {PRIORITY_LABEL[quickPriority()]}
                </Text>
              </If>
              <If when={quickProject() !== "default"}>
                <Text class="text-[12px] text-muted-foreground">
                  项目 {quickProject() === null ? "未分组" : projectTriggerLabel()}
                </Text>
              </If>
              <If when={parsedQuick()?.dueDate != null}>
                <Text class="text-[12px] text-primary">
                  {formatDue(parsedQuick()!.dueDate!.getTime(), todayZero())}
                  {parsedQuick()!.dueHasTime
                    ? ` ${formatDueTime(parsedQuick()!.dueDate!.getTime())}`
                    : ""}
                </Text>
              </If>
              <If when={(parsedQuick()?.priority ?? 0) > 0}>
                <Text class="text-[12px] text-destructive">
                  优先级 {PRIORITY_LABEL[parsedQuick()!.priority]}
                </Text>
              </If>
              <If when={parsedQuick()?.projectId != null}>
                <Text class="text-[12px] text-muted-foreground">
                  #{projects().find((p) => p.id === parsedQuick()!.projectId)?.title ?? "项目"}
                </Text>
              </If>
              <If when={(parsedQuick()?.labelIds.length ?? 0) > 0}>
                <Text class="text-[12px] text-muted-foreground">
                  @{parsedQuick()!.labelIds
                    .map((id) => labels().find((l) => l.id === id)?.title ?? "")
                    .filter(Boolean)
                    .join(" @")}
                </Text>
              </If>
              <If when={parsedQuick()?.durationMinutes != null}>
                <Text class="text-[12px] text-muted-foreground">
                  时长 {parsedQuick()!.durationMinutes} 分钟
                </Text>
              </If>
              <If when={parsedQuick()?.repeat != null}>
                <Text class="text-[12px] text-muted-foreground">
                  {REPEAT_LABELS[parsedQuick()!.repeat!.mode] ?? "重复"}
                </Text>
              </If>
            </View>
          </If>
        </View>
      </View>
      <DatePickerDialog
        open={quickDuePicker()}
        title="选择截止日期"
        testID="quick-add-due-picker"
        withTime
        defaultHour={18}
        defaultMinute={0}
        clearable
        value={quickDue()}
        onOpenChange={(open) => quickDuePicker.set(open)}
        onPick={(ms) => quickDue.set(ms)}
      />
      <DatePickerDialog
        open={quickRemindPicker()}
        title="选择提醒时间"
        testID="quick-add-remind-picker"
        withTime
        defaultHour={9}
        defaultMinute={0}
        clearable
        value={quickRemind()}
        onOpenChange={(open) => quickRemindPicker.set(open)}
        onPick={(ms) => quickRemind.set(ms)}
      />
    </>
  );
}

const LOGBOOK_RANGES = [
  { value: 0, label: "全部" },
  { value: 1, label: "7天" },
  { value: 2, label: "30天" },
  { value: 3, label: "90天" },
];

function logbookLatestLabel(ms: number, today: number): string {
  const day = localDayLabel(ms);
  if (day === today) return "今天";
  const d = new Date(ms);
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

function localDayLabel(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** Logbook 过滤条（GPUI `logbook_filter_bar`）：时间分段 + 项目下拉 + 重置 + 摘要。 */
function LogbookFilterBar() {
  const projectLabel = () => {
    const project = logbookProject();
    if (project === "all") return "全部项目";
    if (project === "ungrouped") return "未分组";
    const raw = projectTitleById().get(project) ?? "项目";
    return raw.length > 14 ? `${raw.slice(0, 14)}…` : raw;
  };
  const projectActive = () => logbookProject() !== "all";
  const summary = () => logbookSummary();
  const latest = () => {
    const at = summary().latestAt;
    return at == null ? "—" : logbookLatestLabel(at, todayZero());
  };
  return (
    <View class="w-full h-[40px] shrink-0 flex-row items-center gap-[6px] px-[16px] border-b border-border">
      <View class="h-[32px] flex-row items-center gap-[2px] p-[2px] rounded-[8px] bg-muted">
        <Each of={LOGBOOK_RANGES} key={(item) => item.value}>
          {(item) => (
            <View
              role="button"
              accessibilityLabel={`Logbook 范围 ${item().label}`}
              class={
                logbookRange() === item().value
                  ? "h-[28px] px-[10px] rounded-[6px] bg-card items-center justify-center"
                  : "h-[28px] px-[10px] rounded-[6px] items-center justify-center hover:bg-muted"
              }
              onPress={() => setLogbookRange(item().value)}
            >
              <Text
                class={
                  logbookRange() === item().value
                    ? "text-[14px] text-foreground"
                    : "text-[14px] text-muted-foreground"
                }
              >
                {item().label}
              </Text>
            </View>
          )}
        </Each>
      </View>
      <DropdownMenu
        trigger={
          <Button
            size="md"
            variant={projectActive() ? "primary" : "ghost"}
            class={projectActive() ? "h-[32px] px-[10px]" : "h-[32px] px-[10px] border-0"}
            accessibilityLabel="Logbook 项目筛选"
          >
            <Icon
              name="Folder"
              size="sm"
              color={projectActive() ? token("primary") : token("muted-foreground")}
            />
            <Text class={projectActive() ? "text-[14px] text-primary" : "text-[14px] text-foreground"}>
              {projectLabel()}
            </Text>
            <Icon
              name="ChevronDown"
              size="xs"
              color={projectActive() ? token("primary") : token("muted-foreground")}
            />
          </Button>
        }
      >
        <DropdownMenuItem
          checked={logbookProject() === "all"}
          onSelect={() => setLogbookProject("all")}
        >
          全部项目
        </DropdownMenuItem>
        <DropdownMenuItem
          checked={logbookProject() === "ungrouped"}
          onSelect={() => setLogbookProject("ungrouped")}
        >
          未分组
        </DropdownMenuItem>
        <Each of={projects()} key={(project) => project.id}>
          {(project) => (
            <DropdownMenuItem
              checked={logbookProject() === project().id}
              onSelect={() => setLogbookProject(project().id)}
            >
              {project().title}
            </DropdownMenuItem>
          )}
        </Each>
      </DropdownMenu>
      <If when={projectActive()}>
        <IconButton
          icon="Close"
          size="xs"
          accessibilityLabel="清除项目筛选"
          onPress={() => setLogbookProject("all")}
        />
      </If>
      <If when={logbookFiltersActive()}>
        <Button
          size="sm"
          variant="ghost"
          class="h-[28px] px-[8px]"
          onPress={() => resetLogbookFilters()}
        >
          重置
        </Button>
      </If>
      <View class="flex-1 min-w-0" />
      <Text class="shrink-0 text-[11px] text-muted-foreground">
        活跃 {summary().activeDays} 天 · 最近完成 {latest()}
      </Text>
    </View>
  );
}

/** Logbook 列头（GPUI `column_header`）：任务/标签 164/优先级 92/项目 118/完成 64/48。 */
function LogbookColumnHeader() {
  const cell = (label: string, width: number) => (
    <View class="shrink-0" style={{ width }}>
      <Text class="text-[12px] text-muted-foreground line-clamp-1">{label}</Text>
    </View>
  );
  return (
    <View class="w-full h-[30px] shrink-0 flex-row items-center px-[16px] border-b border-border bg-[var(--surface-container)]">
      <View class="w-[26px] shrink-0" />
      <View class="flex-1 min-w-0 pl-[34px]">
        <Text class="text-[12px] text-muted-foreground line-clamp-1">任务</Text>
      </View>
      {cell("标签", 164)}
      {cell("优先级", 92)}
      {cell("项目", 118)}
      {cell("完成", 64)}
      <View class="w-[48px] shrink-0" />
    </View>
  );
}

/** Logbook 完成日头：34 高、今日 accent_soft 胶囊、11px faint 计数 + 分隔线。 */
function LogbookDayHeader(props: { label: string; count: number }) {
  const isToday = () => props.label === "今天";
  return (
    <View class="w-full h-[34px] shrink-0 flex-row items-center gap-[8px] px-[16px] bg-card">
      <Icon name="Check" size="sm" color={token("success")} />
      <View
        class="px-[6px] py-[2px] rounded-[4px]"
        style={{ backgroundColor: isToday() ? token("accent") : "transparent" }}
      >
        <Text
          class={isToday() ? "text-[12px] font-medium text-primary" : "text-[12px] font-medium text-muted-foreground"}
        >
          {props.label}
        </Text>
      </View>
      <Text class="text-[11px] text-[var(--on-surface-variant-actions)]">{props.count} 条</Text>
      <View class="flex-1 h-[1px] bg-border" />
    </View>
  );
}

/** Logbook 行（GPUI `task_row(logbook)`）：元信息槽 34 + 标题 + 标签列 + 优先级 + 项目 + 完成时刻 + 恢复/更多。 */
function LogbookRow(props: { task: Task }) {
  const task = props.task;
  const reminder = () => {
    const rows = taskReminders(task.id);
    if (rows.length === 0) return null;
    const now = Date.now();
    const future = rows
      .filter((row) => row.remind_at >= now)
      .sort((a, b) => a.remind_at - b.remind_at)[0];
    return future ?? rows.slice().sort((a, b) => a.remind_at - b.remind_at)[0];
  };
  const meta = () => {
    const icons: { name: string; color: string }[] = [];
    const tips: string[] = [];
    const rem = reminder();
    if (rem != null) {
      const fired = rem.remind_at <= Date.now();
      icons.push({ name: fired ? "BellRing" : "Bell", color: fired ? token("destructive") : token("muted-foreground") });
      tips.push(`提醒 ${formatDueTime(rem.remind_at)}${fired ? "（已触发）" : ""}`);
    }
    if (task.repeat_mode > 0) {
      icons.push({ name: "Repeat", color: token("muted-foreground") });
      tips.push("重复任务");
    }
    if (taskHasFlag("dependencies", task.id)) {
      icons.push({ name: "Link", color: token("muted-foreground") });
      tips.push("有关联任务");
    }
    if (taskHasFlag("described", task.id)) {
      icons.push({ name: "Wrap", color: token("muted-foreground") });
      tips.push("有描述");
    }
    if ((task.percent_done ?? 0) > 0 && (task.percent_done ?? 0) < 100) {
      tips.push(`完成度 ${Math.round(task.percent_done ?? 0)}%`);
    }
    if ((task.duration_minutes ?? 0) > 0) {
      tips.push(`预计 ${formatMinutesShort(task.duration_minutes!)}`);
    }
    return { icons, tips };
  };
  const labels = () => labelsByTask()[task.id] ?? [];
  const project = () =>
    task.project_id == null ? null : (projectTitleById().get(task.project_id) ?? "项目");
  const doneTip = () => {
    const completed =
      task.done_at != null ? `完成于 ${formatDateTime(task.done_at)}` : "完成时间未知";
    const due =
      task.due_date != null
        ? `原截止 ${formatDue(task.due_date, todayZero())} ${formatDueTime(task.due_date)}`.trim()
        : "无截止日期";
    return `${completed} · ${due}`;
  };
  const openMore = () => {
    taskContextMenu.set({
      x: Math.max(24, windowSize().width - 392),
      y: 200,
      taskId: task.id,
    });
  };
  return (
    <View
      testID={`logbook-row-${task.id}`}
      class="w-full h-[32px] shrink-0 flex-row items-center gap-0 px-[16px] border-b border-border/40 hover:bg-muted"
    >
      <View class="w-[26px] shrink-0 items-center justify-center">
        <CheckboxHost task={task} />
      </View>
      <View class="flex-1 min-w-0 pr-[8px] flex-row items-center">
        <View
          class="w-[34px] shrink-0 flex-row items-center gap-[4px]"
          tooltip={
            meta().tips.length > 0 ? (
              <Text class="text-[12px] text-foreground">{meta().tips.join(" · ")}</Text>
            ) : undefined
          }
        >
          <Each of={meta().icons.slice(0, 2)} key={(icon, i) => `${i}-${icon.name}`}>
            {(icon) => <Icon name={icon().name} size="xs" color={icon().color} />}
          </Each>
        </View>
        <Text class="flex-1 min-w-0 text-[14px] text-muted-foreground line-through line-clamp-1">
          {task.title}
        </Text>
      </View>
      <View class="w-[164px] shrink-0 min-w-0 flex-row items-center gap-[4px]">
        <If
          when={labels().length > 0}
          else={<Text class="text-[12px] text-[var(--on-surface-variant-actions)]">—</Text>}
        >
          <View class="flex-row items-center gap-[4px] min-w-0">
            <Each of={labels().slice(0, 2)} key={(label) => label.id}>
              {(label) => (
                <View
                  class="h-[20px] shrink min-w-0 max-w-[78px] flex-row items-center rounded-[4px] px-[6px]"
                  style={{ backgroundColor: tagBg(label().hex_color) }}
                >
                  <Text class="text-[11px] line-clamp-1" style={{ color: tagFg(label().hex_color) }}>
                    {label().title}
                  </Text>
                </View>
              )}
            </Each>
            <If when={labels().length > 2}>
              <Text class="shrink-0 text-[11px] text-[var(--on-surface-variant-actions)]">
                +{labels().length - 2}
              </Text>
            </If>
          </View>
        </If>
      </View>
      <View class="w-[92px] shrink-0 flex-row items-center gap-[6px]">
        <View
          class="w-[6px] h-[6px] rounded-full"
          style={{ backgroundColor: priorityColor(task.priority) }}
        />
        <Text class="text-[12px] text-muted-foreground">{PRIORITY_LABEL[task.priority]}</Text>
      </View>
      <View class="w-[118px] shrink-0 min-w-0 flex-row items-center gap-[6px]">
        <If
          when={project() != null}
          else={<Text class="text-[12px] text-[var(--on-surface-variant-actions)]">—</Text>}
        >
          <Icon name="Folder" size="xs" color={token("muted-foreground")} />
          <Text class="text-[12px] text-muted-foreground line-clamp-1">{project()}</Text>
        </If>
      </View>
      <View class="w-[64px] shrink-0" tooltip={<Text class="text-[12px] text-foreground">{doneTip()}</Text>}>
        <Text class="text-[12px] text-muted-foreground">
          {task.done_at != null ? formatDueTime(task.done_at) : "—"}
        </Text>
      </View>
      <View class="w-[48px] shrink-0 flex-row items-center justify-end">
        <IconButton
          icon="ArchiveRestore"
          size="xs"
          accessibilityLabel="恢复为待办"
          onPress={() => void toggleTask(task)}
        />
        <IconButton
          icon="More"
          size="xs"
          accessibilityLabel="更多操作"
          onPress={openMore}
        />
      </View>
    </View>
  );
}

/** 任务列表：26 圆角卡 + 卡头 + 34 表头 + 虚拟化 30 行（List）。 */
export function TaskList() {
  // 50k 大库 render 期 O(n) 扫描收敛为 computed：列表重绘/滚动不再每帧 filter 全量 listRows。
  const taskRows = computed(() => listRows().filter((row) => row.kind === "task"));
  let listNode: ListRef | null = null;

  // 性能探针滚动采样：仅在 ORBIT_PERF_PROBE=1 激活后执行（rAF 帧间隔 p50/p95/max）。
  effect(() => {
    if (!perfProbeActive()) return;
    let cancelled = false;
    const rafIds: number[] = [];
    const schedule = (fn: () => void) => {
      rafIds.push(requestAnimationFrame(fn));
    };
    const run = () => {
      if (cancelled) return;
      const node = listNode;
      if (node == null || taskRows().length === 0) {
        schedule(run);
        return;
      }
      const totalSteps = 120;
      const samples: number[] = [];
      // 单步滚动更新成本（JS 侧 scrollToOffset 调用 + 同步反应更新耗时），
      // 与帧间隔（60Hz vsync 锁步）分开记，避免把 vsync 等待算成更新成本。
      const updateSamples: number[] = [];
      let last = performance.now();
      let step = 0;
      const stepFrame = (now: number) => {
        if (cancelled) return;
        samples.push(now - last);
        last = now;
        if (step >= totalSteps) {
          const usable = samples.length > 12 ? samples.slice(12) : samples;
          const sorted = usable.slice().sort((a, b) => a - b);
          const updates = updateSamples.slice().sort((a, b) => a - b);
          const at = (values: number[], ratio: number) =>
            values[
              Math.min(values.length - 1, Math.max(0, Math.floor((values.length - 1) * ratio)))
            ] ?? 0;
          const round = (value: number) => Math.round(value * 100) / 100;
          void reportPerfScroll({
            frames: usable.length,
            p50Ms: round(at(sorted, 0.5)),
            p95Ms: round(at(sorted, 0.95)),
            maxMs: round(sorted[sorted.length - 1] ?? 0),
            droppedFrames: usable.filter((ms) => ms > 25).length,
            updateP50Ms: round(at(updates, 0.5)),
            updateP95Ms: round(at(updates, 0.95)),
            updateMaxMs: round(updates[updates.length - 1] ?? 0),
            rows: taskRows().length,
          });
          return;
        }
        step += 1;
        const maxOffset = Math.max(0, taskRows().length * listRowHeight() - 480);
        const workStarted = performance.now();
        node.scrollToOffset({
          offset: Math.round((maxOffset * step) / totalSteps),
          animated: false,
        });
        updateSamples.push(performance.now() - workStarted);
        schedule(() => stepFrame(performance.now()));
      };
      schedule(() => stepFrame(performance.now()));
    };
    run();
    return () => {
      cancelled = true;
      for (const id of rafIds) cancelAnimationFrame(id);
    };
  });

  const scrollToActive = (rowIndex: number) => {
    const node = listNode;
    if (node == null) return;
    const visibleRows = Math.max(1, Math.floor((windowSize().height - 280) / listRowHeight()));
    void node
      .measureScrollPosition()
      .then((pos) => {
        if (pos == null) return;
        if (rowIndex >= pos.index && rowIndex < pos.index + visibleRows) return;
        node.scrollToIndex({
          index: rowIndex,
          animated: true,
          viewPosition: rowIndex < pos.index ? 0 : 1,
        });
      })
      .catch(() => {});
  };

  const moveListActive = (dir: "up" | "down") => {
    const rows = taskRows();
    if (rows.length === 0) return;
    const currentId = listActiveTaskId() ?? selectedTaskId();
    const currentIndex = rows.findIndex(
      (row) => row.kind === "task" && row.task != null && row.task.id === currentId,
    );
    const delta = dir === "down" ? 1 : -1;
    const nextIndex =
      currentIndex < 0
        ? dir === "down"
          ? 0
          : rows.length - 1
        : Math.min(rows.length - 1, Math.max(0, currentIndex + delta));
    if (nextIndex === currentIndex) return;
    const next = rows[nextIndex];
    if (next.kind !== "task" || next.task == null) return;
    listActiveTaskId.set(next.task.id);
    const fullIndex = listRows().findIndex(
      (row) => row.kind === "task" && row.task != null && row.task.id === next.task!.id,
    );
    if (fullIndex >= 0) scrollToActive(fullIndex);
  };

  const activateListActive = () => {
    const id = listActiveTaskId() ?? selectedTaskId();
    if (id != null) void selectTask(id);
  };

  effect(() => {
    view();
    untracked(() => listActiveTaskId.set(null));
  });

  effect(() => {
    const offs = [
      keymap.bind("j", () => moveListActive("down"), { when: "notEditing" }),
      keymap.bind("k", () => moveListActive("up"), { when: "notEditing" }),
      keymap.bind("arrowdown", () => moveListActive("down"), { when: "notEditing" }),
      keymap.bind("arrowup", () => moveListActive("up"), { when: "notEditing" }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  effect(() => {
    if (listActiveTaskId() == null) return;
    const offs = [
      keymap.bind("enter", () => activateListActive(), { when: "notEditing" }),
      keymap.bind("space", () => activateListActive(), { when: "notEditing" }),
    ];
    return () => {
      for (const off of offs) off();
    };
  });

  return (
    <View class="flex-1 min-h-0 px-[12px] py-[12px] flex-col">
      <View class="flex-1 min-h-0 flex-col overflow-hidden">
        <If when={!shortLayout(windowSize().height)}>
          <TodayStrip />
        </If>
        <If when={tasksTruncated()}>
          <View
            testID="tasks-truncated-banner"
            class="w-full shrink-0 px-[12px] py-[5px] border-b border-border bg-muted/40"
          >
            <Text class="text-[12px] text-muted-foreground">
              任务总数超过 20 万条，仅加载最近 20 万条；侧栏与状态栏计数仍为全库口径。
            </Text>
          </View>
        </If>
        <If when={view() === "done"}>
          <LogbookFilterBar />
          <LogbookColumnHeader />
        </If>
        <BatchActionBar />
        <If when={listRows().length === 0}>
          <If
            when={view() === "done"}
            else={
              <EmptyState
                title={searchQuery().trim() ? "没有符合条件的任务" : "暂无任务"}
                subtitle={
                  searchQuery().trim()
                    ? "换个关键词，或清空搜索后再看看。"
                    : "点击底部「＋」输入标题，回车即可创建。"
                }
                actionLabel={searchQuery().trim() ? undefined : "新建任务"}
                onAction={() => newTaskOpen.set(true)}
              />
            }
          >
            <If
              when={logbookFiltersActive()}
              else={
                <EmptyState
                  title="还没有完成记录"
                  subtitle="完成的任务会按完成日归档在这里，形成你的完成历史"
                />
              }
            >
              <EmptyState
                title="当前筛选下没有完成记录"
                subtitle="调整项目或时间范围，或清除筛选后再看看。"
                actionLabel="清除筛选"
                onAction={() => resetLogbookFilters()}
              />
            </If>
          </If>
        </If>
        <If when={listRows().length > 0}>
          <List
            ref={(node: ListRef) => {
              listNode = node;
            }}
            testID="task-list"
            class="flex-1 min-h-0"
            each={listRows()}
            keyExtractor={(row) => row.key}
            estimatedItemSize={view() === "done" ? 34 : listRowHeight()}
          >
            {(row) => {
              // 回收单元格：按行类型 computed 分支，复用换行时才重建分支。
              const kind = computed(() => row().kind);
              return (
                <If
                  when={view() === "done"}
                  else={
                    <If
                      when={kind() === "task"}
                      else={
                        kind() === "overdue" ? (
                          <OverdueBarCell row={row} />
                        ) : (
                          <GroupHeaderCell row={row} />
                        )
                      }
                    >
                      <TaskRowCell row={row} />
                    </If>
                  }
                >
                  <If
                    when={kind() === "task"}
                    else={
                      <LogbookDayHeader label={row().label} count={row().count} />
                    }
                  >
                    <LogbookRowCell row={row} />
                  </If>
                </If>
              );
            }}
          </List>
        </If>
      </View>
    </View>
  );
}

/** 今日上下文条（对齐 Tauri TodayStrip）：今日已达成 + 今日已排/预算；空值自隐藏。 */
export function TodayStrip() {
  const budgetText = signal(capacityBudget() == null ? "" : String(capacityBudget()));
  effect(() => {
    const value = capacityBudget();
    const next = value == null ? "" : String(value);
    untracked(() => {
      if (budgetText() !== next) budgetText.set(next);
    });
  });
  // 大库今日聚合按 tasks/todayZero 代际缓存：原先 render 内多次全表扫描（doneCount/loadMinutes）
  // 在 50k 列表重绘时每帧 O(n)*5，是 50k 空闲 CPU 的主嫌；收敛成单个 computed。
  const todayAgg = computed(() => {
    const list = tasks();
    todayZero();
    const now = Date.now();
    return { doneCount: doneTodayCount(list, now), loadMinutes: todayLoadMinutes(list, now) };
  });
  const doneCount = () => todayAgg().doneCount;
  const loadMinutes = () => todayAgg().loadMinutes;
  const hasContent = () => doneCount() > 0 || loadMinutes() > 0 || capacityBudget() != null;
  const capacityColor = () => {
    const level = capacityStatus(loadMinutes(), capacityBudget()).level;
    if (level === "over") return token("destructive");
    if (level === "tight") return token("ember");
    return token("muted-foreground");
  };
  return (
    <View
      testID="today-strip"
      class="shrink-0 mx-[8px] my-[6px] min-h-[32px] flex-row items-center gap-[10px] px-[12px] py-[6px] rounded-[8px] bg-accent"
      style={{ display: hasContent() ? "flex" : "none" }}
    >
      <Icon name="Info" size="md" color={token("primary")} />
      <View
        class="flex-row items-center gap-[4px]"
        tooltip={<Text class="text-[12px] text-foreground">今天完成的任务数（本地日界）</Text>}
      >
        <Icon name="Check" size="sm" color={token("success")} />
        <Text class="text-[12px] text-muted-foreground">今日已达成</Text>
        <Text
          class="text-[12px] font-semibold"
          style={{ color: doneCount() > 0 ? token("success") : token("muted-foreground") }}
        >
          {String(doneCount())}
        </Text>
        <Text class="text-[12px] text-muted-foreground">项</Text>
      </View>
      <View class="w-[1px] h-[12px]" style={{ backgroundColor: token("primary"), opacity: 0.2 }} />
      <View class="flex-row items-center gap-[4px]">
        <Icon name="Schedule" size="sm" color={capacityColor()} />
        <Text class="text-[12px]" style={{ color: capacityColor() }}>
          {capacityHint(loadMinutes(), capacityBudget())}
        </Text>
      </View>
      <View class="flex-1" />
      <Text class="text-[12px] text-muted-foreground">每日容量</Text>
      <View class="w-[64px]">
        <TextField
          size="inline"
          placeholder="480"
          accessibilityLabel="每日容量预算（分钟）"
          value={budgetText()}
          onChange={(e) => {
            const raw = e.value.replace(/[^0-9]/g, "");
            budgetText.set(raw);
            setCapacityBudget(parseCapacityBudget(raw));
          }}
        />
      </View>
      <Text class="text-[12px] text-muted-foreground">min</Text>
    </View>
  );
}

/** 状态栏计数：Argus 标签 faint + 数值 muted，10px 单行。 */
function StatusFigure(props: { label: string; value: string | number }) {
  return (
    <View class="flex-row items-center gap-[4px]">
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="text-[12px] text-foreground">{props.value}</Text>
    </View>
  );
}

/** 底部状态栏：Argus 31 高，版本胶囊 + 计数 + 主题/加密徽标（对齐 GPUI）。 */
export function StatusBar() {
  const info = appInfo();
  const themeText = () => {
    const mode = appearanceMode();
    return mode === "dark" ? "深色" : mode === "light" ? "浅色" : "跟随系统";
  };
  return (
    <View class="h-[31px] w-full shrink-0 flex-row items-center gap-[12px] px-[16px] border-t border-border bg-transparent">
      <View
        class="h-[20px] px-[8px] rounded-full border border-border items-center justify-center active:bg-muted"
        role="button"
        accessibilityLabel="版本与更新日志"
        onPress={() => selectView("about")}
      >
        <Text class="text-[12px] text-muted-foreground">v{info.version ?? ""}</Text>
      </View>
      <StatusFigure label="任务" value={counts().all} />
      <StatusFigure label="未完成" value={counts().undone} />
      <StatusFigure label="已完成" value={counts().done} />
      <StatusFigure label="今日" value={counts().today} />
      <View class="flex-1" />
      <If when={syncRunning()}>
        <Text
          testID="status-sync-progress"
          class="min-w-0 shrink text-[12px] text-primary line-clamp-1"
          style={{
            maxWidth: Math.min(260, Math.max(60, windowSize().width - 760)),
          }}
        >
          {syncProgressLabel(syncProgress(), true)}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{syncProgress().percent}%</Text>
      </If>
      <If when={windowSize().width >= 840}>
        <View class="flex-row items-center gap-[12px]">
          <Text class="text-[12px] text-muted-foreground">本地优先 · 无遥测</Text>
          <Text class="text-[12px] text-muted-foreground">{themeText()}</Text>
          <View
            class={
              masterPasswordEnabled()
                ? "h-[20px] px-[8px] rounded-full border border-primary items-center justify-center"
                : "h-[20px] px-[8px] rounded-full border border-border items-center justify-center"
            }
          >
            <Text
              class={
                masterPasswordEnabled()
                  ? "text-[12px] text-primary"
                  : "text-[12px] text-muted-foreground"
              }
            >
              {masterPasswordEnabled() ? "SQLCipher 加密" : "SQLite 明文"}
            </Text>
          </View>
        </View>
      </If>
    </View>
  );
}

/** 轻提示宿主：删除撤销等动作走 action。 */

function ContextRow(props: {
  label: string;
  icon?: string;
  hint?: string;
  destructive?: boolean;
  onPress: () => void;
}) {
  return (
    <View
      class="h-[30px] w-full flex-row items-center gap-[8px] px-[8px] rounded-[4px] hover:bg-accent active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      role="button"
      accessibilityLabel={props.label}
      onPress={props.onPress}
    >
      <If when={props.icon != null}>
        <Icon
          name={props.icon!}
          size="md"
          color={props.destructive ? token("destructive") : token("titanium")}
        />
      </If>
      <Text
        class={
          props.destructive
            ? "flex-1 min-w-0 text-[14px] text-destructive line-clamp-1"
            : "flex-1 min-w-0 text-[14px] text-foreground line-clamp-1"
        }
      >
        {props.label}
      </Text>
      <If when={props.hint != null}>
        <Text class="shrink-0 text-[11px] text-muted-foreground">{props.hint}</Text>
      </If>
    </View>
  );
}

function taskReminderGroups(task: Task | null) {
  return buildReminderOptionGroups({
    dueMs: task?.due_date ?? null,
    endMs: task ? reminderEndMs(task) : null,
  });
}

/** 任务右键菜单：列表/表格/日历/看板共用的快捷动作浮层（点外关闭；支持优先级/项目/标签/提醒/评论二级面板与日期时间弹层）。 */
export function TaskContextMenuOverlay() {
  const panel = signal<"main" | "project" | "labels" | "reminder" | "comment">("main");
  const commentDraft = signal("");
  const dueTaskId = signal<number | null>(null);
  const reminderTaskId = signal<number | null>(null);
  effect(() => {
    if (taskContextMenu() == null) {
      untracked(() => {
        panel.set("main");
        commentDraft.set("");
      });
    }
  });
  const dueTask = () => {
    const id = dueTaskId();
    return id == null ? null : taskById().get(id) ?? null;
  };
  const reminderTask = () => {
    const id = reminderTaskId();
    return id == null ? null : taskById().get(id) ?? null;
  };
  const panelHeight = () => {
    switch (panel()) {
      case "main":
        return 590;
      case "labels":
        return 320;
      case "reminder":
        return 450;
      default:
        return 200;
    }
  };
  const panelMaxHeight = () => Math.max(200, Math.min(panelHeight(), windowSize().height - 96));
  const backRow = (title: string) => (
    <View
      class="h-[30px] flex-row items-center gap-[8px] px-[8px] rounded-[4px] hover:bg-accent active:bg-accent transition-colors duration-150 motion-reduce:transition-none focus-visible:ring-2 focus-visible:ring-primary/50"
      role="button"
      accessibilityLabel="返回主菜单"
      onPress={() => panel.set("main")}
    >
      <Icon name="Back" size="md" color={token("titanium")} />
      <Text class="text-[14px] text-muted-foreground">{title}</Text>
    </View>
  );
  return (
    <>
      <If when={taskContextMenu()}>
        {(menu) => (
          <If when={taskById().get(menu().taskId) ?? null}>
            {(task) => {
              const close = () => {
                panel.set("main");
                taskContextMenu.set(null);
              };
              const run = (fn: () => unknown) => {
                close();
                void fn();
              };
              return (
                <View class="absolute inset-0" style={{ zIndex: 80 }}>
                  <View class="absolute inset-0" onPress={close} />
                  <View
                    class="absolute w-[234px] flex-col rounded-[8px] border p-[4px] overflow-hidden"
                    style={{
                      backgroundColor: token("menu-background"),
                      borderColor: token("menu-border"),
                      maxHeight: panelMaxHeight(),
                      left: Math.max(8, Math.min(menu().x, windowSize().width - 242)),
                      top: Math.max(
                        8,
                        Math.min(menu().y, windowSize().height - panelMaxHeight() - 8),
                      ),
                    }}
                  >
                    <ScrollArea
                      class="w-full"
                      style={{ maxHeight: Math.max(180, panelMaxHeight() - 10) }}
                    >
                    <View class="w-full flex-col">
                    <If when={panel() === "main"}>
                      <ContextRow
                        icon="Tasks"
                        label="打开详情"
                        onPress={() => run(() => selectTask(task().id))}
                      />
                      <ContextRow
                        icon="Check"
                        label={task().done !== 0 ? "取消完成" : "标记完成"}
                        onPress={() => run(() => toggleTask(task()))}
                      />
                      <ContextRow
                        icon="Star"
                        label={task().is_favorite !== 0 ? "取消收藏" : "收藏"}
                        onPress={() => run(() => toggleFavorite(task()))}
                      />
                      <ContextRow
                        icon="HomeScreen"
                        label={task().my_day_date != null ? "移出我的一天" : "加入我的一天"}
                        onPress={() => run(() => setMyDay(task()))}
                      />
                      <View class="my-[2px] h-[1px] w-full bg-border" />
                      <Text class="px-[8px] pt-[4px] pb-[2px] text-[11px] text-muted-foreground">
                        快捷优先级
                      </Text>
                      <View class="h-[34px] flex-row items-center gap-[2px] px-[8px]">
                        <Each of={[0, 1, 2, 3, 4, 5]} key={(level) => level}>
                          {(level) => (
                            <View
                              class={
                                task().priority === level()
                                  ? "w-[28px] h-[28px] items-center justify-center rounded-[4px] bg-primary/15"
                                  : "w-[28px] h-[28px] items-center justify-center rounded-[4px] hover:bg-accent active:bg-accent"
                              }
                              role="button"
                              accessibilityLabel={`优先级 ${PRIORITY_LABEL[level()]}`}
                              accessibilityState={{ selected: task().priority === level() }}
                              onPress={() => run(() => patchTask(task().id, { priority: level() }))}
                            >
                              <Icon
                                name="Flag"
                                size="md"
                                color={
                                  level() === 0
                                    ? token("muted-foreground")
                                    : priorityColor(level())
                                }
                              />
                            </View>
                          )}
                        </Each>
                      </View>
                      <ContextRow icon="Tags" label="修改标签" onPress={() => panel.set("labels")} />
                      <ContextRow icon="Folder" label="移动到项目…" onPress={() => panel.set("project")} />
                      <ContextRow
                        icon="All"
                        label="多选任务"
                        onPress={() =>
                          run(() => {
                            batchMode.set(true);
                            toggleSelectTask(task().id);
                          })
                        }
                      />
                      <View class="my-[2px] h-[1px] w-full bg-border" />
                      <Text class="px-[8px] pt-[4px] pb-[2px] text-[11px] text-muted-foreground">
                        快捷日期
                      </Text>
                      <Each of={buildQuickDateTimeOptions()} key={(option) => option.key}>
                        {(option) => (
                          <ContextRow
                            icon={
                              option().key === "in1h" || option().key === "tonight"
                                ? "Schedule"
                                : "Calendar"
                            }
                            label={option().label}
                            hint={option().hint}
                            onPress={() =>
                              run(() =>
                                patchTask(task().id, { due_date: option().value.getTime() }),
                              )
                            }
                          />
                        )}
                      </Each>
                      <ContextRow
                        icon="Date"
                        label="选择日期和时间…"
                        onPress={() => {
                          const id = task().id;
                          close();
                          dueTaskId.set(id);
                        }}
                      />
                      <ContextRow
                        icon="Close"
                        label="清除截止"
                        onPress={() => run(() => quickDue(task(), null))}
                      />
                      <ContextRow
                        icon="Bell"
                        label="设置提醒"
                        onPress={() => panel.set("reminder")}
                      />
                      <ContextRow
                        icon="Notes"
                        label="添加评论"
                        onPress={() => panel.set("comment")}
                      />
                      <View class="my-[4px] h-[1px] w-full bg-border" />
                      <ContextRow
                        icon="Copy"
                        label="复制任务"
                        onPress={() => run(() => duplicateTask(task()))}
                      />
                      <ContextRow
                        icon="Delete"
                        label="删除任务"
                        destructive
                        onPress={() => run(() => deleteTask(task()))}
                      />
                    </If>
                    <If when={panel() === "project"}>
                      {backRow("移动到项目")}
                      <ContextRow
                        icon="Email"
                        label="收件箱"
                        onPress={() => run(() => patchTask(task().id, { project_id: null }))}
                      />
                      <ScrollArea class="max-h-[260px] w-full">
                        <Each of={projects()} key={(project) => project.id}>
                          {(project) => (
                            <ContextRow
                              icon="Folder"
                              label={project().title}
                              onPress={() =>
                                run(() => patchTask(task().id, { project_id: project().id }))
                              }
                            />
                          )}
                        </Each>
                      </ScrollArea>
                    </If>
                    <If when={panel() === "labels"}>
                      {backRow("修改标签")}
                      <If when={labels().length === 0}>
                        <View class="px-[10px] py-[8px]">
                          <Text class="text-[13px] text-muted-foreground">还没有标签，可在侧栏新建</Text>
                        </View>
                      </If>
                      <ScrollArea class="max-h-[220px] w-full">
                        <Each of={labels()} key={(label) => label.id}>
                          {(label) => {
                            const checked = () =>
                              (labelsByTask()[task().id] ?? []).some((row) => row.id === label().id);
                            return (
                              <View
                                class="h-[30px] w-full flex-row items-center gap-[8px] px-[8px] rounded-[4px] hover:bg-accent active:bg-accent"
                                role="button"
                                accessibilityLabel={`标签 ${label().title}`}
                                accessibilityState={{ selected: checked() }}
                                onPress={() => void toggleTaskLabelById(task().id, label())}
                              >
                                <View
                                  class="w-[10px] h-[10px] rounded-full shrink-0"
                                  style={{ backgroundColor: label().hex_color }}
                                />
                                <Text class="flex-1 min-w-0 text-[14px] text-foreground line-clamp-1">
                                  {label().title}
                                </Text>
                                <If when={checked()}>
                                  <Icon name="Check" size="sm" color={token("primary")} />
                                </If>
                              </View>
                            );
                          }}
                        </Each>
                      </ScrollArea>
                    </If>
                    <If when={panel() === "reminder"}>
                      {backRow("设置提醒")}
                      <If when={taskReminderGroups(task()).relative.length > 0}>
                        <Each
                          of={taskReminderGroups(task()).relative}
                          key={(option) => option.key}
                        >
                          {(option) => (
                            <ContextRow
                              icon={option().key === "endAt" ? "Bell" : "Schedule"}
                              label={option().label}
                              hint={option().hint}
                              onPress={() =>
                                run(() => addReminder(task().id, option().value.getTime()))
                              }
                            />
                          )}
                        </Each>
                        <View class="my-[4px] h-[1px] w-full bg-border" />
                      </If>
                      <Each of={taskReminderGroups(task()).general} key={(option) => option.key}>
                        {(option) => (
                          <ContextRow
                            icon={
                              option().key === "in1h" || option().key === "tonight"
                                ? "Schedule"
                                : "Calendar"
                            }
                            label={option().label}
                            hint={option().hint}
                            onPress={() =>
                              run(() => addReminder(task().id, option().value.getTime()))
                            }
                          />
                        )}
                      </Each>
                      <View class="my-[4px] h-[1px] w-full bg-border" />
                      <ContextRow
                        icon="Bell"
                        label="1 小时后（持续提醒）"
                        onPress={() =>
                          run(() => addReminder(task().id, Date.now() + 3_600_000, true))
                        }
                      />
                      <ContextRow
                        icon="Calendar"
                        label="自定义时间…"
                        onPress={() => {
                          const id = task().id;
                          close();
                          reminderTaskId.set(id);
                        }}
                      />
                    </If>
                    <If when={panel() === "comment"}>
                      {backRow("添加评论")}
                      <View class="px-[8px] pt-[4px] pb-[8px] flex-col gap-[8px]">
                        <TextField
                          size="sm"
                          placeholder="输入评论…"
                          accessibilityLabel="右键菜单评论"
                          value={commentDraft()}
                          onChange={(e) => commentDraft.set(e.value)}
                          onSubmit={(e) => {
                            if (e.value.trim()) {
                              void addComment(task().id, e.value);
                              close();
                            }
                          }}
                        />
                        <Button
                          size="sm"
                          variant="primary"
                          accessibilityLabel="提交评论"
                          onPress={() => {
                            if (commentDraft().trim()) {
                              void addComment(task().id, commentDraft());
                              close();
                            }
                          }}
                        >
                          添加评论
                        </Button>
                      </View>
                    </If>
                    </View>
                    </ScrollArea>
                  </View>
                </View>
              );
            }}
          </If>
        )}
      </If>
      <DatePickerDialog
        open={dueTaskId() != null}
        title={dueTask() ? `设置截止时间 · ${dueTask()!.title}` : "设置截止时间"}
        testID="context-due-picker"
        withTime
        defaultHour={18}
        defaultMinute={0}
        clearable
        value={dueTask()?.due_date ?? null}
        onOpenChange={(open) => {
          if (!open) dueTaskId.set(null);
        }}
        onPick={(ms) => {
          const id = dueTaskId();
          if (id != null) void patchTask(id, { due_date: ms });
        }}
      />
      <DatePickerDialog
        open={reminderTaskId() != null}
        title={reminderTask() ? `设置提醒 · ${reminderTask()!.title}` : "设置提醒"}
        testID="context-reminder-picker"
        withTime
        defaultHour={9}
        defaultMinute={0}
        value={null}
        onOpenChange={(open) => {
          if (!open) reminderTaskId.set(null);
        }}
        onPick={(ms) => {
          const id = reminderTaskId();
          if (id != null && ms != null) void addReminder(id, ms);
        }}
      />
    </>
  );
}

/** 项目右键菜单（侧栏项目行 / 已归档行）：编辑 / 归档·恢复 / 删除保护，确认区菜单内联。 */
export function ProjectContextMenuOverlay() {
  const mode = signal<"main" | "archive" | "restore" | "delete" | "blocked">("main");
  effect(() => {
    if (projectContextMenu() == null) untracked(() => mode.set("main"));
  });
  return (
    <If when={projectContextMenu()}>
      {(menu) => {
        const project = () =>
          projects().find((row) => row.id === menu().projectId) ??
          archivedProjects().find((row) => row.id === menu().projectId) ??
          null;
        const undoneCount = () =>
          tasks().filter(
            (task) => task.project_id === menu().projectId && task.done === 0,
          ).length;
        return (
          <If when={project()}>
            {(row) => {
              const close = () => {
                mode.set("main");
                projectContextMenu.set(null);
              };
              const run = (fn: () => unknown) => {
                close();
                void fn();
              };
              return (
                <View class="absolute inset-0" style={{ zIndex: 85 }}>
                  <View class="absolute inset-0" onPress={close} />
                  <View
                    class="absolute w-[248px] flex-col rounded-[8px] border p-[4px] overflow-hidden"
                    style={{
                      backgroundColor: token("menu-background"),
                      borderColor: token("menu-border"),
                      left: Math.max(8, Math.min(menu().x, windowSize().width - 256)),
                      top: Math.max(8, Math.min(menu().y, windowSize().height - 400)),
                    }}
                  >
                    <View class="px-[10px] py-[6px]">
                      <Text class="text-[13px] text-muted-foreground line-clamp-1">
                        {row().title}
                      </Text>
                    </View>
                    <View class="my-[4px] h-[1px] w-full bg-border" />
                    <If when={mode() === "main"}>
                      <ContextRow
                        icon="Edit"
                        label="编辑项目"
                        onPress={() => run(() => editProjectTarget.set(row()))}
                      />
                      <If when={menu().archived === true}>
                        <ContextRow
                          icon="Back"
                          label="取消归档"
                          onPress={() => mode.set("restore")}
                        />
                      </If>
                      <If when={menu().archived !== true}>
                        <ContextRow
                          icon="Archive"
                          label="归档项目"
                          onPress={() => mode.set("archive")}
                        />
                      </If>
                      <ContextRow
                        icon="Delete"
                        label="删除项目"
                        destructive
                        onPress={() => mode.set(undoneCount() > 0 ? "blocked" : "delete")}
                      />
                    </If>
                    <If when={mode() === "archive"}>
                      <View class="px-[10px] py-[6px] flex-col gap-[6px]">
                        <Text class="text-[13px] font-semibold text-foreground">
                          确定要归档「{row().title}」吗？
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">
                          归档后项目从列表收起，可在「已归档」中恢复。
                        </Text>
                        <View class="flex-row justify-end gap-[6px] pt-[2px]">
                          <Button
                            size="xs"
                            accessibilityLabel="取消归档确认"
                            onPress={() => mode.set("main")}
                          >
                            取消
                          </Button>
                          <Button
                            size="xs"
                            variant="primary"
                            accessibilityLabel="确认归档项目"
                            onPress={() => run(() => archiveProject(row()))}
                          >
                            归档
                          </Button>
                        </View>
                      </View>
                    </If>
                    <If when={mode() === "restore"}>
                      <View class="px-[10px] py-[6px] flex-col gap-[6px]">
                        <Text class="text-[13px] font-semibold text-foreground">
                          确定要取消归档「{row().title}」吗？
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">
                          恢复后项目回到侧栏列表。
                        </Text>
                        <View class="flex-row justify-end gap-[6px] pt-[2px]">
                          <Button
                            size="xs"
                            accessibilityLabel="取消恢复确认"
                            onPress={() => mode.set("main")}
                          >
                            取消
                          </Button>
                          <Button
                            size="xs"
                            variant="primary"
                            accessibilityLabel="确认恢复项目"
                            onPress={() => run(() => restoreProject(row()))}
                          >
                            恢复
                          </Button>
                        </View>
                      </View>
                    </If>
                    <If when={mode() === "delete"}>
                      <View class="px-[10px] py-[6px] flex-col gap-[6px]">
                        <Text class="text-[13px] font-semibold text-foreground">
                          确定要删除项目「{row().title}」吗？
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">删除后 5 秒内可撤销。</Text>
                        <View class="flex-row justify-end gap-[6px] pt-[2px]">
                          <Button
                            size="xs"
                            accessibilityLabel="取消删除确认"
                            onPress={() => mode.set("main")}
                          >
                            取消
                          </Button>
                          <Button
                            size="xs"
                            variant="destructive"
                            accessibilityLabel="确认删除项目"
                            onPress={() => run(() => deleteProject(row()))}
                          >
                            删除
                          </Button>
                        </View>
                      </View>
                    </If>
                    <If when={mode() === "blocked"}>
                      <View class="px-[10px] py-[6px] flex-col gap-[6px]">
                        <Text class="text-[13px] font-semibold text-foreground">无法删除</Text>
                        <Text class="text-[12px] text-muted-foreground">
                          该项目下还有 {undoneCount()} 条未完成任务，请先清空或移走任务后再删除。
                        </Text>
                        <View class="flex-row justify-end pt-[2px]">
                          <Button
                            size="xs"
                            accessibilityLabel="我知道了"
                            onPress={close}
                          >
                            我知道了
                          </Button>
                        </View>
                      </View>
                    </If>
                  </View>
                </View>
              );
            }}
          </If>
        );
      }}
    </If>
  );
}
