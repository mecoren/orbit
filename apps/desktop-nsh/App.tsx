// Orbit 的 NSH 桌面壳入口：标题栏 + 侧栏 + 列表 + 详情，全部由 nsh 原生原语 + nsh/base 组件承载。
import { effect, keymap, mount, Storage, Text, token, View, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { Scaffold, Spinner, ThemeScope } from "./app/kit";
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
  SavedFilterDeleteDialog,
  SavedFilterEditorDialog,
} from "./app/saved_filter_dialog";
import {
  appearanceMode,
  armPerfProbe,
  batchMode,
  canUndo,
  undoLast,
  clearSelection,
  commandPaletteOpen,
  detailPaneOpen,
  ensureBoot,
  newLabelOpen,
  newProjectOpen,
  FONT_SIZE_SCALES,
  fontSizeLevel,
  fontFamily,
  fontWeightLevel,
  globalSearchOpen,
  layout,
  newTaskOpen,
  phase,
  dismissToast,
  exitSyncing,
  keyMismatch,
  openSettings,
  pasteAttachment,
  quitWithSync,
  savedFilterDeleteTarget,
  savedFilterEditor,
  selectTask,
  selectedTaskId,
  showToast,
  shortcutHelpOpen,
  startBackgroundServices,
  taskContextMenu,
  themeTokens,
  toast,
  trayAvailable,
  triageOpen,
  view,
  weeklyReviewOpen,
} from "./app/store";
import {
  closeProjectContextMenu,
  focusTitlebarSearch,
  railVisible,
  ProjectContextMenuOverlay,
  Sidebar,
  QuickAddBar,
  TaskContextMenuOverlay,
  TaskList,
  Titlebar,
  TodayStrip,
  ViewHeader,
} from "./app/ui";
import { shortLayout } from "./app/layout";
import {
  BoardView,
  MatrixView,
  TableView,
} from "./app/more_views";
import { CalendarView } from "./app/calendar";
import { BootErrorScreen, TrashView, UnlockScreen } from "./app/views";
import { SettingsView } from "./app/settings";
import { AboutView } from "./app/about_view";
import { StatsView } from "./app/stats";

function Content() {
  const narrowDetail = () => windowSize().width < 760 && detailPaneOpen();
  return (
    <View class="flex-1 min-h-0 flex-row">
      <If when={!narrowDetail()}>
      <View
        class="flex-1 min-w-0 min-h-0 flex-col mr-[4px] mb-[4px] rounded-[8px] border border-border bg-card overflow-hidden"
        style={{
          // GPUI `motion::paper_shadow`（elev 档）：暗色 18% 外阴影 + 6% 内高光；
          // 亮色 6% 外阴影 + 10% 内描边。
          boxShadow:
            token("background").toLowerCase() === "#0e0e10"
              ? "0 4px 32px rgba(0,0,0,0.18), inset 0 0 0.5px rgba(255,255,255,0.06)"
              : "0 4px 32px rgba(0,0,0,0.06), inset 0 0 0.5px rgba(0,0,0,0.10)",
        }}
      >
        <If
          when={
            view() !== "settings" &&
            view() !== "stats" &&
            view() !== "trash" &&
            view() !== "review" &&
            view() !== "about"
          }
        >
          <ViewHeader />
          <If when={!shortLayout(windowSize().height)}>
            <TodayStrip />
          </If>
        </If>
        <If when={view() === "settings"}>
          <SettingsView />
        </If>
        <If when={view() === "about"}>
          <AboutView />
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
            view() !== "review" &&
            view() !== "about"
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
          {/* 极短窗（高 <420pt）让位给列表可视行；页头「+」仍可打开完整新建任务弹层。 */}
          <If when={!shortLayout(windowSize().height)}>
            <QuickAddBar />
          </If>
        </If>
      </View>
      </If>
      <If when={detailPaneOpen()}>
        <DetailPanel />
      </If>
      <TaskContextMenuOverlay />
      <View
        class="max-w-[680px] flex-row items-center gap-[8px] rounded-[20px] bg-[var(--snackbar-background)] px-[16px] py-[10px] shadow-[0_12px_28px_rgba(17,17,20,0.18)] transition duration-150 motion-reduce:transition-none"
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

/** 后台/手动同步命中 key_mismatch 时只自动引导一次到同步恢复分区（用户手动离开后不反复拉回）。 */
let keyMismatchRouted = false;

function App() {
  ensureBoot();
  startBackgroundServices();
  effect(() => {
    if (phase() === "ready") armPerfProbe();
  });
  effect(() => {
    if (!keyMismatch()) {
      keyMismatchRouted = false;
      return;
    }
    if (!keyMismatchRouted && phase() === "ready") {
      keyMismatchRouted = true;
      openSettings("sync");
    }
  });
  effect(() => {
    /** 任一应用级模态已打开时不再叠加第二个模态；Esc 交给原生弹层逐层收起。 */
    const modalOpen = () =>
      newTaskOpen() ||
      newProjectOpen() ||
      newLabelOpen() ||
      shortcutHelpOpen() ||
      triageOpen() ||
      weeklyReviewOpen() ||
      globalSearchOpen() ||
      commandPaletteOpen();
    const offs = [
      keymap.bind("mod+f", () => focusTitlebarSearch()),
      keymap.bind("mod+n", () => {
        if (!modalOpen()) newTaskOpen.set(true);
      }, { when: "notEditing" }),
      keymap.bind("mod+k", () => {
        if (!modalOpen()) globalSearchOpen.set(true);
      }),
      keymap.bind("mod+p", () => {
        if (!modalOpen()) commandPaletteOpen.set(true);
      }),
      keymap.bind(
        "mod+v",
        () => {
          const taskId = selectedTaskId();
          if (taskId == null || !detailPaneOpen()) return;
          if (modalOpen()) return;
          void pasteAttachment(taskId);
        },
        { when: "notEditing" },
      ),
      keymap.bind(
        "shift+/",
        () => {
          if (!modalOpen()) shortcutHelpOpen.set(true);
        },
        { when: "notEditing" },
      ),
      keymap.bind(
        "mod+z",
        () => {
          if (modalOpen()) return;
          if (canUndo()) {
            void undoLast();
            return;
          }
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
          if (modalOpen()) return;
          if (taskContextMenu() != null) {
            taskContextMenu.set(null);
            return;
          }
          closeProjectContextMenu();
          if (batchMode()) {
            clearSelection();
            return;
          }
          if (detailPaneOpen()) selectTask(null);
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
      class={`relative w-full h-full flex-1 min-h-0 flex-col bg-background ${
        FONT_WEIGHT_CLASSES[fontWeightLevel()]
      }`}
      appearance={forcedAppearance()}
      fontScale={FONT_SIZE_SCALES[fontSizeLevel()]}
      fontFamily={fontFamily()}
      tokens={themeTokens()}
    >
      <Titlebar />

      <If when={phase() === "booting"}>
        <View class="flex-1 items-center justify-center gap-[10px]">
          <Spinner size={24} />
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
            >
              <Content />
            </Scaffold>
          </View>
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
      <If when={savedFilterEditor() != null}>
        <SavedFilterEditorDialog />
      </If>
      <If when={savedFilterDeleteTarget() != null}>
        <SavedFilterDeleteDialog />
      </If>
      <If when={exitSyncing()}>
        <View
          testID="exit-sync-mask"
          class="absolute inset-0 z-[60] items-center justify-center bg-background/70"
        >
          <View class="flex-col items-center gap-[10px] rounded-[20px] border border-border bg-card px-[24px] py-[20px] shadow-[0_18px_40px_rgba(17,17,20,0.12)]">
            <Spinner size={24} />
            <Text class="text-[13px] text-foreground">正在同步云端数据…</Text>
          </View>
        </View>
      </If>
    </ThemeScope>
  );
}

mount(() => (
  <Window
    id="main"
    closeOnPress={false}
    onClosePress={() => {
      // 关闭主窗收进托盘（与 GPUI/Tauri 驻留口径一致）；托盘不可用时退出应用，
      // 避免窗口隐藏后既看不到界面也没有托盘图标可唤回。
      if (!trayAvailable()) {
        void quitWithSync();
        return;
      }
      try {
        Window.get("main")?.hide();
      } catch {
        // 无窗口环境
      }
      void Storage.getItem("orbit_tray_hint_shown").then((shown) => {
        if (shown === "1") return;
        void Storage.setItem("orbit_tray_hint_shown", "1");
        showToast("已收进系统托盘；可从托盘菜单显示 Orbit 或退出");
      });
    }}
  >
    <App />
  </Window>
));
