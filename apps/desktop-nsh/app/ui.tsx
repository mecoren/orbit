// 壳层与列表：标题栏、侧栏、视图头、任务行/分组、空态、轻提示宿主。
import { appInfo, computed, List, signal, Text, token, View, windowSize } from "nsh";
import { TitleBar } from "nsh/base";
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
import {
  activeFilterId,
  activeLabelId,
  activeProjectId,
  appearanceMode,
  applySavedFilter,
  counts,
  createTask,
  dismissToast,
  archiveProject,
  deleteProject,
  labels,
  labelsByTask,
  listRows,
  masterPasswordEnabled,
  newLabelOpen,
  newProjectOpen,
  newTaskOpen,
  openSettings,
  projectCount,
  projects,
  savedFilters,
  selectView,
  selectedTaskId,
  selectTask,
  showDone,
  sidebarCollapsed,
  searchQuery,
  layout,
  nextDue,
  taskHasFlag,
  taskReminders,
  toast,
  toggleTask,
  todayZero,
  view,
  viewTitle,
} from "./store";
import type { ListRow, ViewKey } from "./store";
import type { Task } from "./types";
import { formatDue, isOverdue, PRIORITY_COLOR } from "./format";
import { planDayOpen } from "./dialogs";

const NAV_ITEMS: { key: ViewKey; label: string; icon: string; countKey: keyof Counts }[] = [
  { key: "myday", label: "我的一天", icon: "HomeScreen", countKey: "myDay" },
  { key: "today", label: "今天", icon: "Schedule", countKey: "today" },
  { key: "week", label: "最近 7 天", icon: "Date", countKey: "week" },
  { key: "inbox", label: "收件箱", icon: "Email", countKey: "inbox" },
  { key: "all", label: "全部任务", icon: "All", countKey: "undone" },
  { key: "favorite", label: "收藏", icon: "Favorites", countKey: "favorite" },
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

/** 标题栏搜索宽：280–480 随视口 34% 伸缩（GPUI chrome 同口径）。 */
function titlebarSearchWidth(): number {
  return Math.round(Math.max(280, Math.min(480, windowSize().width * 0.34)));
}

/** 窗口控制按钮：GPUI caption 46×32 顶对齐（关闭钮悬停 ember #d9480f 白图标）。 */
function WindowButton(props: {
  control: "minimize" | "maximize" | "close";
  icon: () => string;
  label: () => string;
}) {
  const hover = signal(false);
  const danger = props.control === "close";
  const background = () => {
    if (!hover()) return "transparent";
    return danger ? "#d9480f" : token("muted");
  };
  const iconColor = () => (hover() && danger ? "#ffffff" : token("foreground"));
  return (
    <View
      desktop={{ windowControl: props.control }}
      class="w-[46px] h-[32px] shrink-0 items-center justify-center"
      style={{ backgroundColor: background() }}
      role="button"
      accessibilityLabel={props.label()}
      onMouseEnter={() => hover.set(true)}
      onMouseLeave={() => hover.set(false)}
    >
      <Icon name={props.icon()} size="sm" color={iconColor()} />
    </View>
  );
}

/** 顶部 48 高自绘标题栏（系统标题栏隐藏、窗口钮自绘 46×32）；品牌块 184 + 居中搜索。 */
export function Titlebar() {
  const info = appInfo();
  const searchWidth = () => titlebarSearchWidth();
  const searchLeft = () => Math.round((windowSize().width - searchWidth()) / 2);
  const maximized = () => windowState()?.mode === "maximized";
  return (
    <TitleBar testID="titlebar" class="relative h-[48px] w-full flex-row items-center gap-[8px] px-[12px] bg-transparent">
      <View class="w-[184px] shrink-0 flex-row items-center gap-[8px]">
        <View class="w-[24px] h-[24px] rounded-[10px] bg-primary items-center justify-center">
          <Text class="text-[12px] font-bold text-primary-foreground">O</Text>
        </View>
        <Text class="text-[15px] font-semibold text-foreground">Orbit</Text>
        <Text class="text-[12px] text-muted-foreground">{info.version ?? ""}</Text>
      </View>
      <View class="flex-1" />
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
            placeholder="搜索任务（Ctrl+F）"
            accessibilityLabel="全局搜索"
            inputRef={(ref) => {
              titlebarSearchInput = ref;
            }}
            onChange={(e) => searchQuery.set(e.value)}
            onSearch={(e) => searchQuery.set(e.value)}
          />
        </View>
      </If>
      <View testID="window-controls" class="absolute right-0 top-0 h-[32px] flex-row">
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
    </TitleBar>
  );
}

/** 项目/标签行：Argus 30 高、6 圆角、色点 7；选中用 accent 8% 软底。 */
function DataRow(props: {
  label: string;
  dotColor: string;
  selected: boolean;
  count?: number;
  onPress: () => void;
}) {
  return (
    <View
      class={
        props.selected
          ? "h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[12px] bg-accent"
          : "h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[8px] rounded-[12px] active:bg-muted"
      }
      accessibilityLabel={props.label}
      onPress={props.onPress}
    >
      <View class="w-[18px] shrink-0 items-center justify-center">
        <View
          class="w-[7px] h-[7px] rounded-full"
          style={{ backgroundColor: props.dotColor }}
        />
      </View>
      <Text
        class={
          props.selected
            ? "flex-1 min-w-0 text-[12px] font-medium text-foreground"
            : "flex-1 min-w-0 text-[12px] text-foreground"
        }
      >
        {props.label}
      </Text>
      <If when={(props.count ?? 0) > 0}>
        <Text class="text-[12px] text-muted-foreground">{props.count}</Text>
      </If>
    </View>
  );
}

function SidebarSection(props: { title: string; action?: () => void; actionLabel?: string }) {
  return (
    <View class="h-[28px] flex-row items-center justify-between px-[8px] pt-[6px]" testID={`sidebar-section-${props.title}`}>
      <Text class="text-[12px] font-semibold text-muted-foreground">{props.title}</Text>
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
  return windowSize().width >= 840;
}

/** ≥1200 才允许展开侧栏（`EXPAND_RAIL_WIDTH`）；以下宽度强制折叠 48。 */
export function railExpanded(): boolean {
  return windowSize().width >= 1200;
}

/** 单个导航目标：Argus 36 高、4 圆角，图标 16 位。 */
function NavRow(props: {
  label: string;
  icon: string;
  selected: boolean;
  count?: number;
  collapsed: boolean;
  onPress: () => void;
}) {
  return (
    <View
      class={
        props.selected
          ? "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] bg-accent"
          : "h-[36px] w-full shrink-0 flex-row items-center gap-[10px] px-[10px] rounded-[14px] active:bg-muted"
      }
      accessibilityLabel={props.label}
      onPress={props.onPress}
    >
      <View
        class={
          props.collapsed
            ? "w-[32px] shrink-0 items-center justify-center"
            : "w-[18px] shrink-0 items-center justify-center"
        }
      >
        <Icon name={props.icon as never} size="sm" />
      </View>
      <If when={!props.collapsed}>
        <Text
          class={
            props.selected
              ? "flex-1 min-w-0 text-[15px] font-medium text-primary"
              : "flex-1 min-w-0 text-[15px] text-foreground"
          }
        >
          {props.label}
        </Text>
        <If when={(props.count ?? 0) > 0}>
          <Text class="text-[12px] text-muted-foreground">{props.count}</Text>
        </If>
      </If>
    </View>
  );
}

/**
 * Argus 侧导航：展开 184 / 折叠 48（自绘，完全对齐 GPUI 几何）
 * 无法覆写）；智能视图 + 项目/标签树 + 底部统计·回收站·设置。
 */
export function Sidebar() {
  const collapsed = () => sidebarCollapsed() || !railExpanded();
  return (
    <View
      class={
        collapsed()
          ? "w-[48px] h-full shrink-0 flex-col bg-transparent border-r border-border py-[6px]"
          : "w-[184px] h-full shrink-0 flex-col bg-transparent border-r border-border py-[6px]"
      }
    >
      <View class="h-[36px] shrink-0 flex-row items-center gap-[8px] px-[8px]">
        <View class="w-[24px] h-[24px] shrink-0 rounded-[10px] bg-primary items-center justify-center">
          <Text class="text-[12px] font-bold text-primary-foreground">O</Text>
        </View>
        <If when={!collapsed()}>
          <Text class="flex-1 text-[15px] text-foreground">Orbit</Text>
          <IconButton
            icon="SidebarCollapse"
            size="xs"
            accessibilityLabel="折叠侧栏"
            onPress={() => sidebarCollapsed.set(true)}
          />
        </If>
        <If when={collapsed() && railExpanded()}>
          <IconButton
            icon="SidebarExpand"
            size="xs"
            accessibilityLabel="展开侧栏"
            onPress={() => sidebarCollapsed.set(false)}
          />
        </If>
      </View>

      <View class="flex-1 min-h-0 flex-col gap-[1px] px-[4px] pt-[6px]">
        <Each of={NAV_ITEMS} key={(item) => item.key}>
          {(item) => (
            <NavRow
              label={item().label}
              icon={item().icon}
              selected={view() === item().key}
              count={counts()[item().countKey]}
              collapsed={collapsed()}
              onPress={() => selectView(item().key)}
            />
          )}
        </Each>

        <If when={!collapsed()}>
          <ScrollArea class="flex-1 min-h-0">
            <View class="pb-[6px] flex-col gap-[1px]">
              <SidebarSection
                title="项目"
                actionLabel="新建项目"
                action={() => newProjectOpen.set(true)}
              />
              <Each of={projects()} key={(project) => project.id}>
                {(project) => (
                  <DataRow
                    label={project().title}
                    dotColor={project().hex_color}
                    selected={view() === "project" && activeProjectId() === project().id}
                    count={projectCount(project().id)}
                    onPress={() => selectView("project", project().id)}
                  />
                )}
              </Each>

              <SidebarSection
                title="标签"
                actionLabel="新建标签"
                action={() => newLabelOpen.set(true)}
              />
              <Each of={labels()} key={(label) => label.id}>
                {(label) => (
                  <DataRow
                    label={label().title}
                    dotColor={label().hex_color}
                    selected={view() === "label" && activeLabelId() === label().id}
                    onPress={() => selectView("label", null, label().id)}
                  />
                )}
              </Each>
            </View>
          </ScrollArea>
        </If>
        <If when={collapsed()}>
          <View class="flex-1" />
        </If>

        <View class="shrink-0 flex-col gap-[1px] pt-[6px] border-t border-border">
          <NavRow
            label="统计"
            icon="DigitalStatistics"
            selected={view() === "stats"}
            collapsed={collapsed()}
            onPress={() => selectView("stats")}
          />
          <NavRow
            label="回收站"
            icon="Delete"
            selected={view() === "trash"}
            collapsed={collapsed()}
            onPress={() => selectView("trash")}
          />
          <NavRow
            label="设置"
            icon="Settings"
            selected={view() === "settings"}
            collapsed={collapsed()}
            onPress={() => selectView("settings")}
          />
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
export function ViewHeader() {
  const confirmProjectDelete = signal(false);
  const currentProject = () => projects().find((project) => project.id === activeProjectId()) ?? null;
  return (
    <View class="w-full flex-col shrink-0 border-b border-border">
      <View class="h-[32px] w-full flex-row items-center gap-[6px] px-[12px]">
        <Text class="flex-1 min-w-0 text-[17px] font-semibold text-foreground">
          {viewTitle()}
        </Text>
        <View class="flex-row items-center gap-[2px]">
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
          </DropdownMenu>
          <IconButton
            icon="Add"
            accessibilityLabel="新建任务"
            onPress={() => newTaskOpen.set(true)}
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
                onSelect={() => showDone.update((v) => !v)}
              >
                显示已完成
              </DropdownMenuItem>
              <If when={railExpanded()}>
                <DropdownMenuItem
                  checked={sidebarCollapsed()}
                  onSelect={() => sidebarCollapsed.update((v) => !v)}
                >
                  折叠侧栏
                </DropdownMenuItem>
              </If>
              <DropdownMenuSeparator />
              <DropdownMenuItem checked={layout() === "list"} onSelect={() => layout.set("list")}>
                列表
              </DropdownMenuItem>
              <DropdownMenuItem checked={layout() === "table"} onSelect={() => layout.set("table")}>
                表格
              </DropdownMenuItem>
              <DropdownMenuItem checked={layout() === "board"} onSelect={() => layout.set("board")}>
                看板
              </DropdownMenuItem>
              <DropdownMenuItem
                checked={layout() === "calendar"}
                onSelect={() => layout.set("calendar")}
              >
                日历
              </DropdownMenuItem>
              <DropdownMenuItem
                checked={layout() === "matrix"}
                onSelect={() => layout.set("matrix")}
              >
                四象限
              </DropdownMenuItem>
              {/* 窄窗（<840）侧栏隐藏：视图与项目/标签导航在此补位，宽窗不重复。 */}
              <If when={!railVisible()}>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => selectView("week")}>最近 7 天</DropdownMenuItem>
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
              <DropdownMenuItem onSelect={() => selectView("stats")}>统计</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("trash")}>回收站</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("settings")}>设置</DropdownMenuItem>
            </DropdownMenu>
        </View>
      </View>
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

function EmptyState(props: { title: string; subtitle?: string }) {
  return (
    <View class="items-center justify-center gap-[6px] py-[48px]">
      <Icon name="Tasks" size="lg" />
      <Text class="text-[17px] font-semibold text-foreground">{props.title}</Text>
      <Text class="text-[15px] text-muted-foreground">{props.subtitle ?? ""}</Text>
    </View>
  );
}

/** Argus 30 高单行任务：勾选 18、标题 13、元信息内联 11，选中 accent 软底无圆角。 */
function TaskRow(props: { task: Task }) {
  const overdue = () => isOverdue(props.task.due_date, todayZero());
  const project = () =>
    props.task.project_id == null
      ? "收件箱"
      : (projects().find((row) => row.id === props.task.project_id)?.title ?? "收件箱");
  return (
    <View
      class={
        selectedTaskId() === props.task.id
          ? "h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[10px] bg-accent active:bg-accent"
          : "h-[30px] w-full shrink-0 flex-row items-center gap-[8px] px-[10px] active:bg-muted"
      }
      onPress={() => selectTask(props.task.id)}
    >
      <CheckboxHost task={props.task} />
      <View class="flex-1 min-w-0 flex-row items-center gap-[6px]">
        <Text
          class={
            props.task.done !== 0
              ? "text-[15px] text-muted-foreground line-through"
              : "text-[15px] text-foreground"
          }
        >
          {props.task.title}
        </Text>
        <If when={props.task.my_day_date != null}>
          <Text class="text-[12px] text-primary">我的一天</Text>
        </If>
        <If when={taskReminders(props.task.id).length > 0}>
          <Icon name="Schedule" size="xs" />
        </If>
        <If when={props.task.repeat_mode > 0}>
          <Icon name="Refresh" size="xs" />
        </If>
        <If when={taskHasFlag("described", props.task.id)}>
          <Icon name="Notes" size="xs" />
        </If>
        <If when={taskHasFlag("attachments", props.task.id)}>
          <Icon name="File" size="xs" />
        </If>
        <If when={taskHasFlag("openSubtasks", props.task.id)}>
          <Icon name="Tasks" size="xs" />
        </If>
        <If when={taskHasFlag("dependencies", props.task.id)}>
          <Icon name="Link" size="xs" />
        </If>
        <TagChips taskId={props.task.id} />
      </View>
      <Text class="w-[110px] shrink-0 text-[12px] text-muted-foreground">{project()}</Text>
      <If when={props.task.due_date != null}>
        <Text
          class={
            overdue()
              ? "w-[92px] shrink-0 text-[12px] text-destructive"
              : "w-[92px] shrink-0 text-[12px] text-muted-foreground"
          }
        >
          {formatDue(props.task.due_date, todayZero())}
        </Text>
      </If>
      <If when={props.task.due_date == null}>
        <Text class="w-[92px] shrink-0 text-[12px] text-muted-foreground">—</Text>
      </If>
      <View class="w-[52px] shrink-0 flex-row items-center gap-[4px]">
        <If when={props.task.priority > 0}>
          <View
            class="w-[3px] h-[14px] rounded-full"
            style={{ backgroundColor: PRIORITY_COLOR[props.task.priority] }}
          />
        </If>
        <If when={props.task.is_favorite !== 0}>
          <Icon name="Star" size="xs" />
        </If>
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
  const tags = labelsByTask()[props.taskId] ?? [];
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

/** 分组头：Argus 30 高、accent 8% 底、下边线、chevron + 7px 点 + 计数。 */
function GroupHeader(props: { label: string; count: number }) {
  return (
    <View class="h-[30px] w-full shrink-0 flex-row items-center gap-[6px] px-[10px] bg-accent border-b border-border">
      <Icon name="ChevronRight" size="xs" />
      <View class="w-[7px] h-[7px] rounded-full bg-primary" />
      <Text class="flex-1 text-[12px] font-semibold text-primary">{props.label}</Text>
      <Text class="text-[12px] text-muted-foreground">{props.count}</Text>
    </View>
  );
}

/** 分组头单元：List 回收行，按 row 访问器读值（单元格复用时不串数据）。 */
function GroupHeaderCell(props: { row: () => ListRow }) {
  return <GroupHeader label={props.row().label} count={props.row().count} />;
}

/** 任务行单元：List 回收行，行内从 row 访问器读任务。 */
function TaskRowCell(props: { row: () => ListRow }) {
  return <TaskRow task={props.row().task!} />;
}

/** 任务列表：8 圆角卡 + 40 卡头 + 快速添加 + 34 列表头 + 虚拟化 30 行（List）。 */
export function TaskList() {
  const quickTitle = signal("");
  const taskCount = () => listRows().filter((row) => row.kind === "task").length;
  return (
    <View class="flex-1 min-h-0 px-[16px] py-[12px] flex-col">
      <View class="flex-1 min-h-0 flex-col rounded-[26px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.05)] overflow-hidden">
        <View class="h-[40px] w-full shrink-0 flex-row items-center gap-[8px] px-[12px] border-b border-border">
          <Text class="flex-1 text-[17px] font-semibold text-foreground">{viewTitle()}</Text>
          <Text class="text-[15px] text-muted-foreground">{taskCount()} 项</Text>
        </View>
        <View class="w-full shrink-0 px-[10px] py-[4px] border-b border-border">
          <TextField
            placeholder="添加任务，回车创建"
            accessibilityLabel="快速添加"
            value={quickTitle()}
            onChange={(e) => quickTitle.set(e.value)}
            onSubmit={async (e) => {
              const text = e.value.trim();
              if (!text) return;
              quickTitle.set("");
              const current = view();
              await createTask({
                title: text,
                project_id: current === "project" ? activeProjectId() : null,
                due_date: current === "today" ? nextDue(0) : null,
                my_day_date: current === "myday" ? todayZero() : null,
              });
            }}
          />
        </View>
        <View class="h-[34px] w-full shrink-0 flex-row items-center gap-[8px] px-[10px] border-b border-border">
          <View class="w-[18px] shrink-0" />
          <Text class="flex-1 text-[12px] font-semibold text-muted-foreground">任务</Text>
          <Text class="w-[110px] shrink-0 text-[12px] font-semibold text-muted-foreground">项目</Text>
          <Text class="w-[92px] shrink-0 text-[12px] font-semibold text-muted-foreground">截止</Text>
          <Text class="w-[52px] shrink-0 text-[12px] font-semibold text-muted-foreground">优先级</Text>
        </View>
        <If when={listRows().length === 0}>
          <EmptyState
            title={searchQuery().trim() ? "没有匹配的任务" : "这里还没有任务"}
            subtitle={searchQuery().trim() ? "换个关键词试试" : "按 + 新建一个任务"}
          />
        </If>
        <If when={listRows().length > 0}>
          <List
            testID="task-list"
            class="flex-1 min-h-0"
            each={listRows()}
            keyExtractor={(row) => row.key}
            estimatedItemSize={30}
          >
            {(row) => {
              // 回收单元格：按行类型 computed 分支，复用换行时才重建分支。
              const kind = computed(() => row().kind);
              return (
                <If
                  when={kind() === "header"}
                  else={<TaskRowCell row={row} />}
                >
                  <GroupHeaderCell row={row} />
                </If>
              );
            }}
          </List>
        </If>
      </View>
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
        onPress={() => openSettings("about")}
      >
        <Text class="text-[12px] text-muted-foreground">v{info.version ?? ""}</Text>
      </View>
      <StatusFigure label="任务" value={counts().all} />
      <StatusFigure label="未完成" value={counts().undone} />
      <StatusFigure label="已完成" value={counts().done} />
      <StatusFigure label="今日" value={counts().today} />
      <View class="flex-1" />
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
