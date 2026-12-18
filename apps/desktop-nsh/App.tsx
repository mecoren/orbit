// Orbit 的 NSH 桌面壳入口：标题栏 + 侧栏 + 列表 + 详情，全部由 nsh 原生原语 + nsh/base 组件承载。
import { effect, keymap, mount, Text, View, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { ProgressIndicator, Scaffold, ThemeScope } from "./app/kit";
import {
  EditProjectDialog,
  NewLabelDialog,
  NewProjectDialog,
  NewTaskDialog,
  PlanDayDialog,
  ShortcutHelpDialog,
} from "./app/dialogs";
import {
  CommandPaletteDialog,
  GlobalSearchDialog,
  ReviewCenterView,
  TriageDialog,
  WeeklyReviewDialog,
} from "./app/actions";
import { DetailPanel } from "./app/detail";
import {
  accentColor,
  appearanceMode,
  batchMode,
  clearSelection,
  commandPaletteOpen,
  ensureBoot,
  newLabelOpen,
  newProjectOpen,
  FONT_SIZE_SCALES,
  fontSizeLevel,
  fontWeightLevel,
  globalSearchOpen,
  layout,
  newTaskOpen,
  phase,
  dismissToast,
  selectedTaskId,
  selectTask,
  shortcutHelpOpen,
  startBackgroundServices,
  taskContextMenu,
  toast,
  triageOpen,
  view,
  weeklyReviewOpen,
} from "./app/store";
import { readableOnColor } from "./app/format";
import {
  BottomNav,
  focusTitlebarSearch,
  railVisible,
  ProjectContextMenuOverlay,
  Sidebar,
  StatusBar,
  TaskContextMenuOverlay,
  TaskList,
  Titlebar,
  TodayStrip,
  ViewHeader,
} from "./app/ui";
import {
  BoardView,
  MatrixView,
  TableView,
} from "./app/more_views";
import { CalendarView } from "./app/calendar";
import { BootErrorScreen, TrashView, UnlockScreen } from "./app/views";
import { SettingsView } from "./app/settings";
import { StatsView } from "./app/stats";

function Content() {
  const narrowDetail = () => windowSize().width < 760 && selectedTaskId() != null;
  return (
    <View class="flex-1 min-h-0 flex-row">
      <If when={!narrowDetail()}>
      <View class="flex-1 min-h-0 flex-col">
        <If
          when={
            view() !== "settings" &&
            view() !== "stats" &&
            view() !== "trash" &&
            view() !== "review"
          }
        >
          <ViewHeader />
          <TodayStrip />
        </If>
        <If when={view() === "settings"}>
          <SettingsView />
        </If>
        <If when={view() === "stats"}>
          <StatsView />
        </If>
        <If when={view() === "trash"}>
          <TrashView />
        </If>
        <If when={view() === "review"}>
          <ReviewCenterView />
        </If>
        <If
          when={
            view() !== "settings" &&
            view() !== "stats" &&
            view() !== "trash" &&
            view() !== "review"
          }
        >
          <If when={layout() === "list"}>
            <TaskList />
          </If>
          <If when={layout() === "table"}>
            <TableView />
          </If>
          <If when={layout() === "board"}>
            <BoardView />
          </If>
          <If when={layout() === "calendar"}>
            <CalendarView />
          </If>
          <If when={layout() === "matrix"}>
            <MatrixView />
          </If>
        </If>
      </View>
      </If>
      <If when={selectedTaskId() != null}>
        <DetailPanel />
      </If>
      <TaskContextMenuOverlay />
      <View
        class="max-w-[680px] flex-row items-center gap-[8px] rounded-[20px] bg-[var(--snackbar-background)] px-[16px] py-[10px] shadow-[0_12px_28px_rgba(17,17,20,0.18)] transition duration-150"
        role="status"
        accessibilityLiveRegion="polite"
        style={{
          position: "absolute",
          left: 16,
          bottom: railVisible() ? 16 : 88,
          zIndex: 60,
          display: toast() != null ? "flex" : "none",
        }}
      >
        <Text class="flex-1 min-w-0 text-[13px] text-[var(--snackbar-foreground)] line-clamp-1">
          {toast()?.message ?? ""}
        </Text>
        <Each of={toast()?.actions ?? []} key={(action) => action.label}>
          {(action) => (
            <View
              class="h-[28px] shrink-0 flex-row items-center rounded-full px-[10px] hover:bg-white/10 active:bg-white/15"
              role="button"
              accessibilityLabel={action().label}
              onPress={() => {
                const current = toast();
                dismissToast();
                action().onPress();
                void current;
              }}
            >
              <Text class="text-[13px] font-medium text-[var(--snackbar-action-foreground)]">
                {action().label}
              </Text>
            </View>
          )}
        </Each>
        <View
          class="h-[28px] shrink-0 flex-row items-center rounded-full px-[12px] hover:bg-white/10 active:bg-white/15"
          role="button"
          accessibilityLabel={toast()?.actionLabel}
          onPress={() => {
            const current = toast();
            dismissToast();
            current?.onAction?.();
          }}
          style={{ display: toast()?.actionLabel != null ? "flex" : "none" }}
        >
          <Text class="text-[14px] font-semibold text-[var(--snackbar-action-foreground)]">
            {toast()?.actionLabel ?? ""}
          </Text>
        </View>
        <View
          class="h-[28px] w-[28px] shrink-0 items-center justify-center rounded-full hover:bg-white/10 active:bg-white/15"
          role="button"
          accessibilityLabel="关闭提示"
          onPress={dismissToast}
        >
          <Text class="text-[15px] text-[var(--snackbar-foreground)]">×</Text>
        </View>
      </View>
    </View>
  );
}

/** 强调色 token：只在用户显式选色时覆盖，跟随主题时交回 Argus 默认（暗色档不同）。 */
function accentTokens() {
  const accent = accentColor();
  if (accent == null) return undefined;
  return { primary: accent, "on-primary": readableOnColor(accent) };
}

/** 跟随系统交回 null（继承根表面外观），浅/深色才强制子树。 */
function forcedAppearance(): "light" | "dark" | null {
  const mode = appearanceMode();
  return mode === "system" ? null : mode;
}

/** 根级基础字重（Tailwind 静态类，保证编译器可枚举）。 */
const FONT_WEIGHT_CLASSES = [
  "font-light",
  "font-normal",
  "font-medium",
  "font-semibold",
  "font-bold",
];

function App() {
  ensureBoot();
  startBackgroundServices();
  effect(() => {
    const offs = [
      keymap.bind("mod+f", () => focusTitlebarSearch()),
      keymap.bind("mod+n", () => newTaskOpen.set(true), { when: "notEditing" }),
      keymap.bind("mod+k", () => globalSearchOpen.set(true)),
      keymap.bind("mod+p", () => commandPaletteOpen.set(true)),
      keymap.bind("shift+/", () => shortcutHelpOpen.set(true), { when: "notEditing" }),
      keymap.bind(
        "mod+z",
        () => {
          const current = toast();
          if (current?.onAction != null) {
            dismissToast();
            void current.onAction();
          }
        },
        { when: "notEditing" },
      ),
      keymap.bind(
        "escape",
        () => {
          const modalOpen =
            newTaskOpen() ||
            newProjectOpen() ||
            newLabelOpen() ||
            shortcutHelpOpen() ||
            triageOpen() ||
            weeklyReviewOpen() ||
            globalSearchOpen() ||
            commandPaletteOpen();
          if (modalOpen) return;
          if (taskContextMenu() != null) {
            taskContextMenu.set(null);
            return;
          }
          if (batchMode()) {
            clearSelection();
            return;
          }
          if (selectedTaskId() != null) selectTask(null);
        },
        // 未自行处理时放行给 nsh/base 对话框等原生按键处理（Esc 关闭模态）。
        { when: "notEditing", passThrough: true },
      ),
    ];
    return () => {
      for (const off of offs) off();
    };
  });
  return (
    <ThemeScope
      class={`w-full h-full flex-1 min-h-0 flex-col bg-background/60 dark:bg-background/85 ${
        FONT_WEIGHT_CLASSES[fontWeightLevel()]
      }`}
      appearance={forcedAppearance()}
      fontScale={FONT_SIZE_SCALES[fontSizeLevel()]}
      tokens={accentTokens()}
    >
      <Titlebar />

      <If when={phase() === "booting"}>
        <View class="flex-1 items-center justify-center gap-[10px]">
          <ProgressIndicator variant="infinite" />
          <Text class="text-[12px] text-muted-foreground">正在打开 Orbit 数据库…</Text>
        </View>
      </If>

      <If when={phase() === "unlock"}>
        <UnlockScreen />
      </If>

      <If when={phase() === "error"}>
        <BootErrorScreen />
      </If>

      <If when={phase() === "ready"}>
        <View class="flex-1 min-h-0 flex-col">
          <View class="flex-1 min-h-0">
            <Scaffold
              showNavigationRail={railVisible()}
              navigationRail={<Sidebar />}
              bottomBar={<BottomNav />}
              showBottomBar={!railVisible()}
            >
              <Content />
            </Scaffold>
          </View>
          <StatusBar />
          <ProjectContextMenuOverlay />
        </View>
      </If>


      <NewTaskDialog />
      <NewProjectDialog />
      <EditProjectDialog />
      <NewLabelDialog />
      <PlanDayDialog />
      <ShortcutHelpDialog />
      <TriageDialog />
      <WeeklyReviewDialog />
      <GlobalSearchDialog />
      <CommandPaletteDialog />
    </ThemeScope>
  );
}

mount(() => (
  <Window
    id="main"
    closeOnPress={false}
    onClosePress={() => {
      // 关闭主窗收进托盘（与 GPUI/Tauri 驻留口径一致）；托盘「退出」走 Application.quit。
      try {
        Window.get("main")?.hide();
      } catch {
        // 无窗口环境
      }
    }}
  >
    <App />
  </Window>
));
