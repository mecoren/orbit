// 纯 nsh 组件层：全部由 nsh 原生 View/Text/Scroll/Canvas + nsh/base 无样式行为原语组成。
// 几何与材质取 GPUI（Argus 基线）：标题栏 48 / 侧栏 184|48 / 动作行 32 / 行 30 /
// 控件 32（菜单行 30、圆角 4/6/8）。不引入任何第三方 UI 库。
import {
  Canvas,
  context,
  effect,
  linkedSignal,
  Path2D,
  Overlay,
  reduceMotion,
  Scroll,
  setColorScheme,
  setFontScale,
  setTheme,
  signal,
  Text,
  token,
  untracked,
  View,
  windowSize,
} from "nsh";
import {
  Button as BaseButton,
  Checkbox as BaseCheckbox,
  Input,
  Menu,
  MenuItem,
  MenuSeparator,
  Dialog as BaseDialog,
  Progress,
  Submenu,
  Switch as BaseSwitch,
  Tab as BaseTab,
  Tabs,
} from "nsh/base";
import { ICON_PATHS } from "./icons";
import { appReduceMotion } from "./store";
import { ORBIT_THEME } from "./theme";

type Children = any;

function cn(...parts: (string | false | null | undefined)[]): string {
  return parts.filter((part) => part != null && part !== "").join(" ");
}

/** 语义字阶（GPUI/Arke：正文 14、元信息 11/12、分区与标题 15、Hero 20、页标题 24）。 */
const TEXT_TYPES: Record<string, string> = {
  main: "text-[15px]",
  paragraph: "text-[14px] leading-[22px]",
  body1: "text-[14px]",
  body2: "text-[12px]",
  button: "text-[14px] font-medium",
  footnote1: "text-[12px]",
  footnote2: "text-[11px]",
  headline1: "text-[20px] font-semibold",
  headline2: "text-[20px] font-semibold",
  subtitle: "text-[15px]",
  title1: "text-[24px] font-semibold",
  title2: "text-[20px] font-semibold",
  title3: "text-[15px] font-semibold",
  title4: "text-[15px] font-semibold",
};

/** 文本：替代旧组件的语义字阶；颜色只取主题 token。 */
export function UiText(props: {
  textType?: string;
  tone?: "primary" | "secondary" | "muted";
  class?: string;
  children?: Children;
}) {
  return (
    <Text
      class={cn(
        TEXT_TYPES[props.textType ?? "body1"],
        props.tone === "muted" || props.tone === "secondary"
          ? "text-muted-foreground"
          : "text-foreground",
        props.class,
      )}
    >
      {props.children}
    </Text>
  );
}

const ICON_SIZES: Record<string, number> = { xs: 12, sm: 14, md: 16, lg: 18, xl: 32 };
// 路径解析走缓存：绘制每帧复用同一个 Path2D（图标名有界，29 条）。
const ICON_PATH_CACHE = new Map<string, Path2D>();

/** 线性图标：Path2D 描边 + Canvas 原生绘制，尺寸按 GPUI 图标刻度。 */
export function Icon(props: {
  name: string;
  size?: "xs" | "sm" | "md" | "lg" | "xl";
  color?: string;
  class?: string;
}) {
  return (
    <Canvas
      class={cn("shrink-0", props.class)}
      style={{
        width: ICON_SIZES[props.size ?? "md"] ?? 16,
        height: ICON_SIZES[props.size ?? "md"] ?? 16,
        pointerEvents: "none",
      }}
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      draw={(cx) => {
        // 绘制像 effect 一样追踪读取的信号：在 draw 内读 props，色/名/尺寸变化会重绘。
        const px = ICON_SIZES[props.size ?? "md"] ?? 16;
        const color = props.color ?? token("muted-foreground");
        const path = ICON_PATHS[props.name] ?? ICON_PATHS.Info;
        const scale = px / 24;
        cx.setTransform(scale, 0, 0, scale, 0, 0);
        cx.strokeStyle = color;
        cx.lineWidth = path === ICON_PATHS.More ? 3 : 2;
        cx.lineCap = "round";
        cx.lineJoin = "round";
        let shape = ICON_PATH_CACHE.get(path);
        if (shape == null) {
          shape = new Path2D(path);
          ICON_PATH_CACHE.set(path, shape);
        }
        cx.stroke(shape);
      }}
    />
  );
}

const BUTTON_SIZE: Record<string, string> = {
  xs: "h-[24px] px-[8px] text-[12px]",
  sm: "h-[26px] px-[12px] text-[14px]",
  row: "h-[28px] px-[16px] text-[14px]",
  md: "h-[32px] px-[16px] text-[14px]",
  lg: "h-[36px] px-[20px] text-[14px]",
};

const BUTTON_VARIANT: Record<string, string> = {
  // 主操作 = 主蓝实心 8 圆角钮（GPUI `ButtonKind::Primary`）。
  primary:
    "bg-primary text-primary-foreground hover:opacity-90 active:opacity-80 disabled:opacity-50",
  // 次要操作 = 控件面 1px 细线 + ink 字。
  default:
    "bg-[var(--button-default)] text-foreground border border-border hover:bg-muted active:bg-[var(--preference-active)] disabled:opacity-50",
  secondary:
    "bg-[var(--button-default)] text-foreground border border-border hover:bg-muted active:bg-[var(--preference-active)] disabled:opacity-50",
  // 破坏性：控件面红字（不铺红底）。
  destructive:
    "bg-[var(--button-destructive)] text-destructive border border-border hover:bg-muted active:bg-[var(--preference-active)] disabled:opacity-50",
  // 破坏性幽灵：透明底红字（回收站行内/批量条，GPUI `DangerGhost`）。
  "danger-ghost":
    "bg-transparent text-destructive hover:bg-destructive/10 active:bg-destructive/15 disabled:opacity-50",
  ghost: "bg-transparent text-foreground hover:bg-muted active:bg-accent disabled:opacity-50",
};

/** 按钮（GPUI `widgets::button`）：32 高、px 16、圆角 8、14px MEDIUM；行为由 nsh/base Button 承担。 */
export function Button(props: {
  variant?: "primary" | "default" | "secondary" | "destructive" | "danger-ghost" | "ghost";
  size?: "xs" | "sm" | "row" | "md" | "lg";
  disabled?: boolean;
  busy?: boolean;
  selected?: boolean;
  accessibilityLabel?: string;
  class?: string;
  children?: Children;
  onPress?: () => void;
}) {
  return (
    <BaseButton
      disabled={props.disabled}
      busy={props.busy}
      selected={props.selected}
      accessibilityLabel={props.accessibilityLabel}
      onPress={props.onPress}
      class={cn(
        "flex-row items-center justify-center gap-[8px] rounded-[8px] font-medium transition duration-150 ease-out focus-visible:ring-2 focus-visible:ring-primary/50 motion-reduce:transition-none",
        appReduceMotion() && "transition-none",
        BUTTON_SIZE[props.size ?? "md"],
        BUTTON_VARIANT[props.variant ?? "default"],
        props.selected && "ring-2 ring-primary/60",
        props.class,
      )}
    >
      {props.children}
    </BaseButton>
  );
}

const ICON_BUTTON_BOX: Record<string, string> = {
  xs: "w-[24px] h-[24px]",
  sm: "w-[28px] h-[28px]",
  md: "w-[32px] h-[32px]",
  lg: "w-[36px] h-[36px]",
};

const ICON_BUTTON_GLYPH: Record<string, "xs" | "sm" | "md" | "lg"> = {
  xs: "xs",
  sm: "sm",
  md: "sm",
  lg: "md",
};

/** 图标钮：GPUI 方形命中区、r4、悬停灰底；必须有可读 label。 */
export function IconButton(props: {
  icon: string;
  size?: "xs" | "sm" | "md" | "lg";
  disabled?: boolean;
  selected?: boolean;
  glass?: boolean;
  accessibilityLabel?: string;
  class?: string;
  onPress?: () => void;
}) {
  return (
    <BaseButton
      disabled={props.disabled}
      selected={props.selected}
      accessibilityLabel={props.accessibilityLabel}
      onPress={props.onPress}
      class={cn(
        // GPUI `widgets::icon_button`：透明底 + 圆角 8，hover 出浅灰面并转 ink。
        "items-center justify-center rounded-[8px] bg-transparent hover:bg-muted active:bg-accent disabled:opacity-40 transition duration-150 ease-out focus-visible:ring-2 focus-visible:ring-primary/50 motion-reduce:transition-none",
        appReduceMotion() && "transition-none",
        props.selected && "bg-accent",
        ICON_BUTTON_BOX[props.size ?? "md"],
        props.class,
      )}
    >
      <Icon
        name={props.icon}
        size={ICON_BUTTON_GLYPH[props.size ?? "md"]}
        color={props.selected ? token("primary") : token("muted-foreground")}
      />
    </BaseButton>
  );
}

/**
 * 文本字段：nsh/base Input 承担原生输入/IME/密码语义；label 同时作为可读名，
 * 页面可用 accessibilityLabel 覆盖（沿用旧调用点口径）。
 */
export function TextField(props: {
  label?: string;
  value?: string;
  placeholder?: string;
  masked?: boolean;
  disabled?: boolean;
  readonly?: boolean;
  multiline?: boolean;
  autoFocus?: boolean;
  maxLength?: number;
  size?: "inline" | "bare" | "sm" | "md";
  error?: string;
  testID?: string;
  accessibilityLabel?: string;
  class?: string;
  inputRef?: (ref: unknown) => void;
  onChange?: (e: { value: string }) => void;
  onSubmit?: (e: { value: string }) => void;
}) {
  return (
    <View class={cn("w-full flex-col gap-[4px]", props.class)}>
      <If when={props.label != null}>
        <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      </If>
      <View class="relative w-full">
        <Input
          ref={props.inputRef as never}
          value={props.value}
          masked={props.masked}
          readonly={props.readonly || props.disabled}
          multiline={props.multiline}
          autoFocus={props.autoFocus}
          maxLength={props.maxLength}
          testID={props.testID}
          accessibilityLabel={props.accessibilityLabel ?? props.label ?? props.placeholder}
          submitBehavior={props.multiline ? "newline" : "blurAndSubmit"}
          onChange={(e) => props.onChange?.({ value: e.value })}
          onSubmit={(e) => props.onSubmit?.({ value: e.text })}
          class={cn(
            "w-full border bg-input px-[10px] text-[14px] text-foreground",
            props.multiline
              ? "rounded-[8px] min-h-[92px] py-[8px]"
              : cn(
                  "rounded-[8px]",
                  props.size === "inline"
                    ? "h-[22px] px-[6px] text-[12px]"
                    : props.size === "bare"
                      ? "h-[40px] px-0 border-0 bg-transparent text-[15px]"
                      : props.size === "sm"
                        ? "h-[26px]"
                        : "h-[32px]",
                ),
            props.error ? "border-destructive focus:border-destructive" : "border-border focus:border-primary",
            props.disabled && "opacity-50",
          )}
        />
        {
          /* 原生占位符不进文本树：空值时用真实 Text 叠在输入框内，读屏与 text: 选择器都可读。 */
        }
        <If when={(props.value ?? "") === "" && props.placeholder != null}>
          <View
            class={
              props.multiline
                ? "absolute left-[10px] top-0 items-start pt-[8px]"
                : props.size === "bare" ? "absolute left-0 top-0 bottom-0 justify-center" : "absolute left-[10px] top-0 bottom-0 justify-center"
            }
            style={{ pointerEvents: "none" }}
          >
            <Text class="text-[14px] text-muted-foreground">{props.placeholder}</Text>
          </View>
        </If>
      </View>
      <If when={props.error != null && props.error !== ""}>
        <Text class="text-[12px] text-destructive">{props.error}</Text>
      </If>
    </View>
  );
}

/** 搜索框：搜索图标 + 原生输入，几何与动作行内控件一致。 */
export function SearchBar(props: {
  value?: string;
  placeholder?: string;
  shortcut?: string;
  accessibilityLabel?: string;
  inputRef?: (ref: { focus(): void } | null) => void;
  onInput?: (value: string) => void;
  onChange?: (e: { value: string }) => void;
  onSearch?: (e: { value: string }) => void;
}) {
  const filled = (props.value ?? "") !== "";
  return (
    <View
      class={cn(
        "h-[32px] w-full flex-row items-center gap-[8px] rounded-[8px] border px-[10px] focus-within:border-primary",
        filled ? "border-primary bg-accent" : "border-border bg-input",
      )}
    >
      <Icon name="Search" size="sm" color={filled ? token("primary") : token("muted-foreground")} />
      <View class="relative flex-1 min-w-0">
        <Input
          ref={props.inputRef as never}
          value={props.value}
          accessibilityLabel={props.accessibilityLabel ?? props.placeholder}
          submitBehavior="submit"
          class="w-full h-[30px] bg-transparent text-[14px] text-foreground"
          onChange={(e) => {
            props.onInput?.(e.value);
            props.onChange?.({ value: e.value });
          }}
          onSubmit={(e) => props.onSearch?.({ value: e.text })}
        />
        <If when={!filled && props.placeholder != null}>
          <View
            class="absolute left-0 top-0 bottom-0 justify-center"
            style={{ pointerEvents: "none" }}
          >
            <Text class="text-[14px] text-muted-foreground">{props.placeholder}</Text>
          </View>
        </If>
      </View>
      <If when={!filled && props.shortcut != null}>
        <View class="h-[20px] px-[6px] shrink-0 items-center justify-center rounded-[4px] border border-border bg-card">
          <Text class="text-[11px] text-muted-foreground">{props.shortcut}</Text>
        </View>
      </If>
      <If when={(props.value ?? "") !== ""}>
        <IconButton
          icon="Close"
          size="xs"
          accessibilityLabel="清空搜索"
          onPress={() => {
            props.onInput?.("");
            props.onChange?.({ value: "" });
          }}
        />
      </If>
    </View>
  );
}

/** 勾选框：18 方 r4，选中为主题色实底 + 白勾；行为与状态交给 nsh/base Checkbox。 */
export function Checkbox(props: {
  checked?: boolean;
  disabled?: boolean;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
  children?: Children;
  onChange?: (e: { checked: boolean }) => void;
}) {
  return (
    <BaseCheckbox
      checked={props.checked === true}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      onChange={(e) => props.onChange?.(e)}
      class={cn("flex-row items-center gap-[8px]", props.class)}
      indicatorClass={cn(
        "w-[18px] h-[18px] rounded-[4px] border-2 items-center justify-center",
        props.checked === true ? "bg-primary border-primary" : "bg-card border-border",
      )}
      indicator={
        <Icon
          name="Check"
          size="xs"
          color={props.checked === true ? token("primary-foreground") : "transparent"}
        />
      }
    >
      <If when={props.children != null}>
        <Text class="text-[15px] text-foreground">{props.children}</Text>
      </If>
    </BaseCheckbox>
  );
}

/** 开关：36×20 轨道 + 16 拇指；行为交给 nsh/base Switch。 */
export function Toggle(props: {
  checked?: boolean;
  disabled?: boolean;
  accessibilityLabel?: string;
  onChange?: (e: { checked: boolean }) => void;
}) {
  return (
    <BaseSwitch
      checked={props.checked === true}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      onChange={(e) => props.onChange?.(e)}
      trackClass={cn(
        "w-[40px] h-[20px] rounded-full bg-muted border border-border checked:bg-primary checked:border-primary hover:border-primary/50 transition-colors duration-150 focus-visible:ring-2 focus-visible:ring-primary/50 motion-reduce:transition-none",
        appReduceMotion() && "transition-none",
      )}
      thumbClass={cn(
        "w-[12px] h-[12px] rounded-full bg-card shadow-sm translate-x-[4px] checked:translate-x-[24px] transition-transform duration-150 motion-reduce:transition-none",
        appReduceMotion() && "transition-none",
      )}
    />
  );
}

/** 设置项开关行：68 高、标题 13 + 说明 11、尾随开关。 */
export function PreferenceSwitch(props: {
  title: string;
  summary?: string;
  checked?: boolean;
  disabled?: boolean;
  onChange?: (e: { checked: boolean }) => void;
}) {
  return (
    <View class="h-[68px] w-full flex-row items-center gap-[10px] px-[16px]">
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[14px] text-foreground">{props.title}</Text>
        <If when={props.summary != null}>
          <Text class="text-[12px] text-muted-foreground">{props.summary}</Text>
        </If>
      </View>
      <Toggle
        checked={props.checked}
        disabled={props.disabled}
        accessibilityLabel={props.title}
        onChange={props.onChange}
      />
    </View>
  );
}

/** 角标（GPUI `widgets::pill`）：20 高、圆角 4、px 6、11px MEDIUM。 */
export function Badge(props: {
  text?: string;
  variant?: "default" | "primary" | "secondary" | "destructive";
  class?: string;
}) {
  const variants: Record<string, string> = {
    default: "bg-accent text-accent-foreground",
    primary: "bg-primary text-primary-foreground",
    secondary: "bg-muted text-muted-foreground",
    destructive: "bg-destructive text-destructive-foreground",
  };
  return (
    <View
      class={cn(
        "h-[20px] min-w-[20px] items-center justify-center rounded-[4px] px-[6px]",
        variants[props.variant ?? "default"],
        props.class,
      )}
    >
      <Text class="text-[11px] font-medium">{props.text ?? ""}</Text>
    </View>
  );
}

/** 内容卡（GPUI `widgets::card`）：8 圆角、白底/面板、1px 细线、无投影；`padded` 给内部 16 留白。 */
export function Card(props: { padded?: boolean; class?: string; children?: Children }) {
  return (
    <View
      class={cn(
        "w-full flex-col rounded-[8px] border border-border bg-card",
        props.padded && "p-[16px]",
        props.class,
      )}
    >
      {props.children}
    </View>
  );
}

/** 分区小标题：12px MEDIUM、muted。 */
export function SmallTitle(props: { text?: string; class?: string; children?: Children }) {
  return (
    <Text class={cn("px-[4px] text-[12px] font-medium text-muted-foreground", props.class)}>
      {props.text ?? props.children}
    </Text>
  );
}

/** 设置分区页标题（GPUI `page_title`：24px/600、行高 1.6、下距 8）。 */
export function SettingsTitle(props: { text?: string; class?: string; children?: Children }) {
  return (
    <Text
      class={cn(
        "px-[4px] pb-[8px] text-[24px] leading-[38px] font-semibold text-foreground",
        props.class,
      )}
    >
      {props.text ?? props.children}
    </Text>
  );
}

export function HorizontalDivider(props: { class?: string; inset?: number }) {
  return (
    <View
      class={cn("h-[1px] w-full bg-border", props.class)}
      style={props.inset == null ? undefined : { marginLeft: props.inset, marginRight: props.inset }}
    />
  );
}

/** 滚动区：nsh 原生 Scroll（桌面滚动条由平台绘制）。 */
export function ScrollArea(props: {
  class?: string;
  testID?: string;
  orientation?: "vertical" | "horizontal" | "both";
  style?: Record<string, unknown>;
  children?: Children;
}) {
  return (
    <Scroll
      class={cn("min-h-0", props.class)}
      testID={props.testID}
      style={props.style}
      horizontal={props.orientation === "horizontal" || props.orientation === "both"}
    >
      {props.children}
    </Scroll>
  );
}

// ── 加载指示器：HyperOS / Miuix InfiniteProgressIndicator 口径 ──────────────
// 几何与 GPUI / 移动端同源：描边 = 边长 × 8%，环半径 = (边长 − 描边) / 2，
// 点半径 = 边长 × 10%，点心轨道半径 = 环半径 − 2 × 点半径；点自 3 点方向起
// 顺时针匀速绕行，800ms 一圈。用 signal + rAF 推进相位，Canvas 在 draw 里读
// 相位即逐帧重绘；减少动效时只画首帧、不排帧。
const SPINNER_STROKE_RATIO = 0.08;
const SPINNER_DOT_RATIO = 0.1;
const SPINNER_PERIOD_MS = 800;
const SPINNER_DEFAULT_SIZE = 14;

/** 加载指示器：静止细环 + 环内绕行实心点（不定态加载一律用它，确定进度仍用 ProgressIndicator linear）。 */
export function Spinner(props: {
  size?: number;
  color?: string;
  class?: string;
  accessibilityLabel?: string;
}) {
  const phase = signal(0);
  effect(() => {
    if (appReduceMotion()) {
      phase.set(0);
      return;
    }
    let raf: number | undefined;
    let alive = true;
    const tick = (now: number) => {
      if (!alive) return;
      phase.set((now % SPINNER_PERIOD_MS) / SPINNER_PERIOD_MS);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      alive = false;
      if (raf != null) cancelAnimationFrame(raf);
    };
  });
  return (
    <Canvas
      class={cn("shrink-0", props.class)}
      style={{
        width: props.size ?? SPINNER_DEFAULT_SIZE,
        height: props.size ?? SPINNER_DEFAULT_SIZE,
        pointerEvents: "none",
      }}
      role="progressbar"
      accessibilityLabel={props.accessibilityLabel ?? "加载中"}
      draw={(cx) => {
        const side = props.size ?? SPINNER_DEFAULT_SIZE;
        const t = phase();
        const color = props.color ?? token("primary");
        const stroke = side * SPINNER_STROKE_RATIO;
        const ring = Math.max(0, (side - stroke) / 2);
        const dot = side * SPINNER_DOT_RATIO;
        const orbit = Math.max(0, ring - 2 * dot);
        const center = side / 2;
        cx.strokeStyle = color;
        cx.lineWidth = stroke;
        cx.lineCap = "round";
        cx.beginPath();
        cx.arc(center, center, ring, 0, Math.PI * 2);
        cx.stroke();
        const angle = t * Math.PI * 2;
        cx.fillStyle = color;
        cx.beginPath();
        cx.arc(
          center + orbit * Math.cos(angle),
          center + orbit * Math.sin(angle),
          dot,
          0,
          Math.PI * 2,
        );
        cx.fill();
      }}
    />
  );
}

/** 进度条：linear 取 0..1 比值；infinite / circular 统一走 HyperOS 环 + 点。 */
export function ProgressIndicator(props: {
  variant?: "linear" | "infinite" | "circular";
  value?: number;
  class?: string;
}) {
  if (props.variant === "infinite" || props.variant === "circular") {
    return <Spinner size={16} class={props.class} accessibilityLabel="正在载入" />;
  }
  return (
    <View class={cn("w-full", props.class)}>
      <Progress
        value={Math.max(0, Math.min(1, props.value ?? 0)) * 100}
        accessibilityLabel="进度"
        trackClass="h-[4px] w-full overflow-hidden rounded-full bg-muted"
        indicatorClass="h-full rounded-full bg-primary"
      />
    </View>
  );
}

// ── 对话框 ────────────────────────────────────────────────────────────────

/** 模态对话框：nsh/base Dialog 提供模态层/返回键，卡面自绘 8 圆角。 */
export function Dialog(props: {
  open?: boolean;
  testID?: string;
  title?: string;
  summary?: string;
  cancelText?: string;
  confirmText?: string;
  confirmDisabled?: boolean;
  destructive?: boolean;
  children?: Children;
  onOpenChange?: (e: { open: boolean }) => void;
  onCancel?: () => void;
  onConfirm?: () => void;
}) {
  const close = () => {
    props.onOpenChange?.({ open: false });
    props.onCancel?.();
  };
  return (
    <BaseDialog
      open={props.open}
      animation={appReduceMotion() ? "none" : "fade"}
      role={props.destructive ? "alertdialog" : "dialog"}
      accessibilityLabel={props.title}
      accessibilityDescription={props.summary}
      class="items-center justify-center p-[24px]"
      onOpenChange={(e) => props.onOpenChange?.({ open: e.open })}
      onCancel={() => props.onCancel?.()}
    >
      <View testID={props.testID} class="w-[420px] max-w-full flex-col rounded-[12px] border border-border bg-card px-[24px] py-[20px] shadow-[0_18px_40px_rgba(17,17,20,0.12)]">
        <If when={props.title != null}>
          <Text class="text-[20px] font-semibold text-foreground">{props.title}</Text>
        </If>
        <If when={props.summary != null}>
          <Text class="mt-[6px] text-[15px] text-muted-foreground">{props.summary}</Text>
        </If>
        <If when={props.children != null}>
          <View class="mt-[12px] w-full flex-col gap-[10px]">{props.children}</View>
        </If>
        <View class="mt-[16px] w-full flex-row items-center justify-end gap-[8px]">
          <Button size="sm" class="min-w-[72px]" onPress={close}>
            {props.cancelText ?? "取消"}
          </Button>
          <If when={props.confirmText != null}>
            <Button
              size="sm"
              variant={props.destructive ? "destructive" : "primary"}
              disabled={props.confirmDisabled === true}
              class="min-w-[72px]"
              onPress={() => props.onConfirm?.()}
            >
              {props.confirmText ?? "确定"}
            </Button>
          </If>
        </View>
      </View>
    </BaseDialog>
  );
}

// ── 菜单 ──────────────────────────────────────────────────────────────────

const MENU_POPUP =
  "min-w-[160px] max-w-[420px] max-h-[420px] flex-col overflow-hidden rounded-[8px] border p-[4px] transition duration-150 ease-out motion-reduce:transition-none";

/** 下拉菜单：nsh/base Menu（定位/点外关闭/键盘导航全原生）。 */
export function DropdownMenu(props: {
  trigger: Children;
  placement?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  class?: string;
  children?: Children;
}) {
  return (
    <Menu
      presentation="popover"
      placement={props.placement ?? "bottom"}
      align={props.align ?? "start"}
      offset={4}
      trigger={props.trigger}
      popupClass={cn(MENU_POPUP, appReduceMotion() && "transition-none")}
      popupStyle={{
        backgroundColor: token("menu-background"),
        borderColor: token("menu-border"),
        // 高缩放/短窗口下菜单不越出屏幕：库内滚动视图接管溢出条目。
        maxHeight: Math.max(140, Math.min(420, Math.floor(windowSize().height - 120))),
      }}
      popupStartingClass="opacity-0 translate-y-[4px] scale-[0.98]"
      popupEndingClass="opacity-0 scale-[0.98]"
    >
      {props.children}
    </Menu>
  );
}

/** 菜单项：30 高 r4；可勾选项左侧固定 16 勾位。 */
export function DropdownMenuItem(props: {
  checked?: boolean | null;
  disabled?: boolean;
  destructive?: boolean;
  icon?: string;
  /** 行尾次要提示（快捷日期时刻/星期，右对齐弱化色）。 */
  hint?: string;
  class?: string;
  children?: Children;
  /** 多选连选时保持菜单展开（如状态筛选、标签勾选）。 */
  closeOnSelect?: boolean;
  /** 单选组用 menuitemradio（读屏按单选播报）。 */
  role?: "menuitem" | "menuitemradio" | "menuitemcheckbox" | null;
  onSelect?: () => void;
}) {
  return (
    <MenuItem
      checked={props.checked === undefined || props.checked === null ? null : props.checked}
      disabled={props.disabled}
      destructive={props.destructive}
      role={props.role}
      closeOnSelect={props.closeOnSelect}
      onSelect={props.onSelect}
      indicatorClass="w-[16px] items-center justify-center opacity-0 checked:opacity-100"
      indicator={
        props.checked !== undefined && props.checked !== null ? (
          <Icon name="Check" size="md" color={token("ink")} />
        ) : undefined
      }
      class={cn(
        "h-[30px] w-full flex-row items-center gap-[8px] rounded-[4px] px-[8px] text-[14px]",
        props.destructive ? "text-destructive" : "text-foreground",
        "hover:bg-accent focus:bg-accent active:bg-accent",
        props.disabled && "opacity-40",
        props.class,
      )}
    >
      <If when={props.icon != null}>
        <Icon name={props.icon!} size="md" color={props.destructive ? token("destructive") : token("titanium")} />
      </If>
      <Text class={cn("flex-1 min-w-0 text-[14px]", props.destructive ? "text-destructive" : "text-foreground")}>
        {props.children}
      </Text>
      <If when={props.hint != null}>
        <Text class="shrink-0 text-[12px] text-muted-foreground">{props.hint}</Text>
      </If>
    </MenuItem>
  );
}

export function DropdownMenuSeparator() {
  return <MenuSeparator class="my-[2px] h-[1px] w-full bg-border" />;
}

/** 子菜单触发行：与菜单项同几何，行尾 chevron。 */
export function DropdownMenuSubTrigger(props: {
  icon?: string;
  children?: Children;
}) {
  return (
    <View
      class="h-[30px] w-full flex-row items-center gap-[8px] rounded-[4px] px-[8px] hover:bg-accent focus:bg-accent"
      accessible
      role="menuitem"
    >
      <If when={props.icon != null}>
        <Icon name={props.icon!} size="md" color={token("titanium")} />
      </If>
      <If when={props.icon == null}>
        <View class="w-[16px]" />
      </If>
      <Text class="flex-1 min-w-0 text-[14px] text-foreground">{props.children}</Text>
      <Icon name="ChevronRight" size="xs" />
    </View>
  );
}

export function DropdownMenuSub(props: { children?: Children; trigger: Children }) {
  return <Submenu trigger={props.trigger}>{props.children}</Submenu>;
}

// ── 底部导航 ──────────────────────────────────────────────────────────────

/** <840 的底部导航：浮起玻璃胶囊（54 高、左右 16 留白），role=tab（无头断言依赖）。 */
export function NavigationBar(props: { displayMode?: string; children?: Children }) {
  return (
    <View
      class="mx-[16px] mb-[12px] h-[54px] shrink-0 flex-row items-stretch rounded-full border border-border bg-card shadow-[0_8px_18px_rgba(17,17,20,0.05)]"
    >
      {props.children}
    </View>
  );
}

export function NavigationBarItem(props: {
  label: string;
  icon: string;
  selected?: boolean;
  badge?: Children;
  onPress?: () => void;
}) {
  const selected = () => props.selected === true;
  return (
    <View
      class={cn(
        "mx-[4px] my-[5px] flex-1 flex-col items-center justify-center gap-[1px] rounded-full active:bg-muted focus-visible:ring-2 focus-visible:ring-primary/50",
        selected() ? "bg-primary" : "",
      )}
      role="tab"
      accessibilityLabel={props.label}
      accessibilityState={{ selected: selected() }}
      onPress={props.onPress}
    >
      <View class="relative items-center justify-center">
        <Icon
          name={props.icon}
          size="md"
          color={selected() ? token("primary-foreground") : token("titanium")}
        />
        <If when={props.badge != null}>
          <View class="absolute -right-[10px] -top-[6px]">{props.badge}</View>
        </If>
      </View>
      <Text class={cn("text-[12px]", selected() ? "text-primary-foreground font-semibold" : "text-muted-foreground")}>
        {props.label}
      </Text>
    </View>
  );
}

// ── 轻提示 ────────────────────────────────────────────────────────────────

// ── 分段页签 ──────────────────────────────────────────────────────────────

const TabRowContext = context<{ value: () => string; select: (value: string) => void } | null>(null);

/** 分段选择（主题三档）：nsh/base Tabs 提供单选与键盘语义。 */
export function TabRow(props: {
  value?: string;
  variant?: string;
  accessibilityLabel?: string;
  children?: Children;
  onChange?: (e: { value: string }) => void;
}) {
  return (
    <TabRowContext.Provider
      value={{
        // 读 props 的闭包（不是值拷贝）：选中态随外部信号实时变化。
        value: () => props.value ?? "",
        select: (value) => props.onChange?.({ value }),
      }}
    >
      <Tabs
        orientation="horizontal"
        accessibilityLabel={props.accessibilityLabel}
        class="h-[34px] w-full flex-row items-stretch rounded-full bg-muted p-[3px]"
      >
        {props.children}
      </Tabs>
    </TabRowContext.Provider>
  );
}

export function Tab(props: { value: string; children?: Children }) {
  const group = TabRowContext();
  const selected = () => group != null && group.value() === props.value;
  return (
    <BaseTab
      selected={selected()}
      onPress={() => group?.select(props.value)}
      class={cn(
        "h-[28px] flex-1 flex-row items-center justify-center gap-[4px] rounded-full text-[13px]",
        selected()
          ? "bg-primary text-primary-foreground font-semibold"
          : "text-muted-foreground hover:text-foreground",
      )}
    >
      <Text class={cn("text-[13px]", selected() ? "text-primary-foreground" : "text-muted-foreground")}>
        {props.children}
      </Text>
    </BaseTab>
  );
}

// ── 色板 ──────────────────────────────────────────────────────────────────

const PALETTE_ROWS = [
  ["#fecaca", "#fed7aa", "#fde68a", "#bbf7d0", "#99f6e4", "#bfdbfe", "#ddd6fe", "#fbcfe8"],
  ["#f87171", "#fb923c", "#fbbf24", "#4ade80", "#2dd4bf", "#60a5fa", "#a78bfa", "#f472b6"],
  ["#dc2626", "#ea580c", "#d97706", "#16a34a", "#0d9488", "#2563eb", "#7c3aed", "#db2777"],
  ["#7f1d1d", "#7c2d12", "#78350f", "#14532d", "#134e4a", "#1e3a8a", "#4c1d95", "#831843"],
];

/** 色板：4 行 × 8 列色点 + 当前色预览 + HEX 输入。 */
export function ColorPalette(props: {
  value?: string;
  rows?: number;
  hueColumns?: number;
  showPreview?: boolean;
  showHex?: boolean;
  accessibilityLabel?: string;
  onChange?: (e: { value: string }) => void;
}) {
  const value = () => (props.value ?? "").toLowerCase();
  // HEX 草稿：允许逐字符编辑，满 6 位才上抛；外部色值变化时同步回显。
  const hexDraft = linkedSignal(() => value().replace("#", ""));
  const rows = () => {
    const slice = PALETTE_ROWS.slice(0, props.rows ?? PALETTE_ROWS.length);
    return props.hueColumns ? slice.map((row) => row.slice(0, props.hueColumns)) : slice;
  };
  return (
    <View
      class="w-full flex-col gap-[10px]"
      accessibilityLabel={props.accessibilityLabel}
      accessible
    >
      <View class="w-full flex-col gap-[6px]">
        <Each of={rows()} key="index">
          {(row) => (
            <View class="w-full flex-row items-center justify-between gap-[6px]">
              <Each of={row()} key={(hex) => hex}>
                {(hex) => (
                  <View
                    class={cn(
                      "h-[22px] w-[22px] items-center justify-center rounded-full border transition-colors duration-150 hover:scale-105 active:scale-95 focus-visible:ring-2 focus-visible:ring-primary/50 motion-reduce:transition-none",
                      appReduceMotion() && "transition-none",
                      value() === hex() ? "border-primary" : "border-transparent",
                    )}
                    role="button"
                    accessibilityLabel={hex()}
                    accessibilityState={{ selected: value() === hex() }}
                    onPress={() => props.onChange?.({ value: hex() })}
                  >
                    <View
                      class="h-[16px] w-[16px] rounded-full border border-border"
                      style={{ backgroundColor: hex() }}
                    />
                  </View>
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
      <If when={props.showPreview === true}>
        <View class="w-full flex-row items-center gap-[8px]">
          <View
            class="h-[18px] w-[18px] rounded-full border border-border"
            style={{ backgroundColor: value() === "" ? "transparent" : value() }}
          />
          <Text class="text-[13px] text-muted-foreground">{value() === "" ? "未选择" : value()}</Text>
        </View>
      </If>
      <If when={props.showHex === true}>
        <View class="w-full flex-row items-center gap-[6px]">
          <Text class="text-[13px] text-muted-foreground">HEX: #</Text>
          <View class="w-[96px]">
            <Input
              value={hexDraft()}
              maxLength={6}
              autoCapitalize="none"
              autoCorrect={false}
              accessibilityLabel="HEX 颜色"
              class="h-[28px] w-full rounded-full border border-border bg-input px-[12px] text-[13px] text-foreground focus:border-primary focus-visible:ring-2 focus-visible:ring-primary/40"
              onChange={(e) => {
                const hex = e.value.replace(/[^0-9a-fA-F]/g, "").slice(0, 6);
                hexDraft.set(hex);
                if (hex.length === 6) props.onChange?.({ value: `#${hex.toLowerCase()}` });
              }}
            />
          </View>
        </View>
      </If>
    </View>
  );
}

// ── 主题作用域 ────────────────────────────────────────────────────────────

/**
 * 主题作用域：亮暗（setColorScheme）+ 字号（setFontScale，只缩文字不缩几何）+
 * 用户强调色（整份主题交给 setTheme，避免局部覆盖丢 token）。
 * 主题动作会写核心的外观/字号信号：effect 内用 untracked 隔离，避免重入图更新。
 */
export function ThemeScope(props: {
  class?: string;
  appearance?: "light" | "dark" | null;
  fontScale?: number;
  fontFamily?: string;
  tokens?: Record<string, string>;
  children?: Children;
}) {
  effect(() => {
    const appearance = props.appearance ?? null;
    untracked(() => setColorScheme(appearance ?? "system"));
    return () => untracked(() => setColorScheme("system"));
  });

  effect(() => {
    const scale = props.fontScale ?? 1;
    untracked(() => setFontScale(scale));
    return () => untracked(() => setFontScale("system"));
  });

  effect(() => {
    const tokens = props.tokens;
    const accent = tokens?.primary;
    if (tokens == null || accent == null) {
      untracked(() => setTheme(null));
      return () => untracked(() => setTheme(null));
    }
    const onPrimary = tokens["on-primary"] ?? "#ffffff";
    const base = ORBIT_THEME.cssVars;
    // 预设/自定义主题的表面 token 一并合并（primary/on-primary 走强调色派生规则）。
    const extra: Record<string, string> = {};
    for (const key of Object.keys(tokens)) {
      if (key === "primary" || key === "on-primary") continue;
      extra[key] = tokens[key];
    }
    const override = {
      ...extra,
      primary: accent,
      "on-primary": onPrimary,
      "primary-variant": accent,
      "on-primary-variant": onPrimary,
      "primary-foreground": onPrimary,
      "accent-foreground": accent,
      ring: accent,
      "button-primary": accent,
      "button-primary-foreground": onPrimary,
      "badge-primary": accent,
      "badge-primary-foreground": onPrimary,
      "checkbox-checked": accent,
      "checkbox-checked-foreground": onPrimary,
      "slider-active": accent,
    };
    untracked(() =>
      setTheme({
        cssVars: {
          theme: base.theme,
          light: { ...(base.light ?? {}), ...override },
          dark: { ...(base.dark ?? {}), ...override },
        },
      }),
    );
    return () => untracked(() => setTheme(null));
  });

  return (
    <View
      class={cn("w-full h-full flex-1 min-h-0 flex-col bg-background", props.class)}
      style={props.fontFamily ? ({ fontFamily: props.fontFamily } as never) : undefined}
    >
      {props.children}
    </View>
  );
}

/** 壳层布局：侧栏 + 内容 + 底栏 + 轻提示。 */
export function Scaffold(props: {
  showNavigationRail?: boolean;
  navigationRail?: Children;
  showBottomBar?: boolean;
  bottomBar?: Children;
  snackbar?: Children;
  children?: Children;
}) {
  return (
    <View class="flex-1 min-h-0 flex-row">
      <If when={props.showNavigationRail === true}>{props.navigationRail}</If>
      <View class="flex-1 min-h-0 flex-col">
        <View class="flex-1 min-h-0">{props.children}</View>
        <If when={props.showBottomBar === true}>{props.bottomBar}</If>
      </View>
      {props.snackbar}
    </View>
  );
}
