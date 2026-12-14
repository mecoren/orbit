// Orbit 的 NSH 桌面壳入口：标题栏 + 侧栏 + 列表 + 详情，全量走 nsh-miuix。
import { mount, Text, View, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { ProgressIndicator, Scaffold, ThemeScope } from "nsh-miuix";
import { NewLabelDialog, NewProjectDialog, NewTaskDialog, PlanDayDialog } from "./app/dialogs";
import { DetailPanel } from "./app/detail";
import {
  accentColor,
  appearanceMode,
  ensureBoot,
  fontWeightLevel,
  layout,
  phase,
  selectedTaskId,
  startBackgroundServices,
  uiScale,
  view,
} from "./app/store";
import { readableOnColor } from "./app/format";
import {
  BottomNav,
  railVisible,
  Sidebar,
  StatusBar,
  TaskList,
  Titlebar,
  ToastHost,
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
    </View>
  );
}

/** 强调色 token：只在用户显式选色时覆盖，跟随主题时交回 miuix 默认（暗色档不同）。 */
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
  return (
    <ThemeScope
      class={`w-full h-full flex-1 min-h-0 flex-col bg-background ${
        FONT_WEIGHT_CLASSES[fontWeightLevel()]
      }`}
      surface
      appearance={forcedAppearance()}
      globalScale={uiScale() / 100}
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
              snackbar={<ToastHost />}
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
    </ThemeScope>
  );
}

mount(() => (
  <Window id="main">
    <App />
  </Window>
));
