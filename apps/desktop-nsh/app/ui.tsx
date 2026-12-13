// 壳层与列表：标题栏、侧栏、视图头、任务行/分组、空态、轻提示宿主。
import { appInfo, signal, Text, View, windowSize } from "nsh";
import { TitleBar } from "nsh/base";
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
  FloatingActionButton,
  Icon,
  IconButton,
  MiuixText,
  NavigationBar,
  NavigationBarItem,
  NavigationRail,
  NavigationRailItem,
  ScrollArea,
  SearchBar,
  Snackbar,
  TextField,
  TopAppBar,
} from "nsh-miuix";
import {
  activeFilterId,
  activeLabelId,
  activeProjectId,
  applySavedFilter,
  counts,
  createTask,
  dismissToast,
  archiveProject,
  deleteProject,
  labels,
  labelsByTask,
  listRows,
  newLabelOpen,
  newProjectOpen,
  newTaskOpen,
  projectCount,
  projects,
  savedFilters,
  selectView,
  selectedTaskId,
  selectTask,
  showDone,
  sidebarCollapsed,
  searchOpen,
  searchQuery,
  layout,
  nextDue,
  taskReminders,
  toast,
  toggleTask,
  todayZero,
  view,
  viewTitle,
} from "./store";
import type { ViewKey } from "./store";
import type { Task } from "./types";
import { formatDue, isOverdue, PRIORITY_COLOR } from "./format";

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

/** 顶部 48 高自绘标题栏（系统标题栏已隐藏，caption 由 TitleBar 让位）。 */
export function Titlebar() {
  const info = appInfo();
  return (
    <TitleBar class="h-[48px] w-full flex-row items-center gap-[8px] px-[12px] bg-background border-b border-border">
      <View class="w-[20px] h-[20px] rounded-[6px] bg-primary items-center justify-center">
        <Text class="text-[11px] font-bold text-primary-foreground">O</Text>
      </View>
      <Text class="text-[13px] font-semibold text-foreground">Orbit</Text>
      <Text class="text-[11px] text-muted-foreground">NSH · {info.version ?? ""}</Text>
      <View class="flex-1" />
      <Text class="text-[11px] text-muted-foreground">{viewTitle()}</Text>
    </TitleBar>
  );
}

/** 项目/标签业务行：保留色点语义，几何与官方 NavigationRailItem（42 高 / 16 圆角）对齐。 */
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
          ? "h-[42px] w-full shrink-0 flex-row items-center gap-[14px] px-[14px] rounded-[16px] bg-secondary"
          : "h-[42px] w-full shrink-0 flex-row items-center gap-[14px] px-[14px] rounded-[16px] active:bg-muted"
      }
      onPress={props.onPress}
    >
      <View class="w-[28px] h-[28px] shrink-0 items-center justify-center">
        <View
          class="w-[10px] h-[10px] rounded-full"
          style={{ backgroundColor: props.dotColor }}
        />
      </View>
      <Text
        class={
          props.selected
            ? "flex-1 min-w-0 text-[13px] font-medium text-foreground"
            : "flex-1 min-w-0 text-[13px] text-foreground"
        }
      >
        {props.label}
      </Text>
      <If when={(props.count ?? 0) > 0}>
        <Text class="text-[11px] text-muted-foreground">{props.count}</Text>
      </If>
    </View>
  );
}

function SidebarSection(props: { title: string; action?: () => void; actionLabel?: string }) {
  return (
    <View class="h-[26px] flex-row items-center justify-between px-[14px] pt-[8px]">
      <Text class="text-[11px] font-semibold text-muted-foreground">{props.title}</Text>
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
 * 官方三档响应式断点（`AdaptiveUtils.kt`，nsh-miuix `responsive.rs` 同源）：
 * ≥840 显示侧栏（≥1200 自动展开，840–1199 图标栏），<840 隐藏侧栏改底部 `NavigationBar`。
 */
export function railVisible(): boolean {
  return windowSize().width >= 840;
}

/** ≥1200 才允许展开侧栏（`EXPAND_RAIL_WIDTH`）；以下宽度强制图标栏。 */
export function railExpanded(): boolean {
  return windowSize().width >= 1200;
}

/**
 * 官方 NavigationRail（docked Original 档，glass=false）：智能视图 + 项目/标签树 + 底部入口。
 * 宽度 <1200 时强制折叠为图标栏（官方 `shouldExpandNavigationRail`），折叠钮只在可展开档出现。
 */
export function Sidebar() {
  const collapsed = () => sidebarCollapsed() || !railExpanded();
  return (
    <NavigationRail
      glass={false}
      collapsedWidth={64}
      collapsed={collapsed()}
      header={
        <View class="w-full h-[40px] flex-row items-center gap-[8px]">
          <If when={collapsed() && railExpanded()}>
            <View class="flex-1 items-center">
              <IconButton
                icon="SidebarExpand"
                size="sm"
                glass={false}
                accessibilityLabel="展开侧栏"
                onPress={() => sidebarCollapsed.set(false)}
              />
            </View>
          </If>
          <If when={!collapsed()}>
            <View class="w-[22px] h-[22px] rounded-[7px] bg-primary items-center justify-center">
              <Text class="text-[11px] font-bold text-primary-foreground">O</Text>
            </View>
            <Text class="flex-1 text-[13px] font-semibold text-foreground">Orbit</Text>
            <IconButton
              icon="SidebarCollapse"
              size="xs"
              glass={false}
              accessibilityLabel="折叠侧栏"
              onPress={() => sidebarCollapsed.set(true)}
            />
          </If>
        </View>
      }
      footer={
        <View class="w-full flex-col gap-[4px] pt-[8px] border-t border-border">
          <NavigationRailItem
            label="统计"
            icon="DigitalStatistics"
            selected={view() === "stats"}
            onPress={() => selectView("stats")}
          />
          <NavigationRailItem
            label="回收站"
            icon="Delete"
            selected={view() === "trash"}
            onPress={() => selectView("trash")}
          />
          <NavigationRailItem
            label="设置"
            icon="Settings"
            selected={view() === "settings"}
            onPress={() => selectView("settings")}
          />
        </View>
      }
    >
      <Each of={NAV_ITEMS} key={(item) => item.key}>
        {(item) => (
          <NavigationRailItem
            label={item().label}
            icon={item().icon as never}
            selected={view() === item().key}
            badge={
              counts()[item().countKey] > 0 ? (
                <Badge variant="secondary" text={String(counts()[item().countKey])} />
              ) : undefined
            }
            onPress={() => selectView(item().key)}
          />
        )}
      </Each>

      <If when={!collapsed()}>
        <ScrollArea class="flex-1 min-h-0">
          <View class="pb-[8px] flex-col gap-[2px]">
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
    </NavigationRail>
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
      <TopAppBar
        title={viewTitle()}
        glass={false}
        actions={
          <View class="flex-row items-center gap-[4px]">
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
              icon="Search"
              glass={false}
              accessibilityLabel="搜索"
              onPress={() => {
                searchOpen.update((v) => !v);
                if (!searchOpen()) searchQuery.set("");
              }}
            />
            <IconButton
              icon="Add"
              glass={false}
              accessibilityLabel="新建"
              onPress={() => newTaskOpen.set(true)}
            />
            <If when={view() === "project"}>
              <DropdownMenu
                trigger={
                  <IconButton icon="More" glass={false} accessibilityLabel="项目操作" />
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
                <IconButton icon="More" glass={false} accessibilityLabel="更多操作" />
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
              <DropdownMenuItem onSelect={() => selectView("stats")}>统计</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("trash")}>回收站</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => selectView("settings")}>设置</DropdownMenuItem>
            </DropdownMenu>
          </View>
        }
      />
      <If when={searchOpen()}>
        <View class="px-[12px] pb-[8px]">
          <SearchBar
            value={searchQuery()}
            placeholder="搜索标题与描述"
            onChange={(e) => searchQuery.set(e.value)}
            onSearch={(e) => searchQuery.set(e.value)}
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

function EmptyState(props: { title: string; subtitle?: string }) {
  return (
    <View class="items-center justify-center gap-[6px] py-[72px]">
      <Icon name="Tasks" size="lg" />
      <MiuixText textType="title4">{props.title}</MiuixText>
      <MiuixText textType="body2" tone="muted">
        {props.subtitle ?? ""}
      </MiuixText>
    </View>
  );
}

function TaskRow(props: { task: Task }) {
  const overdue = isOverdue(props.task.due_date, todayZero());
  return (
    <View
      class={
        selectedTaskId() === props.task.id
          ? "flex-row items-center gap-[8px] pl-[6px] pr-[10px] py-[5px] rounded-[10px] bg-secondary"
          : "flex-row items-center gap-[8px] pl-[6px] pr-[10px] py-[5px] rounded-[10px] active:bg-muted"
      }
      onPress={() => selectTask(props.task.id)}
    >
      <CheckboxHost task={props.task} />
      <View class="flex-1 min-w-0 flex-col gap-[1px]">
        <Text
          class={
            props.task.done !== 0
              ? "text-[13px] text-muted-foreground line-through"
              : "text-[13px] text-foreground"
          }
        >
          {props.task.title}
        </Text>
        <View class="flex-row items-center gap-[6px]">
          <If when={props.task.due_date != null}>
            <Text
              class={
                overdue ? "text-[11px] text-destructive" : "text-[11px] text-muted-foreground"
              }
            >
              {formatDue(props.task.due_date, todayZero())}
            </Text>
          </If>
          <If when={props.task.my_day_date != null}>
            <Text class="text-[11px] text-primary">我的一天</Text>
          </If>
          <If when={taskReminders(props.task.id).length > 0}>
            <Icon name="Schedule" size="xs" />
          </If>
          <If when={props.task.repeat_mode > 0}>
            <Icon name="Refresh" size="xs" />
          </If>
          <TagChips taskId={props.task.id} />
        </View>
      </View>
      <If when={props.task.priority > 0}>
        <View
          class="w-[3px] h-[16px] rounded-full"
          style={{ backgroundColor: PRIORITY_COLOR[props.task.priority] }}
        />
      </If>
      <If when={props.task.is_favorite !== 0}>
        <Icon name="Star" size="xs" />
      </If>
    </View>
  );
}

/** 任务行勾选框：miuix Checkbox + core 完成引擎。 */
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
            <Text class="text-[10px] text-muted-foreground">{label().title}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** 任务列表：扁平行（分组头 + 任务），单 `<Each>` 保持响应式。 */
export function TaskList() {
  const quickTitle = signal("");
  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="px-[12px] py-[10px] flex-col gap-[1px]">
        <View class="px-[6px] pb-[6px]">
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
        <If when={listRows().length === 0}>
          <EmptyState
            title={searchQuery().trim() ? "没有匹配的任务" : "这里还没有任务"}
            subtitle={searchQuery().trim() ? "换个关键词试试" : "按 + 新建一个任务"}
          />
        </If>
        <Each of={listRows()} key={(row) => row.key}>
          {(row) =>
            row().kind === "header" ? (
              <Text class="px-[10px] pt-[10px] pb-[3px] text-[11px] font-semibold text-muted-foreground">
                {row().label} · {row().count}
              </Text>
            ) : (
              <TaskRow task={row().task!} />
            )
          }
        </Each>
      </View>
    </ScrollArea>
  );
}

/** 右下角悬浮新建按钮（Scaffold 插槽）。 */
export function NewTaskFab() {
  return (
    <FloatingActionButton
      icon="Add"
      glass
      accessibilityLabel="新建任务"
      onPress={() => newTaskOpen.set(true)}
    />
  );
}

/** 轻提示宿主：删除撤销等动作走 action。 */
export function ToastHost() {
  return (
    <Snackbar
      open={toast() != null}
      message={toast()?.message ?? ""}
      actionLabel={toast()?.actionLabel}
      dismissible
      durationMs={4500}
      onAction={() => {
        const current = toast();
        dismissToast();
        current?.onAction?.();
      }}
      onDismiss={dismissToast}
    />
  );
}
