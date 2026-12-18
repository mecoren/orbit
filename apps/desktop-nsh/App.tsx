// Orbit 的 NSH 桌面壳入口：标题栏 + 侧栏 + 列表 + 详情，全部由 nsh 原生原语 + nsh/base 组件承载。
import { effect, keymap, mount, Text, View, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { ProgressIndicator, Scaffold, ThemeScope } from "./app/kit";
import {
  NewLabelDialog,
  NewProjectDialog,
  NewTaskDialog,
  PlanDayDialog,
  ShortcutHelpDialog,
} from "./app/dialogs";
import { DetailPanel } from "./app/detail";
import {
  accentColor,
  appearanceMode,
  ensureBoot,
  FONT_SIZE_SCALES,
  fontSizeLevel,
  fontWeightLevel,
  layout,
  newTaskOpen,
  phase,
  dismissToast,
  selectedTaskId,
  shortcutHelpOpen,
  startBackgroundServices,
  toast,
  view,
} from "./app/store";
import { readableOnColor } from "./app/format";
import {
  BottomNav,
  focusTitlebarSearch,
  railVisible,
  Sidebar,
  StatusBar,
  TaskList,
  Titlebar,
  ViewHeader,
} from "./app/ui";
import {
  BoardView,
  CalendarView,
  MatrixView,
  TableView,
} from "./app/more_views";
import { BootErrorScreen, TrashView, UnlockScreen } from "./app/views";
import { SettingsView } from "./app/settings";
import { StatsView } from "./app/stats";

function Content() {
  const narrowDetail = () => windowSize().width < 760 && selectedTaskId() != null;
  return (
    <View class="flex-1 min-h-0 flex-row">
      <If when={!narrowDetail()}>
      <View class="flex-1 min-h-0 flex-col">
        <ViewHeader />
        <If when={view() === "settings"}>
          <SettingsView />
        </If>
        <If when={view() === "stats"}>
          <StatsView />
        </If>
        <If when={view() === "trash"}>
          <TrashView />
        </If>
        <If when={view() !== "settings" && view() !== "stats" && view() !== "trash"}>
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
      <View
        class="max-w-[440px] flex-row items-center gap-[12px] rounded-[20px] bg-[#111114] px-[16px] py-[10px] shadow-[0_12px_28px_rgba(17,17,20,0.18)]"
        style={{
          position: "absolute",
          left: 16,
          bottom: 16,
          zIndex: 60,
          display: toast() != null ? "flex" : "none",
        }}
      >
        <Text class="flex-1 min-w-0 text-[12px] text-white">{toast()?.message ?? ""}</Text>
        <View
          class="h-[24px] shrink-0 flex-row items-center rounded-full px-[10px] hover:bg-white/10"
          role="button"
          accessibilityLabel={toast()?.actionLabel}
          onPress={() => {
            const current = toast();
            dismissToast();
            current?.onAction?.();
          }}
          style={{ display: toast()?.actionLabel != null ? "flex" : "none" }}
        >
          <Text class="text-[15px] font-semibold text-white">{toast()?.actionLabel ?? ""}</Text>
        </View>
        <View
          class="h-[24px] w-[24px] shrink-0 items-center justify-center rounded-full hover:bg-white/10"
          role="button"
          accessibilityLabel="关闭提示"
          onPress={dismissToast}
        >
          <Text class="text-[15px] text-white">×</Text>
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
      keymap.bind("shift+/", () => shortcutHelpOpen.set(true), { when: "notEditing" }),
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
        </View>
      </If>


      <NewTaskDialog />
      <NewProjectDialog />
      <NewLabelDialog />
      <PlanDayDialog />
      <ShortcutHelpDialog />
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
