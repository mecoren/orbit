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

/** 设置页 13 分区（命令面板跳转与设置页导航共用）。 */
export const OPEN_SETTINGS_SECTIONS = [
  { key: "appearance", label: "外观", icon: "Palette" },
  { key: "data", label: "数据", icon: "Database" },
  { key: "todo", label: "待办", icon: "ListTodo" },
  { key: "calendar", label: "日历", icon: "Calendar" },
  { key: "security", label: "安全", icon: "Shield" },
  { key: "sync", label: "同步", icon: "Refresh" },
  { key: "backup", label: "备份", icon: "Archive" },
  { key: "shortcuts", label: "快捷键", icon: "Keyboard" },
  { key: "templates", label: "模板", icon: "FileText" },
  { key: "conflicts", label: "冲突记录", icon: "GitCompare" },
  { key: "notifications", label: "通知", icon: "Bell" },
  { key: "diagnostics", label: "诊断", icon: "Stethoscope" },
  { key: "about", label: "关于", icon: "Info" },
] as const;

export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    title: "全局",
    items: [
      {
        keys: GLOBAL_QUICK_ADD_SHORTCUT,
        action: "全局快速添加（唤起主窗并打开新建任务）",
      },
      { keys: "Ctrl+F", action: "聚焦标题栏搜索框" },
      { keys: "Ctrl+K", action: "全局搜索（任务 / 项目 / 评论）" },
      { keys: "Ctrl+P", action: "命令面板" },
      { keys: "Ctrl+N", action: "新建任务" },
      { keys: "Ctrl+V", action: "详情面板打开时粘贴剪贴板图片为附件" },
      { keys: "Ctrl+Z", action: "撤销上一步操作（删除 / 批量 / 顺延等，最多 30 步）" },
      { keys: "?", action: "打开本快捷键速查" },
      { keys: "Esc", action: "关闭弹层 / 菜单 / 详情面板" },
    ],
  },
  {
    title: "任务列表",
    items: [
      { keys: "Tab / Shift+Tab", action: "在控件间移动焦点" },
      { keys: "Enter / Space", action: "激活当前焦点控件" },
      { keys: "拖拽任务行", action: "手工顺序下调整任务排序（需排序为手工顺序）" },
      { keys: "j / k / ↑ / ↓", action: "在任务列表内上下移动当前高亮行（Enter / Space 打开详情）" },
      { keys: "右键任务行", action: "打开快捷菜单（标签 / 提醒 / 评论 / 优先级 / 项目 / 改期 / 复制 / 删除等）" },
      { keys: "批量 → 全选", action: "选择当前视图全部任务后批量操作" },
      { keys: "Shift+点击", action: "批量模式下按区间连续多选任务" },
    ],
  },
  {
    title: "分诊",
    items: [
      { keys: "1-9", action: "把当前未分组任务归入第 N 个活动项目" },
      { keys: "T / M", action: "排到今天 / 明天 18:00 并处理下一张" },
      { keys: "N", action: "清除当前任务日期（仍在队列）" },
      { keys: "P", action: "循环切换优先级（无 → 高 → 紧急）" },
      { keys: "S / Enter", action: "跳过当前任务" },
      { keys: "D", action: "删除当前任务（5 秒内可撤销）" },
      { keys: "Backspace", action: "撤销最近一次分诊操作（字段修正或把卡片拉回队首）" },
    ],
  },
  {
    title: "看板 / 日历 / 项目",
    items: [
      { keys: "拖拽看板卡片", action: "跨列改状态 / 优先级 / 项目 / 主标签 / 截止分桶，或手工顺序下重排" },
      { keys: "拖拽日历任务", action: "改期到目标日期（保留原时刻；零点补 18:00）" },
      { keys: "拖拽项目行", action: "上下半区重排，右移嵌套为子项，拖到「项目」标题移回顶层" },
    ],
  },
];

/** 平台支持说明（设置页卡片底部）。 */
export const SHORTCUT_PLATFORM_NOTE =
  "全局热键 Alt+Shift+O：由 nsh 原生全局快捷键注册（Windows 原生；macOS/Linux 依平台约定，Wayland 会话不支持）。";
