// 快捷键速查表：设置页「快捷键」分区与 `?` 帮助弹层共用同一份数据。
export interface ShortcutEntry {
  keys: string;
  action: string;
}

export interface ShortcutGroup {
  title: string;
  items: ShortcutEntry[];
}

export const GLOBAL_QUICK_ADD_SHORTCUT = "Alt+Shift+O";

export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    title: "全局",
    items: [
      {
        keys: GLOBAL_QUICK_ADD_SHORTCUT,
        action: "全局快速添加（唤起主窗并打开新建任务）",
      },
      { keys: "Ctrl+F", action: "聚焦标题栏搜索框" },
      { keys: "Ctrl+N", action: "新建任务" },
      { keys: "?", action: "打开本快捷键速查" },
      { keys: "Esc", action: "关闭弹层 / 菜单" },
    ],
  },
  {
    title: "任务列表",
    items: [
      { keys: "Tab / Shift+Tab", action: "在控件间移动焦点" },
      { keys: "Enter / Space", action: "激活当前焦点控件" },
    ],
  },
];

/** 平台支持说明（设置页卡片底部）。 */
export const SHORTCUT_PLATFORM_NOTE =
  "全局热键 Alt+Shift+O：由 nsh 原生全局快捷键注册（Windows 原生；macOS/Linux 依平台约定，Wayland 会话不支持）。";
