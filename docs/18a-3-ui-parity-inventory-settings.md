# 18a-3 设置与独立页 UI 全量台账（GPUI 1:1 复刻输入）

> 范围：`apps/desktop-tauri/src/components/settings/` 全部 31 个文件 + `apps/desktop-tauri/src/pages/` 的 settings/about/sync-recovery/unlock 四个页面及 `pages/about/` 子目录。
> 目的：在写任何 GPUI 代码前，把「设置页有哪些分区、每个分区有哪些表单项、默认值/可选值/保存时机/存储位置/调用命令」逐项钉死，作为 1:1 复刻的验收清单。
> 方法：`ops_grep`（grep -n）定位、`ops_inspect_local_file`/`sed` 读正文；每行事实后附 `路径:行号`。不含代码实现，只含「现在是什么」。
> 图例：`⇒` 表示「保存后发生什么」；「命令名」指 `apps/desktop-tauri/src/lib/tauri.ts` 包装的 Tauri command（GPUI 侧应改为直连 orbit-core 同名 API）。

## 0. 覆盖清单与总量

### 0.1 settings 目录（31 个文件，按体量降序）

- `apps/desktop-tauri/src/components/settings/sync-section.tsx`：2,625 行，同步与备份全部分区（连接/同步密码/立即同步/历史/账本/自动备份/手动备份恢复/明文导出/CSV 导入/数据库维护）——单文件 10 个卡片，是本次复刻最大单元。
- `apps/desktop-tauri/src/components/settings/diagnostics-section.tsx`：509 行，诊断分区（本地存储/云端存储/运行时/日志）。
- `apps/desktop-tauri/src/components/settings/theme-section.tsx`：493 行，主题 + 自定义主题 + 字号/字重。
- `apps/desktop-tauri/src/components/settings/calendar-section.tsx`：415 行，节假日缓存与自动更新。
- `apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx`：406 行，冲突记录列表 + 字段差异 + 恢复/忽略/清空。
- `apps/desktop-tauri/src/components/settings/todo-section.tsx`：357 行，回收站/描述预览/持续提醒/每日摘要。
- `apps/desktop-tauri/src/components/settings/security-section.tsx`：386 行，主密码设置/修改/清除与数据库加密迁移。
- `apps/desktop-tauri/src/components/settings/templates-section.tsx`：330 行，任务模板 CRUD。
- `apps/desktop-tauri/src/components/settings/cloud-unused-attachments-dialog.tsx`：289 行，云端孤儿附件清理。
- `apps/desktop-tauri/src/components/settings/test-data-section.tsx`：288 行，DEV 示例数据生成/清除。
- `apps/desktop-tauri/src/components/settings/unused-attachments-dialog.tsx`：253 行，本地未使用附件清理。
- `apps/desktop-tauri/src/components/settings/backup-preview-body.tsx`：216 行，恢复确认内的备份预览体。
- `apps/desktop-tauri/src/components/settings/notification-history-section.tsx`：166 行，通知历史。
- `apps/desktop-tauri/src/components/settings/updater-section.tsx`：156 行，应用更新。
- `apps/desktop-tauri/src/components/settings/cloud-unused-attachments-selection.ts`：71 行，云端清理选中纯函数。
- `apps/desktop-tauri/src/components/settings/backup-preview-body.test.ts`：86 行。
- `apps/desktop-tauri/src/components/settings/general-section.tsx`：105 行，开机自启动。
- `apps/desktop-tauri/src/components/settings/cloud-unused-attachments-selection.test.ts`：109 行。
- `apps/desktop-tauri/src/components/settings/sync-conflict-section.test.ts`：68 行。
- `apps/desktop-tauri/src/components/settings/unused-attachments-selection.test.ts`：61 行。
- `apps/desktop-tauri/src/components/settings/calendar-cache-format.test.ts`：59 行。
- `apps/desktop-tauri/src/components/settings/calendar-cache-format.ts`：51 行，节假日缓存汇总/分组/日期展示纯函数。
- `apps/desktop-tauri/src/components/settings/shortcuts-section.tsx`：50 行，静态快捷键列表。
- `apps/desktop-tauri/src/components/settings/test-data-confirm.ts`：48 行，两步确认文案纯函数。
- `apps/desktop-tauri/src/components/settings/unused-attachments-selection.ts`：45 行，本地清理选中纯函数。
- `apps/desktop-tauri/src/components/settings/diagnostics-format.test.ts`：38 行。
- `apps/desktop-tauri/src/components/settings/categories.ts`：35 行，13 个分区导航项。
- `apps/desktop-tauri/src/components/settings/test-data-confirm.test.ts`：30 行。
- `apps/desktop-tauri/src/components/settings/backup-list-format.test.ts`：30 行。
- `apps/desktop-tauri/src/components/settings/diagnostics-format.ts`：27 行，字节/计数格式化。
- `apps/desktop-tauri/src/components/settings/backup-list-format.ts`：21 行，备份时间/大小格式化。
- 合计 31 个文件（任务书口述「30 个」与实际差 1，以本文清单为准）。

### 0.2 页面与 about 子目录

- `apps/desktop-tauri/src/pages/settings-page.tsx`：99 行，设置页外壳。
- `apps/desktop-tauri/src/pages/about-page.tsx`：389 行，关于页四分区。
- `apps/desktop-tauri/src/pages/sync-recovery-page.tsx`：349 行，密钥不匹配恢复页。
- `apps/desktop-tauri/src/pages/unlock-page.tsx`：62 行，主密码解锁页。
- `apps/desktop-tauri/src/pages/about/components-section.tsx`：开源组件分区（277 行）。
- `apps/desktop-tauri/src/pages/about/info-row.tsx`：9 行，只读信息行。
- `apps/desktop-tauri/src/pages/about/oss-components-model.ts`：83 行，开源组件筛选/排序纯函数。
- `apps/desktop-tauri/src/pages/about/oss-components-model.test.ts`：纯函数测试。

### 0.3 页面外的关键支撑（非 settings 目录但决定行为）

- `apps/desktop-tauri/src/lib/tauri.ts`：唯一 IPC 入口与全部命令包装（1,900+ 行）。
- `apps/desktop-tauri/src/lib/color-theme.ts`：调色板/自定义主题的 localStorage 读写。
- `apps/desktop-tauri/src/lib/design-tokens.ts`：5 个预设色板与 `deriveCustomPalette`。
- `apps/desktop-tauri/src/lib/theme.ts`：字体族/字号/字重的应用与启动恢复。
- `apps/desktop-tauri/src/router.tsx`：`/settings`、`/about`、`/sync-recovery` 路由注册。
- `apps/desktop-tauri/src/App.tsx`：启动状态机（checking/unlock/ready）与解锁页挂载点。
- `apps/desktop-tauri/src/hooks/use-mica-effect.ts`：Mica 随主题自动联动（无设置项）。
- `apps/desktop-tauri/src/components/ui/dangerous-confirm-dialog.tsx`：危险操作 5 秒冷静期弹层。
- `apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts`：快捷键数据唯一口径源。

## 1. 设置页外壳（分区导航）

### 1.1 路由与入口

- 设置页是独立路由 `/settings`，懒加载 `SettingsPage`（`apps/desktop-tauri/src/router.tsx:27`、`apps/desktop-tauri/src/router.tsx:64`）。
- 关于页 `/about` 同为顶层路由（`apps/desktop-tauri/src/router.tsx:30`、`apps/desktop-tauri/src/router.tsx:65`），入口在标题栏右上「关于」图标（`apps/desktop-tauri/src/components/layout/title-bar.tsx:114`）与命令面板系统组（`apps/desktop-tauri/src/components/layout/command-palette.tsx:39`）。
- 恢复页 `/sync-recovery`（`apps/desktop-tauri/src/router.tsx:33`、`apps/desktop-tauri/src/router.tsx:66`），由同步失败 `tag=recovery` 时导航进入（`apps/desktop-tauri/src/components/settings/sync-section.tsx:910` 附近，见 §2.6.3）。
- 解锁页不是路由，而是启动状态机分支：`BootState = "checking" | "unlock" | "ready"`（`apps/desktop-tauri/src/App.tsx:33`），`boot === "unlock"` 时整屏渲染 `UnlockPage`（`apps/desktop-tauri/src/App.tsx:187`）。
- 设置页顶栏固定高 `border-b px-6 py-4`，标题「设置」`text-lg font-semibold`（`apps/desktop-tauri/src/pages/settings-page.tsx:43-45`）。
- 页面主体是左右两栏：左导航 `w-40 shrink-0 space-y-1 overflow-y-auto border-r p-2 xl:w-48 xl:p-3`（窄窗 900–1023 收窄、宽窗恢复 12rem；`apps/desktop-tauri/src/pages/settings-page.tsx:50`）。
- 右内容 `min-w-0 flex-1 overflow-y-auto`，内部居中限宽 `mx-auto max-w-2xl p-4 xl:p-6`（`apps/desktop-tauri/src/pages/settings-page.tsx:78-79`）。
- 默认选中分区是「安全」`useState<SettingsCategoryKey>("security")`（`apps/desktop-tauri/src/pages/settings-page.tsx:31`）。
- 当前分区**不持久化**：刷新/重进设置页回到「安全」（`apps/desktop-tauri/src/pages/settings-page.tsx:31`）；GPUI 侧若要记住需新增进度项（列入差异候选 §6）。
- 分区切换是 ghost Button，选中态 `bg-accent text-accent-foreground`，未选中 `text-muted-foreground hover:bg-accent/50 hover:text-foreground`（`apps/desktop-tauri/src/pages/settings-page.tsx:56-61`）。
- 每项左侧 `size-4` Lucide 图标 + 截断标签（`apps/desktop-tauri/src/pages/settings-page.tsx:63-64`）。
- 分区顺序：通用/安全/主题/待办/日历/同步与备份/冲突记录/快捷键/任务模板/通知历史/诊断/关于与更新/测试数据(DEV)（`apps/desktop-tauri/src/components/settings/categories.ts:13-33`）。
- 「冲突记录」与「同步与备份」紧邻摆放（代码注释说明同域；`apps/desktop-tauri/src/components/settings/categories.ts:20-21`）。
- 「诊断」与「关于与更新」紧邻摆放（工程性面板；`apps/desktop-tauri/src/components/settings/categories.ts:25-27`）。
- 「测试数据」只在 `import.meta.env.DEV` 时进入导航数组（`apps/desktop-tauri/src/components/settings/categories.ts:28-32`），release 常量折叠后不渲染。
- 右侧内容按 `active` 分支渲染 12 个常驻分区 + 1 个 DEV 分区（`apps/desktop-tauri/src/pages/settings-page.tsx:80-93`）。
- 分支是**互斥渲染**（`active === X && <XSection/`），切走即卸载，分区内 query/表单状态全部重置（`apps/desktop-tauri/src/pages/settings-page.tsx:80-93`）。
- 「冲突记录」导航项带未处理冲突角标：`useQuery(["sync_conflicts","count"], syncConflictCount("unresolved"))`、`staleTime: 60_000`（`apps/desktop-tauri/src/pages/settings-page.tsx:34-38`）。
- 角标 `ml-auto rounded-full bg-destructive px-1.5 py-0.5 text-[10px]`，>99 显示 `99+`，`aria-label="{n} 条未处理冲突"`（`apps/desktop-tauri/src/pages/settings-page.tsx:65-72`）。
- 角标仅冲突项渲染，其它分区不占位（`apps/desktop-tauri/src/pages/settings-page.tsx:65` 条件 `cat.key === "conflicts"`）。

### 1.2 分区内「区块」的通用骨架

- 每个分区由若干「卡片（CardShell）」组成，卡片统一「图标 + 标题 + 说明 + 内容」，例：主题分区 `CardShell icon={Type} title="字体" desc="调整应用全局字号与字重"`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:376`）。
- 分区顶部有 `SectionHeader`：「标题 + 右侧说明」，例主题 `title="主题" desc="选择应用的显示主题与字体"`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:241`）。
- 卡片内的表单行普遍是「Label + 控件」两列网格，说明文字 `text-xs text-muted-foreground`（例 `apps/desktop-tauri/src/components/settings/sync-section.tsx:1589-1591`）。
- 底部动作行统一 `flex justify-end border-t pt-3` + 右对齐 Button（例自动备份「保存设置」`apps/desktop-tauri/src/components/settings/sync-section.tsx:1616-1621`）。
- 所有表单控件拿主题语义 token（`border-input`/`bg-background`/`text-muted-foreground`），无裸色值（例 `apps/desktop-tauri/src/components/settings/sync-section.tsx:437-455`）。

## 2. 分区三级明细（分区 → 区块 → 表单项）

### 2.1 通用（general）

- 分区只有一个区块：「开机自启动」，说明「随系统登录自动启动循迹；启动时以最小化窗口运行」（`apps/desktop-tauri/src/components/settings/general-section.tsx:74-86`）。
- 控件是 Switch，`aria-label="开机自启动开关"`（`apps/desktop-tauri/src/components/settings/general-section.tsx:87-93`）。
- 状态 `enabled: boolean | null`：`null` 表示尚未读到系统状态（灰态/禁用），初始化与开关后都动态 `import("@tauri-apps/plugin-autostart")` 再 `isEnabled()` 回读（`apps/desktop-tauri/src/components/settings/general-section.tsx:21-41`）。
- 默认值：跟随系统实际状态（无本地默认；读取失败按关闭处理，`apps/desktop-tauri/src/components/settings/general-section.tsx:32-38`）。
- 保存时机：`onCheckedChange` 立即调用 `enable()` / `disable()`，无保存按钮（`apps/desktop-tauri/src/components/settings/general-section.tsx:43-67`）。
- 写入后必须回读 `isEnabled()`；回读失败置 `null` 并 toast「已提交，但未能回读系统状态，请到系统设置确认」（`apps/desktop-tauri/src/components/settings/general-section.tsx:45-60`）。
- 成功 toast：「已开启开机自启动」/「已关闭开机自启动」；失败 toast「设置开机自启动失败」（`apps/desktop-tauri/src/components/settings/general-section.tsx:50-66`）。
- 存储位置：操作系统启动项（Windows 注册表 Run / macOS LaunchAgent / Linux XDG autostart），**不落 orbit 自己的配置或 localStorage**（`apps/desktop-tauri/src/components/settings/general-section.tsx:1-20` 头注释 + 26-41 仅调插件）。
- 调用命令：`@tauri-apps/plugin-autostart` 的 `isEnabled/enable/disable`，不经 `lib/tauri.ts`（`apps/desktop-tauri/src/components/settings/general-section.tsx:27-29`）。
- 自启动参数带 `--hidden`（`apps/desktop-tauri/src/components/settings/general-section.tsx:1-20` 文件头）。
- GPUI 对应：无 Tauri 插件，需平台实现（见 §5、§6）。

### 2.2 安全（security）

- 分区由主密码状态决定两种形态：未设置 → 「设置主密码」引导卡；已设置 → 「修改密码 / 清除主密码」动作卡（`apps/desktop-tauri/src/components/settings/security-section.tsx:191-224`）。
- 状态读取 `masterAuthHas()`；读取失败**不回落 false**（避免把「加密库」误显示成「明文库」）：保持 `null` + `statusFailed` + toast「读取主密码状态失败：…」+「重试」按钮（`apps/desktop-tauri/src/components/settings/security-section.tsx:45-65`、`apps/desktop-tauri/src/components/settings/security-section.tsx:175-188`）。
- 存储位置：`master_auth.json`（app_data_dir），v1 旧格式首次成功解锁后自动升级 v2（`crates/orbit-core/src/crypto/master_auth.rs:1-46`）。
- 密码学参数：PBKDF2-HMAC-SHA256 600,000 次迭代（`crates/orbit-core/src/crypto/master_auth.rs:33`）；DB Key 32B（`crates/orbit-core/src/crypto/master_auth.rs:256`）。
- 调用命令（Tauri：`apps/desktop-tauri/src-tauri/src/commands/crypto_cmd.rs:83-187`；注册 `apps/desktop-tauri/src-tauri/src/lib.rs:483-488`）：`masterAuthHas`(`:83`)、`masterAuthInit`(`:94`)、`masterAuthUnlock`(`:120`)、`masterAuthVerify`(`:148`)、`masterAuthChangePassword`(`:163`)、`masterAuthClear`(`:187`)。
- `masterAuthInit` 在已设置时直接报错「主密码已设置，请使用 master_auth_unlock 或 master_auth_change_password」（`apps/desktop-tauri/src-tauri/src/commands/crypto_cmd.rs:94` 附近）。
- 设置主密码（Sheet）字段：`密码`（`type=password`）、`确认密码`；规则「至少 4 位」「两次输入需一致」，不满足就地 toast（`apps/desktop-tauri/src/components/settings/security-section.tsx:67-117`、`apps/desktop-tauri/src/components/settings/security-section.tsx:226-285`）。
- 设置保存按钮文案「设置」；busy 时「处理中…」；footer 取消 + 设置（`apps/desktop-tauri/src/components/settings/security-section.tsx:226-285`）。
- 设置保存时序是**三步原子链**：`masterAuthInit(pw)` ⇒ `dbMigrateToEncrypted()` ⇒ `dbInitEncrypted()`（`apps/desktop-tauri/src/components/settings/security-section.tsx:96-110`）。
- 成功后卡面显示「主密码已设置 / 数据库已完成加密迁移，重启应用后生效」+「立即重启」按钮 `window.location.reload()`（`apps/desktop-tauri/src/components/settings/security-section.tsx:108-117`）。
- 修改密码（内联 Sheet）字段：`当前密码`、`新密码`、`确认新密码`；新密码≥4 且两次一致（`apps/desktop-tauri/src/components/settings/security-section.tsx:119-147`、`apps/desktop-tauri/src/components/settings/security-section.tsx:287-343`）。
- 修改保存：`masterAuthChangePassword(old,new)` 成功 toast「主密码已修改」（`apps/desktop-tauri/src/components/settings/security-section.tsx:137-145`）。
- 清除主密码（危险操作）确认文案：「清除后数据库将以明文存储，不再需要解锁。此操作会在本地完成迁移，建议先备份。」（`apps/desktop-tauri/src/components/settings/security-section.tsx:345-383`）。
- 清除校验：`masterAuthVerify(clearPw)`，失败 toast「当前密码不正确」；成功链 `dbMigrateToPlaintext()` ⇒ `dbInitPlaintext()` ⇒ `masterAuthClear()`，toast「已清除主密码」+ reload（`apps/desktop-tauri/src/components/settings/security-section.tsx:149-169`）。
- 清除按钮语义：destructive「确认清除」，`disabled={busy || !clearPw}`（`apps/desktop-tauri/src/components/settings/security-section.tsx:345-383`）。
- 错误退避：主密码解锁/校验**没有失败计数与锁定**（`crates/orbit-core/src/crypto/master_auth.rs:128` 只做 PBKDF2 校验；`apps/desktop-tauri/src-tauri/src/commands/crypto_cmd.rs:120` 直接透传错误）——GPUI 复刻需决定是否补齐（§6）。
- 无「忘记主密码」入口：忘记即无法解密本地库（`apps/desktop-tauri/src/components/settings/security-section.tsx` 全文件无找回路径；`apps/desktop-tauri/src/pages/unlock-page.tsx` 亦无），列入未确认点。

### 2.3 主题与外观（theme）

- 分区三个区块：色板网格（含自定义主题）、显示模式三态、字体（字号/字重）（`apps/desktop-tauri/src/components/settings/theme-section.tsx:241-420`）。
- 区块说明：`SectionHeader title="主题" desc="选择应用的显示主题与字体"`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:241`）。
- 字体区块说明：「调整应用全局字号与字重」（`apps/desktop-tauri/src/components/settings/theme-section.tsx:376`）。

**5 个预设色板（`apps/desktop-tauri/src/lib/design-tokens.ts:84-127`）**

| 顺序 | id | 显示名 | mode | accent | 预览两色 | 证据 |
|---|---|---|---|---|---|---|
| 1 | `obsidian` | 黑曜石 | dark | `oklch(0.62 0.19 264)` | accent + `oklch(0.16 0.01 264)` | `apps/desktop-tauri/src/lib/design-tokens.ts:85-92` |
| 2 | `deep-sea` | 深海 | dark | `oklch(0.62 0.16 220)` | accent + 深底 | `apps/desktop-tauri/src/lib/design-tokens.ts:93-100` |
| 3 | `twilight` | 暮光 | dark | `oklch(0.62 0.20 25)` | accent + 深底 | `apps/desktop-tauri/src/lib/design-tokens.ts:101-108` |
| 4 | `emerald-night` | 翡翠夜 | dark | `oklch(0.62 0.16 162)` | accent + 深底 | `apps/desktop-tauri/src/lib/design-tokens.ts:109-116` |
| 5 | `daylight` | 日光 | light | `oklch(0.55 0.22 264)` | accent + `oklch(0.99 0.005 264)` | `apps/desktop-tauri/src/lib/design-tokens.ts:117-127` |

- `PRESET_PALETTES` 由上述 5 条按序导出（`apps/desktop-tauri/src/lib/design-tokens.ts:130-136`）。
- 默认色板 `DEFAULT_PALETTE_ID = "obsidian"`（`apps/desktop-tauri/src/lib/design-tokens.ts:138`）。
- 色板卡是 2–3 列网格 `grid-cols-2 sm:grid-cols-3`；每卡 = 两色 swatch + 名称 + 选中态边框/勾（`apps/desktop-tauri/src/components/settings/theme-section.tsx:245-348`）。
- 「跟随系统」作为一张特殊卡（`SYSTEM_ENTRY`，swatches `["#64748B","#F1F5F9"]`），与 5 预设并列（`apps/desktop-tauri/src/components/settings/theme-section.tsx:51`、`apps/desktop-tauri/src/components/settings/theme-section.tsx:245-348`）。
- 自定义主题卡：swatches `[accent, mode === "dark" ? "#18181B" : "#FAFAFA"]`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:221-230`）。
- 自定义卡 hover 出 Pencil（编辑）/Trash2（删除）图标按钮；末尾是「添加自定义」虚线卡（`apps/desktop-tauri/src/components/settings/theme-section.tsx:245-348`）。
- 删除自定义主题**无二次确认**，点击即 `removeCustomTheme(id)`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:196-206`）——列入差异候选。
- 色板点击保存时机：`onClick` 立即生效并写 localStorage（`apps/desktop-tauri/src/components/settings/theme-section.tsx:138-158`）。
- 选中色板存储键 `color_palette`，值为预设 id / `"system"` / 当前自定义主题被选中时存 `"custom"` 还是认证 id 需以 `selectCustomTheme` 为准（`apps/desktop-tauri/src/lib/color-theme.ts:32`、`apps/desktop-tauri/src/lib/color-theme.ts:381-383`）。
- 自定义主题被选中时另写 `color_theme_current_custom_id`（`apps/desktop-tauri/src/lib/color-theme.ts:197`）。

**自定义主题存储结构（`color_theme_custom_themes`）**

- 键名 `CUSTOM_THEMES_KEY = "color_theme_custom_themes"`（`apps/desktop-tauri/src/lib/color-theme.ts:59`）。
- 值与 JSON 形状 = `CustomTheme[]`（数组）；单元素 `interface CustomTheme { id: string; name: string; accent: string; mode: "light" | "dark" }`（`apps/desktop-tauri/src/lib/color-theme.ts:51-57`）。
- 示例（按代码生成规则还原）：`[{"id":"custom-1760000000000-a1b2c","name":"海盐蓝","accent":"#0EA5E9","mode":"dark"}]`（id 规则 `custom-${Date.now()}-${random5}`，`apps/desktop-tauri/src/lib/color-theme.ts:133-148`）。
- 名称：`name.trim()` 为空时回落「自定义主题」；输入框 `maxLength={20}`（`apps/desktop-tauri/src/lib/color-theme.ts:133-148`、`apps/desktop-tauri/src/components/settings/theme-section.tsx:423-481`）。
- accent 默认 `#0EA5E9`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:109-110`）。
- mode 默认 `dark`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:163-164`）。
- 写入：`localStorage.setItem(CUSTOM_THEMES_KEY, JSON.stringify(themes))`（`apps/desktop-tauri/src/lib/color-theme.ts:112`）。
- 读取容错：`JSON.parse` 后非数组抛错，失败留痕返回 `[]`（`apps/desktop-tauri/src/lib/color-theme.ts:79-95`）。
- 损坏保护：检测到损坏时禁止新增/修改/删除，先把原始串备份到 `color_theme_custom_themes__corrupt_backup`，并 toast「自定义主题数据损坏：为避免覆盖已禁止新增/修改/删除，原始值已备份」（`apps/desktop-tauri/src/lib/color-theme.ts:62-63`、`apps/desktop-tauri/src/lib/color-theme.ts:97-113`、`apps/desktop-tauri/src/components/settings/theme-section.tsx:117-125`）。
- 损坏时写入报错文案「自定义主题数据损坏，已阻止写入（原始数据已备份，请清除站点数据后重建）」（`apps/desktop-tauri/src/lib/color-theme.ts:101-110`）。
- 删除当前自定义主题时：清 `color_theme_current_custom_id` 并把 `color_palette` 置 `"system"`（`apps/desktop-tauri/src/lib/color-theme.ts:182-192`）。
- 自定义主题的派生色板由 `deriveCustomPalette` 生成：固定深/浅基底 + accent 派生 primary/ring/sidebar（使用 `color-mix` 半透明）（`apps/desktop-tauri/src/lib/design-tokens.ts:157+`）。
- 旧键迁移：启动时若存在旧 `theme` 键且无 `color_palette`，迁移后删除旧键（`apps/desktop-tauri/src/lib/theme.ts:41-50`、`apps/desktop-tauri/src/lib/theme.ts:27`）。

**显示模式三态**

- 状态 `mode: "light" | "dark" | "system"`，默认 `system`（`apps/desktop-tauri/src/lib/color-theme.ts:35`、`apps/desktop-tauri/src/lib/color-theme.ts:240`）。
- 映射：`light → daylight`、`dark → obsidian`、`system → 跟随系统`（`apps/desktop-tauri/src/lib/color-theme.ts:39-43`）。
- UI 是 3 个 pill 按钮「亮色 / 暗色 / 跟随系统」，`h-7 px-3`，选中 `default`、未选 `outline`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:351-372`）。
- 保存时机：点击立即生效；toast「已切换亮色 / 已切换暗色 / 已跟随系统」（`apps/desktop-tauri/src/components/settings/theme-section.tsx:147-153`）。
- 存储键 `theme_mode`（`apps/desktop-tauri/src/lib/color-theme.ts:37`、`apps/desktop-tauri/src/lib/color-theme.ts:403`）。
- 切亮色会把色板写成 daylight，切暗色写成 obsidian，切跟随系统写成 `"system"`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:147-152`）。

**字号档位（5 档）**

- 档位 `FONT_SIZE_LEVELS`：小 `0.875` / 标准 `1.0` / 大 `1.125` / 特大 `1.25` / 超大 `1.375`（`apps/desktop-tauri/src/lib/theme.ts:92-98`）。
- 存储键 `font_size_level`，默认 `1`（`apps/desktop-tauri/src/lib/theme.ts:100-101`）。
- 应用方式：`document.documentElement.style.fontSize = 16 * scale + "px"`（`apps/desktop-tauri/src/lib/theme.ts:110-114`）。
- 保存时机：点击档位立即 `applyFontSizeLevel` + `localStorage.setItem(FONT_SIZE_STORAGE_KEY, String(lv))`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:208-214`）。
- 读取容错：非法值回默认 `1`（`apps/desktop-tauri/src/lib/theme.ts:119-124`）。

**字重档位（5 档）**

- 档位 `FONT_WEIGHT_LEVELS`：细 `300` / 常规 `400` / 中等 `500` / 半粗 `600` / 粗体 `700`（`apps/desktop-tauri/src/lib/theme.ts:129-135`）。
- 存储键 `font_weight_level`，默认 `1`（`apps/desktop-tauri/src/lib/theme.ts:137-138`）。
- 应用方式：CSS 变量 `--app-font-weight` + root `fontWeight`（`apps/desktop-tauri/src/lib/theme.ts:146-152`）。
- 保存时机：点击立即写 localStorage（`apps/desktop-tauri/src/components/settings/theme-section.tsx:215-218`）。

**字体族（有存储键，但没有设置项）**

- 存储键 `font_family`（`apps/desktop-tauri/src/lib/theme.ts:62`）。
- 应用：非空时 `'<family>', system-ui, -apple-system, sans-serif` 写 `--app-font-family` 与 root style；空/`null` 清除回退系统字体（`apps/desktop-tauri/src/lib/theme.ts:70-80`）。
- 启动恢复：`initFontSettingsOnStartup()` 在 React 渲染前调用（`apps/desktop-tauri/src/lib/theme.ts:172-176`、`apps/desktop-tauri/src/main.tsx:31`）。
- **设置页没有任何字体族选择控件**：全仓仅 `theme.ts` 4 处引用该键，无 `setItem(FONT_FAMILY...)` 入口——属「预留键/未接线」，列入未确认点与差异候选。

**自定义主题新增/编辑对话框**

- 弹层 `Dialog`，内容 `max-w-sm`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:423-481`）。
- 字段：主题名称 `Input maxLength={20} placeholder="例如：海盐蓝"`；基底二选一「深色 / 浅色」；强调色按钮打开 `ColorPickerDialog`（`apps/desktop-tauri/src/components/settings/theme-section.tsx:423-481`）。
- 保存按钮 `disabled={!draftName.trim()}`；底部「取消 / 保存」（`apps/desktop-tauri/src/components/settings/theme-section.tsx:423-481`）。
- 强调色选择器 `ColorPickerDialog title="选择强调色"`，初始色 `draftAccent`，确认后回写 draft（`apps/desktop-tauri/src/components/settings/theme-section.tsx:484-490`）。
- 新增成功写 `addCustomTheme(name,accent,mode)`；编辑走 `updateCustomTheme`；失败 toast 后端可读错误（`apps/desktop-tauri/src/components/settings/theme-section.tsx:160-206`）。

**Mica 口径（用户要求写「Mica 开关」，实际无开关）**

- 设置页/主题分区**没有 Mica 开关**：`theme-section.tsx` 全文无 Mica/背景材质控件（`apps/desktop-tauri/src/components/settings/theme-section.tsx:241-420`）。
- Mica 由主题自动联动：挂载时 `syncMicaWithTheme()`（读取 `<html>.dark`：亮色 `micaApply()`、暗色 `micaDisable()`），并用 `MutationObserver` 监听 class 变化实时切换（`apps/desktop-tauri/src/hooks/use-mica-effect.ts:2-44`）。
- 失败仅 `console.error`「[mica] apply_mica failed」/「[mica] disable_mica failed」（`apps/desktop-tauri/src/hooks/use-mica-effect.ts:22-40`）。
- 平台能力：`hasNativeMica = isWindows || isMac`（`apps/desktop-tauri/src/lib/platform.ts:28-29`）。
- 命令包装：`micaDiagnostics/apply_mica/disable_mica`（`apps/desktop-tauri/src/lib/tauri.ts:1952-1955`）。
- 诊断页只读展示 Mica 读数（build/透明效果/DWM 背景类型 before→after/材质应用结果），不可改（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:384-400`）。
- GPUI 复刻应实现「随主题自动生效」并保留诊断读数，**不要臆造开关**；若产品方确需开关，属新增功能而非 1:1（§6）。

### 2.4 待办（todo）

- 分区四个区块：回收站保留时间、描述悬浮预览、持续提醒默认间隔、每日摘要（`apps/desktop-tauri/src/components/settings/todo-section.tsx` 全文件）。
- 回收站档位 `CHOICES`：7 天 / 30 天 / 90 天 / 永久保留（存 `0`）（`apps/desktop-tauri/src/components/settings/todo-section.tsx:64-69`）。
- 默认 30 天（`apps/desktop-tauri/src/components/settings/todo-section.tsx:95`）。
- 读取 `useQuery(["trash","meta"], trashMeta)`（`apps/desktop-tauri/src/components/settings/todo-section.tsx:90-94`）。
- 保存时机：点击 pill 立即 mutation `trashSetRetentionDays(days)`，无保存按钮（`apps/desktop-tauri/src/components/settings/todo-section.tsx:97-108`）。
- 成功后 toast「回收站已设为永久保留」/「保留时间已设为 N 天」，并失效 `["trash"]`（`apps/desktop-tauri/src/components/settings/todo-section.tsx:100-107`）。
- 4 个 pill `flex-1`，当前档为 default、其它 outline；保存中显示「保存中…」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:130-151`）。
- 说明：「本机设置不同步；云同步时仅对已同步删除生效」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:153-156`）。
- 存储：sqlite `cfg_kv` 的 `trash_retention_days`（`crates/orbit-core/src/api/trash_api.rs:16`、`crates/orbit-core/src/api/trash_api.rs:46`）。
- 命令：`trashMeta` / `trashSetRetentionDays`（`apps/desktop-tauri/src/lib/tauri.ts:1431-1452`）。
- 描述悬浮预览：开关默认 `true`（`apps/desktop-tauri/src/components/settings/todo-section.tsx:76-77`）。
- 延迟档 `DESC_PREVIEW_DELAY_CHOICES`：300 / 500 / 800 / 1500 / 3000 ms，默认 `0.8 秒`（`apps/desktop-tauri/src/features/todo/shared/desc-preview-pref.ts:10-19`、`apps/desktop-tauri/src/components/settings/todo-section.tsx:172-203`）。
- 保存时机：Switch `onCheckedChange` 与 Select `onValueChange` 均立即写；延迟选择在关闭开关时 `disabled`（`apps/desktop-tauri/src/components/settings/todo-section.tsx:172-203`）。
- 存储：localStorage `desc_preview_enabled`（`"1"/"0"`，默认 true）、`desc_preview_delay`（毫秒字符串，默认 800，容错 0–60000）（`apps/desktop-tauri/src/features/todo/shared/constants.ts:118-120`、`apps/desktop-tauri/src/features/todo/shared/desc-preview-pref.ts:22-57`）。
- 命令：无（纯前端偏好，`apps/desktop-tauri/src/features/todo/shared/desc-preview-pref.ts:24-57`）。
- 说明：「仅对截断描述生效；本机设置不同步」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:205-207`）。
- 持续提醒默认间隔：默认 5 分钟；档位 1 / 5 / 10 / 15 / 30 / 60 分钟（`apps/desktop-tauri/src/features/todo/shared/constant-interval.ts:16-23`、`apps/desktop-tauri/src/components/settings/todo-section.tsx:223-250`）。
- 保存时机：Select 立即 `setDefaultConstantIntervalMs`；toast「持续提醒默认每 N 分钟 / 每小时」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:223-250`）。
- 存储：localStorage `todo_constant_interval_default`（`apps/desktop-tauri/src/features/todo/shared/constants.ts:122`、`apps/desktop-tauri/src/features/todo/shared/constant-interval.ts:69-85`）。
- 语义：「仅影响新建提醒的初值」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:252-255`）。
- 每日摘要：默认关闭，时间默认 08:00（`apps/desktop-tauri/src/components/settings/todo-section.tsx:264-296`、`crates/orbit-core/src/api/digest_api.rs:10-12`）。
- 保存时机：Switch 与 `SharedTimeHMSelect`（时/分下拉）任一变化立即 `digestSetPrefs(enabled,hour,minute)`；toast「已开启（每天 HH:MM）」/「已关闭」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:284-345`）。
- 存储：sqlite `cfg_kv` 的 `digest_enabled` / `digest_time`（`crates/orbit-core/src/api/digest_api.rs:58-61`）。
- 命令：`digestPrefs` / `digestSetPrefs` / `digestSummary`（`apps/desktop-tauri/src/lib/tauri.ts:1475-1482`）。
- 预览文案：`今日截止 X · 逾期 Y · 今日已完成 Z`，并注明「同日只提醒一次、迟到 >12h 跳过」（`apps/desktop-tauri/src/components/settings/todo-section.tsx:347-354`）。
- 跨端口径：回收站/摘要等为本机设置，不同步；双端各自设置（`crates/orbit-core/src/api/digest_api.rs:19`）。

### 2.5 日历（calendar）

- 分区三块：每月自动更新、缓存概览、按年缓存明细（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:190-411`）。
- 自动更新开关默认 `true`，读取 `useQuery(["holidays","meta"], holidayMeta)`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:65-72`）。
- 保存时机：Switch `onCheckedChange` 立即 `holidaySetAutoEnabled(enabled)`；toast「已开启每月自动更新」/「已关闭自动更新（仍可手动更新与按年份补写）」（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:74-85`）。
- 存储：sqlite `cfg_kv` 的 `holiday_auto_enabled`（键名见 `crates/orbit-core/src/api/digest_api.rs:19` 并列口径；写路径 `apps/desktop-tauri/src/lib/tauri.ts:1407`）。
- 立即更新按钮「立即更新」→ `holidaysUpdate()`；toast「已更新」/失败错误（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:113-124`）。
- 年份范围：`HOLIDAY_FETCH_YEAR_MIN = 2013` 到 `holidayFetchYearMax()`（当前年 +1）（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:102-111`）。
- 单年补写：年份 Select（2013..次年）+「获取该年」→ `holidayFetchYear(year)`；0 条 toast「Y 年线上无数据」，否则「Y 年数据已更新（N 条）」（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:127-143`、`apps/desktop-tauri/src/components/settings/calendar-section.tsx:252-316`）。
- 范围补写：`holidayFetchRange(start,end)` 返回 `cancelled / partial / empty / 全成功`；partial 展示「成功 N 年 / 失败 N 年 / 无数据 N 年（失败年份沿用缓存）」；取消走 `holidayCancelFetch()`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:146-182`）。
- 进度框：总年数未知显示转圈；已知画进度条；范围进行中按钮「取消」，否则「收起」（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:318-355`）。
- 进度事件：`holiday-progress`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:96-99`）。
- 自动更新卡显示：上次更新时间 / 上次尝试 / 失败原因（失败态 `text-warning`）（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:190-224`）。
- 缓存概览：`共 N 条（放假 X · 补班 Y）· 覆盖年份 …`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:226-250`）。
- 按年分组 `<details>`，默认展开最新年；「更新该年」按钮；行「休/班」徽标，色 `#4C7DF0` / `#FF7043`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:357-406`）。
- 明细来源：`useQuery(["holidays","list"], holidaysList)`（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:87-94`），本地表 `cfg_holidays`，空库回落 Rust 预置表（`apps/desktop-tauri/src/components/settings/calendar-cache-format.ts:1-5`）。
- 缓存纯函数：`summarizeHolidayCache`（total/offDays/workdays/years 倒序）、`groupHolidaysByYear`（年倒序、组内 date 升序）、`holidayMdLabel`（`YYYY-MM-DD → M月D日`，脏串原样）（`apps/desktop-tauri/src/components/settings/calendar-cache-format.ts:17-51`）。
- 保存时机：起始/结束年份 Select 只是本地状态，不发命令、不持久化（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:102-111`）。
- 说明：单年失败跳过、连续失败中止、旧缓存保留（`apps/desktop-tauri/src/components/settings/calendar-section.tsx:408-411`）。
- 命令：`holidaysMeta/holidaysList/holidaysUpdate/holidaySetAutoEnabled/holidayFetchYear/holidayFetchRange/holidayCancelFetch`（`apps/desktop-tauri/src/lib/tauri.ts:1376-1407`）。

### 2.6 同步与备份（sync，最大分区）

#### 2.6.0 分区结构与刷新

- 分区由 10 张卡片顺序组成：连接、同步密码、立即同步、同步历史、同步账本、自动备份、手动备份/恢复、明文导出、CSV 导入、数据库维护（`apps/desktop-tauri/src/components/settings/sync-section.tsx:134-161`）。
- 分区顶层挂 `version` 状态，监听 `sync-config-changed` 事件后重挂（保存/断开后表单回读、执行卡刷新配置视图）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:135-143`）。
- 分区无「保存全部」；每卡自己保存，危险动作各自确认（`apps/desktop-tauri/src/components/settings/sync-section.tsx:134-161`）。
- 命令族集中在 `apps/desktop-tauri/src/lib/tauri.ts:897-1009`（syncConfig/cloudSync）+ `apps/desktop-tauri/src/lib/tauri.ts:1028`（history）。

#### 2.6.1 连接卡（ConnectionCard）

- 字段与默认值：`engine="webdav"`、`endpoint=""`、`bucket=""`、`region=""`、`username=""`、`password=""`、`basePath="orbit"`、`interval=60`、`autoEnabled=true`、`onChange=false`、`skipTls=false`、`timeoutSecs=30`、`sessionToken=""`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:166-187`）。
- 回填：`syncConfigGet()`，`session_token` 不回显（只回 `session_token_set`）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:188-207`、`apps/desktop-tauri/src/lib/tauri.ts:878-893`）。
- 引擎选择：Select 两档「WebDAV」/「S3 兼容存储」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:294-304`）。
- WebDAV 字段：服务器地址（endpoint）；用户名；密码（占位「已保存（修改请重新输入）」）；远端路径（默认 `orbit`）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:307-354`）。
- S3 字段：Endpoint、存储桶（bucket）、Region、Access Key（username）、Secret Key（password）、会话令牌（session_token，仅 S3）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:317-349`、`apps/desktop-tauri/src/components/settings/sync-section.tsx:404-416`）。
- 定时同步：Switch 总开关 + 间隔 Select 10/30/60/120/360 分钟，默认 60（`apps/desktop-tauri/src/components/settings/sync-section.tsx:356-377`）。
- 「修改后立即同步」Switch，默认关（防抖 5s 合并连续编辑）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:379-387`、`apps/desktop-tauri/src-tauri/src/commands/sync_cmd.rs:44`）。
- 请求超时 Input（秒，5–600，默认 30）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:389-402`）。
- 「跳过 TLS 验证」Switch（自签名证书场景）+ warning 文案（`apps/desktop-tauri/src/components/settings/sync-section.tsx:418-431`）。
- 按钮：「断开」（ghost destructive）/「测试连接」（outline）/「保存」（default）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:437-456`）。
- 保存时机：**点「保存」**（唯一显式保存按钮）；保存前 `buildInput`：密码空 = 沿用已存凭据，`base_path.trim() || "orbit"`，仅 S3 带 bucket/region（`apps/desktop-tauri/src/components/settings/sync-section.tsx:210-225`、`apps/desktop-tauri/src/components/settings/sync-section.tsx:239-262`）。
- 保存成功 toast「同步配置已保存」；`http://` 时额外 warning「明文 HTTP 传输，凭据可被同网段嗅探」10 秒（`apps/desktop-tauri/src/components/settings/sync-section.tsx:239-262`）。
- 测试连接：`syncTestConnection`，成功 toast「连接成功（根目录 N 个条目）」/失败「连接失败：…」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:227-237`）。
- 断开：`syncDisconnect`，成功 toast「已断开云同步（本地数据与云端文件均未删除）」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:264-279`）。
- 断开确认 AlertDialog：标题「断开云同步？」，desc「将清除本机保存的连接配置与凭据；本地数据与云端文件均不会删除，之后可随时重新配置。」，按钮「取消 / 断开」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:459-479`）。
- 存储（双存储）：sqlite `sync_configs` 表（激活互斥、`last_synced_at` 记账）+ `sync_config.enc` 加密文件（备份命名等松耦合读取）（`apps/desktop-tauri/src-tauri/src/commands/sync_cmd.rs:1-10`）。
- 列复用：WebDAV 的 endpoint=URL、device_id 列=用户名、credential=密码；S3 直取 endpoint/bucket/region，device_id=access_key、credential=secret_key（`apps/desktop-tauri/src-tauri/src/commands/sync_cmd.rs:6-9`）。
- 命令：`syncConfigGet/syncConfigSave/syncTestConnection/syncDisconnect`（`apps/desktop-tauri/src/lib/tauri.ts:897-1009`）。
- 禁止同步 `sync_configs`：它不在同步白名单（`crates/orbit-core/src/db/sync_registry.rs` 口径；`crates/orbit-core/src/api/import_api.rs:395` 断言 `!IMPORTABLE_TABLES.contains("sync_configs")`）。

#### 2.6.2 同步密码卡（SyncPasswordCard）

- 状态 `syncCryptoStatus.has_password / is_unlocked`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:486-520`）。
- 未设置态：两个密码框（密码/确认）+「设置并解锁」；密码 <6 位 toast「同步密码至少 6 位」，两次不一致 toast（`apps/desktop-tauri/src/components/settings/sync-section.tsx:630-660`）。
- 设置命令：`syncCryptoInit(pw, true)`（`true` = 记住到钥匙串/会话缓存）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:630-660`、`apps/desktop-tauri/src/lib/tauri.ts:830-852`）。
- 已设置未解锁态：单个密码框 + 回车提交 +「解锁」`syncCryptoUnlock(pw,true)`；错误 tag `wrong_password` → toast「同步密码错误」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:664-700`）。
- 已解锁态：状态行 + 按钮「修改密码」/「锁定」；锁定 `syncCryptoLock()`，失败 toast（`apps/desktop-tauri/src/components/settings/sync-section.tsx:690-710`）。
- 导出密钥包：`syncCryptoExportBundle()` + `plugin-dialog save` 默认文件名 `orbit-crypto-bundle-YYYY-MM-DD.json`、filters json + `plugin-fs writeTextFile`；toast 提示妥善保管（`apps/desktop-tauri/src/components/settings/sync-section.tsx:712-730`）。
- 「忘记此设备的同步密码缓存」：ConfirmDialog 说明「清钥匙串缓存，当前会话仍解锁，本地/云端不受影响」→ `syncCryptoForgetSession`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:728-780`）。
- 修改密码：内联面板（旧密码/新密码≥6）→ `DangerousConfirmDialog title="修改同步密码"`，desc 说明 v2 改密会换 Key + 全量重传、请勿其他设备同步、须用新密码；confirm 后 `syncCryptoChangePassword`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:752-800`）。
- 存储：`sync_crypto_meta.json`（`crates/orbit-core/src/sync_crypto/meta_store.rs:66`）；PBKDF2 600,000（`crates/orbit-core/src/sync_crypto/service.rs:23`）；v1 200k 旧版首次解锁自动升级（`crates/orbit-core/src/sync_crypto/service.rs:27`）。
- v2 关键语义：`derive_data_key_v2` 用密码确定性派生 Data Key（同密码任何设备得到同一 Key），结构性消除「密码对但 Key 不对」（`crates/orbit-core/src/sync_crypto/service.rs:40-60`）。
- 命令：`syncCryptoStatus/Init/Unlock/Lock/ChangePassword/ExportBundle/ImportBundle/ForgetSession/MetaVersion/UpgradeV2`（`apps/desktop-tauri/src/lib/tauri.ts:830-852`）。

#### 2.6.3 立即同步卡（SyncRunCard）

- 读取 `syncConfigGet`；监听 `sync-finished` 与 `sync-progress`（仅 `origin === "manual"` 显示阶段文案：pushing/pulling/merging）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:810-900`）。
- 按钮「同步」→ `cloudSyncNow("manual")`；skipped toast「已有同步任务在进行中」；错误 tag `cancelled` → info「已取消同步」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:900-930`）。
- 错误动作分流：`syncErrorAction(tag) === "recovery"` → `navigate("/sync-recovery")`（Key 不匹配专页）；否则 `toast.error`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:900-930`）。
- 运行中按钮变「取消」→ `cloudSyncCancel()`（协作式取消，最多等一片约 5MiB；取消中显示「取消中」）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:930-947`）。
- 存储/状态：`sync_configs.last_synced_at` 是唯一回写点（`crates/orbit-core/src/cloud_sync/engine.rs:87`）。
- 命令：`cloudSyncNow/cloudSyncCancel`（`apps/desktop-tauri/src/lib/tauri.ts:897-1009`）。

#### 2.6.4 同步历史卡（SyncHistoryCard）

- `cloudSyncHistory(scope, 50)`；scope 四档：`all` 全部 / `incremental` 完整同步 / `push_only` 仅推送 / `pull_only` 先拉后推（`apps/desktop-tauri/src/components/settings/sync-section.tsx:984-1100`）。
- 行展示：状态点（success 绿 / cancelled 灰 / 失败红）+ 同步类型 + 时间 + 耗时 + 拉取/推送项数 + 冲突数 + `error_message`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1100-1143`）。
- 展开懒加载（首次展开才拉详情），`sync-finished` 后刷新（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1086`、`apps/desktop-tauri/src/components/settings/sync-section.tsx:1731`）。
- 空态文案「暂无同步记录——首次同步后此处可回看每次成败与耗时」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1086`）。
- 冲突计数说明：S28 多设备并发编辑被 LWW 裁决的记录数（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1122-1123`）。
- 命令：`cloudSyncHistory`（`apps/desktop-tauri/src/lib/tauri.ts:1028`）。

#### 2.6.5 同步账本卡（SyncLedgerCard）

- `cloudSyncGetState()` 只读（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1157-1278`）。
- 字段：`last_synced_at`、`last_pushed_clock_ms`、`last_synced_clock_ms`、`manifest_epoch`、`device_id`、`remote_tables`、`remote_tombstones`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1157-1278`）。
- 桶指纹展示 sha256 前 8 位，并说明用途（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1157-1278`）。
- 无写操作、无保存按钮（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1157-1278`）。
- 命令：`cloudSyncGetState`（`apps/desktop-tauri/src/lib/tauri.ts:897-1009`）。

#### 2.6.6 自动备份卡（AutoBackupCard）

- 读取/保存 `backupPrefsGet` / `backupPrefsSave`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1324-1621`、`apps/desktop-tauri/src/lib/tauri.ts:1208-1209`）。
- 调度类型 Select：关闭 / 每小时 / 每天 / 每周 / 每月 / 每年（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1324-1621`）。
- 时刻默认 `"03:00"`；`hourly` 显示分钟档（0–59）；`weekly` 显示星期（0=周日）；`monthly/yearly` 显示月内日（1–28）；`yearly` 另加月份（1–12）（`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:54-110`、`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:111-128`）。
- 三个开关：写入本地 `backups` 目录（默认 true）、上传云端副本（默认 true）、仅保留最新一份（默认 false）（`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:58-80`）。
- 说明：「开关同时作用于云同步前的自动备份；加密口令取自钥匙串缓存的同步密码」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1589-1591`）。
- 状态行：上次备份（从未执行）/ 下次（未调度/待调度）并注明「时刻按 UTC 计算，展示为本地时间」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1595-1612`）。
- 过点提示：`已到执行时间但尚未执行：定时备份用同步密码加密，未解锁时会静默延后——解锁后 1 分钟内自动补跑。`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1613-1616`）。
- 保存时机：点「保存设置」按钮（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1616-1621`）。
- 成功 toast「自动备份已保存，下次执行：…」/「已关闭定时自动备份」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1380-1395`）。
- 事件 `auto-backup-finished` 分支：ok / local_error / cloud_error / local_path / cloud_uploaded（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1324-1621`）。
- 存储：加密优先 `full_sync_backup_prefs.enc`，降级明文 `full_sync_backup_prefs.json`（`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:16`、`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:219-258`）。
- 校验：`schedule_type` 与 `schedule_time` / 分钟 / 星期 / 月内日 / 月份范围非法时返回 `InvalidSchedule`（`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:130-213`）。

#### 2.6.7 手动备份/恢复卡（BackupCard）

- 设备标识 `fullBackupDeviceInfo`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1636-1745`）。
- 恢复源三段：本地文件 / 本地历史 / 云端副本（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1636-1960`）。
- 第一段确认 `pendingRestore` 打开时**先解密预览**：`fullBackupPeekLocal` / `fullBackupPeekCloud`，loading/ready/error 三态；`holdPaused` 等预览落定后才起算 5 秒冷静期（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2015-2035`）。
- 第二段 `pendingRestoreFinal` 才是真正覆盖：标题「最后确认：立即覆盖恢复」，confirmLabel「确认并恢复」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2038-2053`）。
- 第一段标题「从备份恢复全部数据」，confirmLabel「确认恢复」，正文 `<BackupPreviewBody/>`，`contentClassName="sm:max-w-xl"`，`holdPaused={previewState.status === "loading"}`、`holdPendingLabel="正在解密预览…"`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2015-2035`）。
- 第一段描述：「将用备份「X」的内容**完全覆盖当前全部待办数据**…永久丢失…不可撤销…确认后还需最终确认一次才会真正恢复」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2020-2034`）。
- schema 不一致第三段：「版本不一致仍要恢复」，confirmLabel「仍要恢复」，说明「可能部分字段丢失或展示异常。建议先升级应用到最新版本；仍要继续请等待倒计时结束。」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2056-2073`）。
- 导出：按钮「备份到云端」`fullBackupExport(true)` /「导出本地备份」`fullBackupExport(false)`；success 文案含文件名，`cloud_error` 降级 warning，`local_error` error（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1745-1820`）。
- 导入：按钮「导入本地文件」→ `plugin-dialog open`，filters `extensions: ["orfullsync","waitfullsync","orsync"]`，`multiple: false`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1820-1900`）。
- 导入执行：`fullBackupImport(path, false)`；成功 toast「导入完成：成功 N 条，失败 M 条」；错误含 schema 且未忽略 → 进入 `pendingSchemaForce`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1770-1800`）。
- 本地历史：`fullBackupListLocal`；云端副本：`fullBackupListCloud`（名称/时间/大小/来源徽标）；列表头「云端」/「本地」+ 目录说明（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1961-2076`）。
- 云端恢复：`fullBackupRestoreCloud(cloud_path, false)`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1961-2076`）。
- 强制忽略版本差异：`confirmSchemaForce` → 带 `true` 再调恢复/导入（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2056-2073`）。
- 读取历史失败：toast「读取本地备份历史失败」并把列表置空（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1961-2076`）。
- 文件格式（`.orfullsync`）：v2 默认流式帧容器 magic `OFS2`（帧序号 + 帧长 + 密文，帧序号进 AAD 防重排/截断，帧明文上限 4MiB）；v1 magic `OFS1` 读侧兼容，遗留 `WFS1` 兼容（`crates/orbit-core/src/full_sync_backup/v2.rs:1-40`、`crates/orbit-core/src/full_sync_backup/container.rs:1-30`）。
- v1 文件头：36 字节 = magic(4) + salt(16) + nonce(12) + iterations(BE u32) + AES-256-GCM 密文与 tag（`crates/orbit-core/src/full_sync_backup/container.rs:3-16`）。
- 备份加密：PBKDF2 迭代数与同步链路共用常量（当前 600,000），旧 200k 包仍可读（`crates/orbit-core/src/full_sync_backup/container.rs:26-34`）。
- manifest 字段：`format_version`、`created_at`、`created_at_ts`、`app_version`、`device_id`、`device_name`、`schema_version`、`table_counts`（`crates/orbit-core/src/full_sync_backup/manifest.rs:10-30`）。
- 备份命名：`backup{yyyy-MM-dd}-{设备码}.orfullsync`，设备码空时退化 `backup{yyyy-MM-dd}.orfullsync`（`crates/orbit-core/src/full_sync_backup/backup_naming.rs:3-56`）。
- 目录：默认 `app_data_dir/backups/`，可用 `BackupPrefs.local_path` 覆盖（`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:54-60`）。

#### 2.6.8 明文导出卡（PlaintextExportCard）

- 「排除已删除数据」Switch，默认 `true`（仅有效数据 / 含墓碑行同步语义）（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2089-2140`）。
- 「导出 JSON」→ `plaintextExportJson(excludeDeleted)`；「导出 CSV」→ `plaintextExportCsv(excludeDeleted)`；两者都先 `plugin-dialog save`（defaultPath 后端 `suggested_filename`，filters JSON/CSV）再 `plugin-fs writeTextFile`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2089-2237`）。
- 成功 toast「已导出 JSON（任务 N 条）到：path」，N 取 `table_counts["todo_tasks"]`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2140-2200`）。
- 「导出 ICS」→ `icsExport()`，filters ics，title「导出日历文件」，toast「已导出 ICS 日历（任务 N 条）到：path」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2200-2237`）。
- 明文导出确认是 `AlertDialog`：标题「导出明文数据」，desc「导出内容为未加密明文，任何拿到该文件的人都能读取。请妥善保管导出文件。」按钮「取消 / 继续导出」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2100-2135`）。
- 卡面说明：「JSON 为 8 张业务表结构化全量，CSV 为任务主视图（含项目名与标签列，Excel 可直接打开），ICS…VTODO…未加密明文」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2089-2140`）。
- 命令：`plaintextExportJson/plaintextExportCsv/icsExport`（`apps/desktop-tauri/src/lib/tauri.ts:1231-1235`、`apps/desktop-tauri/src/lib/tauri.ts:1805-1818`）。

#### 2.6.9 CSV 导入卡（CsvImportCard）

- 预设 Select 默认 `orbit`，四档 `orbit / todoist / ticktick / ics`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2248-2300`）。
- 选文件：`plugin-dialog open`（filters csv/ics）→ `plugin-fs stat` 先比 `csvImportLimits().max_bytes`（超限 toast「文件过大（X MB，上限 Y MB），请拆分后分批导入」）→ `readTextFile`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2300-2360`）。
- 预览：`csvImportPreview(content, preset, 10)`；全部跳过时 warning「未识别到可导入行，请检查预设档位是否匹配文件格式」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2300-2400`）。
- 执行：可取消 job；`csvImportJobStart(content,preset)` → 每 200ms `csvImportJobStatus(job_id)` 轮询 → `csvImportJobDrop`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2400-2500`）。
- 进度：`已处理/总数 + 百分比`，`aria-live="polite"`；运行中「取消导入」→ `csvImportJobCancel(job_id)`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2400-2500`）。
- 确认：`AlertDialog`「确认导入 / 将导入 N 条任务（跳过 M 行），项目不存在会自动创建。确定继续？」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2360-2400`）。
- 结果：toast「导入完成 / 导入结束：成功 N 条，跳过 N 条，失败 N 条，已取消（已写入的行保留）」；预览表格四列 标题/项目/截止/状态（跳过原因红字）；结果 `逐行说明（N）` details 最多 20 条（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2500-2565`）。
- 完成回调 `queryClient.invalidateQueries()` 全量失效（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2565`）。
- 命令：`csvImportLimits/csvImportPreview/csvImportJobStart/csvImportJobStatus/csvImportJobCancel/csvImportJobDrop`（`apps/desktop-tauri/src/lib/tauri.ts:1274-1315`）。

#### 2.6.10 数据库维护卡（DbMaintenanceCard）

- 按钮「执行维护」→ `dbMaintenance()`；toast「数据库维护完成」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2576-2625`）。
- 结果行：「回收碎片页 · 附件清理 · 日志清理 · WAL 残留」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2576-2625`）。
- 说明：「WAL checkpoint → 附件 GC → PRAGMA optimize → VACUUM；不改数据与同步状态」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2576-2625`）。
- 该动作无二次确认（非破坏性，但会重写库文件，属可接受；列入差异候选供 GPUI 决定是否补确认）。

#### 2.6.11 云同步完整 UI 流程（首次上传/下载、冲突解决）

- 首次配置：设置 → 同步与备份 → 选引擎 → 填 endpoint/凭据/远端路径 →「测试连接」（成功「根目录 N 个条目」）→「保存」（`apps/desktop-tauri/src/components/settings/sync-section.tsx:294-456`）。
- 首次加密准备：未设置同步密码时先「设置并解锁」（≥6 位），生成 `sync_crypto_meta.json`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:630-660`、`crates/orbit-core/src/sync_crypto/meta_store.rs:66`）。
- 首次上传：点「同步」→ `cloudSyncNow("manual")`，类型为完整同步；云端空则把本机 8 张业务表全量推上去（`apps/desktop-tauri/src/components/settings/sync-section.tsx:941-943`、`apps/desktop-tauri/src/components/settings/sync-section.tsx:984-1100`）。
- 首次下载（新设备）：同样解锁同步密码 → 建连接 →「同步」→ 先拉后推/完整同步把云端数据落库；若本机 Data Key 与云端不匹配 → 错误 tag `recovery` → 跳 `/sync-recovery`（`apps/desktop-tauri/src/components/settings/sync-section.tsx:900-930`）。
- 冲突解决双通道：①自动 LWW 裁决并写入 `sync_conflict` 本地表（不随同步、不进备份），历史卡展示冲突数（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1122-1123`）；②设置 → 冲突记录逐条查看字段差异，选择「恢复为败方版本」或「忽略」（§2.7）。
- 多设备并发修改的裁决口径：同毫秒按 `tie_version`（版本号）裁决，否则按修改时间（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:1-60` 中 decision 文案）。
- 冲突恢复语义：回放败方内容作为**一次新的本端修改**参与下次同步；当前内容被覆盖且不另存副本（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx` 恢复确认文案）。
- Key 不匹配专页流程：解锁密码尝试 / 导入密钥包 / 以本机为准重置云端 / v1 升级 v2（§3.2）。
- 断开语义：只清本机连接配置与凭据，本地数据与云端文件都不动（`apps/desktop-tauri/src/components/settings/sync-section.tsx:459-479`）。

### 2.7 冲突记录（conflicts）

- 数据源：`sync_conflict` 纯本地表，**不随同步、不进备份**（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:1-30`）。
- 表名中文映射 11 张业务表；常用字段中文映射；`fmtValue`：key 以 `_at`/`_date` 结尾且值 >1e11 按本地时间、对象 JSON、>120 字符截断（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:40-120`）。
- `parsePayload(raw)`：非法 JSON / 非对象返回 `null`；损坏时显示「冲突载荷解析失败，无法比较字段差异或恢复；请保留此记录并联系支持。」，禁用展开/恢复，按钮文案「载荷损坏」（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:100-160`）。
- `diffFields`：跳过 `uuid/updated_at/version/deleted_at/is_deleted/id`，只比较两侧都存在且 `JSON.stringify` 不同的字段（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:160-200`）。
- 筛选「只看未处理」默认 `true`；queryKey `["sync_conflicts", onlyPending ? "unresolved" : "all"]`；`syncConflictList(scope,200,0)`；`staleTime: 30_000`（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:200-260`）。
- 恢复：`syncConflictRestore(id)`，toast「已恢复为败方版本；下次同步会以该版本为准」（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:160-200`）。
- 忽略：`syncConflictDismiss`；清空：`syncConflictClear(null)`，toast「已清空冲突记录（N 条）」（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:160-200`）。
- 清空确认 AlertDialog：「清空冲突记录 / 将删除全部 N 条本地冲突记录，此操作不可撤销。记录仅存于本机，不影响任务数据与云同步。」按钮「确认清空」destructive（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:330-380`）。
- 恢复确认：「恢复为败方版本 / 将把「标题」的内容回放为被覆盖的那一版，并作为一次新的本端修改参与同步。当前内容会被覆盖，且不会另存副本。」按钮「确认恢复」（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:280-330`）。
- 行元信息：表名 · `loser_side`（本端版本被他端覆盖 / 他端版本被本端保留丢弃）· `decision`（tie_version / 修改时间）· 时间 · 状态（已恢复/已忽略）（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:255-300`）。
- 字段差异三列表头：「字段 / 当前（胜方 · 本端|他端）/ 被覆盖（败方 · 本端|他端）」；无差异文案「两侧业务字段无可见差异（差异可能只存在于记录元数据）。」（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:300-360`）。
- 命令：`syncConflictList/Count/Restore/Dismiss/Clear`（`apps/desktop-tauri/src/lib/tauri.ts:1055-1070`）。

### 2.8 快捷键（shortcuts）

- **只读列表，没有录制控件、没有冲突检测、没有恢复默认**（`apps/desktop-tauri/src/components/settings/shortcuts-section.tsx:18-48`）。
- 数据结构：`ShortcutEntry { keys: string; action: string }`、`ShortcutGroup { title: string; entries: ShortcutEntry[] }`（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:13-24`）。
- 唯一口径源 `SHORTCUT_GROUPS`，三组（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:31-59`）：
  - 全局：`Ctrl+P` 命令面板、`Ctrl+K` 全局搜索、`Ctrl+Z` 撤销、`?` 帮助面板（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:33-39`）。
  - 任务列表：`j/↓`、`k/↑`、`Enter/Space`、`x`、`Esc（多选中）`、`Shift+点击勾选框`（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:42-50`）。
  - 任务详情：`Ctrl+Enter` 提交评论、`Esc` 关闭（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:53-57`）。
- 展示：kbd 样式键位徽章（mono 字体 + muted 底）（`apps/desktop-tauri/src/components/layout/shortcut-help-dialog.tsx:26`）。
- 分区说明文案：「全局命令与列表导航键位一览；任意页面按 ? 可随时呼出速查面板。」（`apps/desktop-tauri/src/components/settings/shortcuts-section.tsx:1-50`）。
- 是否可自定义：**否**；快捷键是硬编码常量表（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:1-11` 头注释：纯数据、测试锁定分组结构与键位格式）。
- 任务书要求「写清快捷键数据结构、录制控件、冲突检测、恢复默认」——后三者当前**均不存在**，是 1:1 复刻的事实，也是差距点（§6）。

### 2.9 任务模板（templates）

- 列表：`useQuery(["templates","list"], templatesList)`，`staleTime` 2min + `placeholderData`（`apps/desktop-tauri/src/components/settings/templates-section.tsx:1-60`）。
- 行展示：名称 + 摘要；右侧「编辑」按钮 + 图标删除（`apps/desktop-tauri/src/components/settings/templates-section.tsx:215-237`）。
- 删除**无二次确认**，点击即 `templateDelete(id)`，toast「模板已删除」；软删语义（`apps/desktop-tauri/src/components/settings/templates-section.tsx:160-172`、`apps/desktop-tauri/src/components/settings/templates-section.tsx:229-237`）。
- 新建/编辑对话框 `Dialog max-w-md`，标题「新建模板」/「编辑模板」（`apps/desktop-tauri/src/components/settings/templates-section.tsx:245-330`）。
- 字段：模板名称、任务标题、优先级 Select、截止偏移（天，`text + inputMode=numeric`，允许负数）、备注 Textarea、子任务 Textarea（每行一条，`min-h-24`）（`apps/desktop-tauri/src/components/settings/templates-section.tsx:245-330`）。
- 默认值：`priority "0"`，其余空串；`emptyDraft`（`apps/desktop-tauri/src/components/settings/templates-section.tsx:60-100`）。
- 保存时机：对话框「保存」按钮；名称空时禁用；payload 白名单只存有值字段；子任务按行 trim 去空（`apps/desktop-tauri/src/components/settings/templates-section.tsx:95-135`）。
- payload JSON 键：`title/notes/priority/due_offset_days/subtasks`（`apps/desktop-tauri/src/components/settings/templates-section.tsx:1-20` 头注释 + `draftToPayload`）。
- 损坏保护：`draftOf` 非法 JSON/非对象返回 null，`openEdit` 时 toast「模板内容已损坏，为避免用空白内容覆盖原模板，已禁止编辑；请删除后重建」（`apps/desktop-tauri/src/components/settings/templates-section.tsx:172-190`）。
- 摘要：`payloadSummary` →「标题「X」 · 优先级 N · 截止 +N 天 · N 条子任务 / 空白模板 /（内容损坏）」（`apps/desktop-tauri/src/components/settings/templates-section.tsx:110-135`）。
- 优先级六档：0 无 / 1 低 / 2 中 / 3 高 / 4 紧急 / 5 立即处理（`apps/desktop-tauri/src/components/settings/templates-section.tsx:100-110`）。
- 说明：「模板随云同步，设备间共享」（`apps/desktop-tauri/src/components/settings/templates-section.tsx:245-330`）。
- 空态：「还没有模板；新建一个，把常用任务骨架存下来。」（`apps/desktop-tauri/src/components/settings/templates-section.tsx:215-245`）。
- 命令：`templatesList/templateCreate/templateUpdate/templateDelete`（`apps/desktop-tauri/src/lib/tauri.ts:1872-1877`）。
- 存储：sqlite `todo_templates`（同步白名单表；payload JSON + name）。

### 2.10 通知历史（notifications）

- `useQuery(["notification-log","list"], notificationLogList(undefined,100))`，`staleTime: 30_000`（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:1-80`）。
- 类型标签：`reminder_due` 提醒到期 / `snooze` 推迟 / `complete` 完成 / `boot_skip` 跳过 / `digest` 每日摘要（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:30-60`）。
- 时间格式：当日 `HH:mm`，否则 `M/D HH:mm`（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:60-90`）。
- 清空按钮 → `notificationLogClear()`，toast「已清空通知历史（N 条）」（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:90-130`）。
- 清空确认 AlertDialog：「清空通知历史 / 将删除全部 N 条本地通知记录，此操作不可撤销。记录仅存于本机，不影响任务数据与云同步。」按钮「确认清空」（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:130-166`）。
- 空态：「暂无通知记录；提醒到期后在此回看轨迹。」（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:100-130`）。
- 副标题：「本表为本地记录（各端各自记录各自的轨迹），不随云同步。」（`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:1-30`）。
- 命令：`notificationLogList/notificationLogClear`（`apps/desktop-tauri/src/lib/tauri.ts:1830-1832`）。

### 2.11 诊断（diagnostics）

- 只读面板；`useQuery(["diagnostics"], diagnosticsSnapshot, staleTime 0 gcTime 0)`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74-130`）。
- 云端存储卡只在 `["sync-config"]` 已配置（webdav|s3）时显示（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74-130`）。
- 设备卡 `["full_backup_device"]` `fullBackupDeviceInfo` `staleTime: Infinity`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74-130`）。
- 日志概览 `["log_overview"]` `logOverview` `staleTime 0 gcTime 0`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74-130`）。
- 运行时读数：`performance.memory.usedJSHeapSize/totalJSHeapSize`（Chromium 私有；不支持显示「当前环境不支持」而非 0）+ `document.querySelectorAll("*").length`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:52-80`）。
- 刷新：重采运行时 + 快照 + 日志 + `micaDiagnostics()`（挂载与刷新各一次，Mica 失败静默）（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:165-185`）。
- 打开日志：`plugin-shell open()`；`openLogDir`、`openLatestLog`（files 已按修改时间倒序，空时 toast「目录内暂无日志文件」）、`openLogFile(name)`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:130-160`、`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:428-450`）。
- 诊断同步：「仅推送」`cloudSyncPushOnly("manual")` /「先拉后推」`cloudSyncPullThenPush("manual")`；skipped「已有同步任务在进行中」；errors warning「同步完成但有 N 条错误」；成功「仅推送完成：推送 N 个模块」/「先拉后推完成：拉取 N 个模块 / 推送 N 个模块」+「耗时 X.Xs」（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:180-280`）。
- 云端孤儿数据桶回收：`cloudOrphanChunksGc()`；0 条 info「没有可回收的孤儿数据桶」；部分失败 warning；成功 success「已回收 N 个孤儿数据分桶」；确认 `DangerousConfirmDialog title="回收孤儿数据分桶"` desc「将删除云端 tables/ 下『同步清单已不再引用、且写入超过 24 小时』的分桶对象。清单仍在引用的数据与全部附件对象不受影响。」confirmLabel「回收」（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:280-360`）。
- 本地存储区块：表行数 chips、数据库体积 `page_count × page_size`、墓碑行数、附件缓存「N 个文件」；说明「活行数按 `is_deleted = 0`；库体积不含 WAL 与附件目录。」（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:250-360`）。
- 云端存储区块：「清理云端孤儿附件」→ `CloudUnusedAttachmentsDialog`；单向同步排障按钮（仅推送/先拉后推）（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:300-345`）。
- 运行环境：应用版本 `__APP_VERSION__`、设备 ID（「与备份清单 device_id 同源」）、平台/Windows 版本、Mica 支持（「是（build ≥ 22000）」）、系统透明效果、Mica 渲染结论（「不会渲染」/已应用）、DWM 背景类型 before→after（「4 = Mica」）、材质应用结果（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:380-425`）。
- 日志文件区块：不可读时红字 `logs.reason`；文件列表（名称 + 大小 + 修改时间）；目录路径 mono；说明「Windows 在 AppData\\Local，macOS 在 ~/Library/Logs，不受数据目录设置影响；日志不含主密码、同步密码与云端凭据」（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:420-460`）。
- 「清除未使用附件」→ `UnusedAttachmentsDialog`（§2.6.7 旁；`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:250-280`）。
- **诊断分区没有「导出诊断包」按钮，也没有导出路径**：全文件仅一个 `export function DiagnosticsSection`（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74`），无导出/保存逻辑。任务书要求的「导出内容与路径」在现状中不存在——列为缺口，GPUI 若补属新增功能（§6）。
- 命令：`diagnosticsSnapshot`（`apps/desktop-tauri/src/lib/tauri.ts:1903`）、`logOverview`（`apps/desktop-tauri/src/lib/tauri.ts:1931`）、`micaDiagnostics`（`apps/desktop-tauri/src/lib/tauri.ts:1952`）。

### 2.12 关于与更新（updater 分区 + 独立关于页）

**设置页内的「关于与更新」分区（updater-section）**

- 手动检查，不自动轮询（「本地优先应用的更新时机应归用户掌控」）（`apps/desktop-tauri/src/components/settings/updater-section.tsx:1-20`）。
- 标题「应用更新」，desc「从 GitHub Releases 检查新版本；安装包未签名期间（ADR 0004 证书物料未注入）更新校验可能失败，可从 Release 页手动下载。」（`apps/desktop-tauri/src/components/settings/updater-section.tsx:60-120`）。
- 按钮「检查更新」→ `updater.check()`：有更新 toast「发现新版本 v」并记录 version/pendingInstall；无更新「已是最新版本」（`apps/desktop-tauri/src/components/settings/updater-section.tsx:50-90`）。
- 检查失败 toast「检查更新失败 / 错误——可就地升级不可用时，从 Release 页手动下载。」action「复制下载链接」→ `resolveReleaseFallbackUrl(version)` 写剪贴板，失败退「请手动打开下载页」（`apps/desktop-tauri/src/components/settings/updater-section.tsx:60-120`）。
- 「下载并安装 vX」：下载安装与 relaunch 分开处理；安装失败 toast「更新失败 …可复制该版本下载链接后手动安装」；relaunch 失败 toast「更新已安装，自动重启失败 / 请退出并重新打开应用以完成升级」；成功「更新已安装，正在重启」（`apps/desktop-tauri/src/components/settings/updater-section.tsx:100-156`）。
- `lastChecked` 显示「上次检查：HH:mm:ss」（`apps/desktop-tauri/src/components/settings/updater-section.tsx:120-156`）。
- 本分区**不展示**版本号、更新日志、GitHub 链接；这些在独立关于页（`apps/desktop-tauri/src/components/settings/updater-section.tsx:1-156` 全文件）。
- 更新数据源：GitHub Releases `latest.json`（endpoint 由 `tauri.conf.json` 配置；`docs/08_发布与更新流程.md` 口径）。
- 命令：Tauri updater 插件（`@tauri-apps/plugin-updater` 动态 import；`apps/desktop-tauri/src/components/settings/updater-section.tsx:20-40`）。

**独立关于页（about-page）**

- 四分区导航：应用信息 / 更新日志 / 开源许可 / 开源组件（`apps/desktop-tauri/src/pages/about-page.tsx:38-43`）。
- 页头「关于」`px-6 py-4`；左导航 `w-48 p-3 border-r`；右内容 `max-w-3xl p-6`（`apps/desktop-tauri/src/pages/about-page.tsx:50-80`）。
- 应用信息：图标 `/app-icon.png` `size-20`、名称「循迹」、副标题「桌面优先 · 本地优先 · 端到端加密」、版本 Badge vX（`apps/desktop-tauri/src/pages/about-page.tsx:60-140`）。
- 信息行：应用名称「循迹（Orbit）」、版本号 `__APP_VERSION__`、数据库模式（读取中… / 读取失败 / 加密 / 明文）、技术栈「Tauri 2.0 + React 19 + Rust」、UI 框架「shadcn/ui + Tailwind CSS v4」（`apps/desktop-tauri/src/pages/about-page.tsx:60-90`）。
- 数据库模式读取 `masterAuthHas()`；失败不显示成明文，`setStatusFailed` + `console.error("[AboutPage] 读取主密码状态失败")`（`apps/desktop-tauri/src/pages/about-page.tsx:40-70`）。
- 版本号来源：构建期注入 `__APP_VERSION__`（源 `apps/desktop-tauri/package.json#version`），不硬编码（`apps/desktop-tauri/src/pages/about-page.tsx:33`）。
- 更新日志数据源：`changelogVersions()`，数据在 orbit-core `crates/orbit-core/src/models/changelog/data.rs`，双端共用，壳层不内联（`apps/desktop-tauri/src/pages/about-page.tsx:1-12`、`apps/desktop-tauri/src/lib/tauri.ts:2012`）。
- 更新日志加载失败：「更新日志加载失败，请重启应用后重试。」（`apps/desktop-tauri/src/pages/about-page.tsx:120-160`）。
- 列表行：vX + summary + date Badge + N 项 Badge + ChevronRight，点击原地切详情（`apps/desktop-tauri/src/pages/about-page.tsx:160-220`）。
- 分类样式：feature 新增（default）/ fix 修复（destructive）/ refactor 优化（secondary）/ chore 其他（outline）（`apps/desktop-tauri/src/pages/about-page.tsx:100-160`）。
- 详情：返回版本列表、vX + date + N 项更新、summary 或「本版本未提供摘要。」、InfoRow 版本/发布日期/变更条目、逐条 Badge + description；空时「本版本未逐条记录变更。」（`apps/desktop-tauri/src/pages/about-page.tsx:220-283`）。
- 开源许可：20 条静态清单（React/React Router/Tailwind CSS/shadcn-ui/Radix UI/TanStack Query/Zustand/dnd-kit/cmdk/Sonner/date-fns/Lucide Icons/Tauri/Vite/TypeScript/Rust/SQLCipher/Tokio/Serde/SQLx），行 = 名称 + homepage 去协议 + license Badge（`apps/desktop-tauri/src/pages/about-page.tsx:1-12` 头注释 + 文件内 `LICENSES` 常量）。
- 开源组件：`ossComponents()` queryKey `["oss_components"]` `staleTime: Infinity`；过滤 Flutter；Tabs 全部/前端/Rust；排序「默认排序/名称 A→Z/名称 Z→A/按来源」；行 name/description/source Badge/vX/license Badge/ChevronRight；详情 InfoRow 来源/版本/许可证 + 仓库/主页外链；失败态「开源组件加载失败，请稍后重试。」+ 重试（`apps/desktop-tauri/src/pages/about/components-section.tsx:1-277`）。
- 开源组件纯函数：`desktopVisibleOssComponents`（排除 flutter）、`filterOssComponents`、`sortOssComponents`（`localeCompare` sensitivity base；source 顺序 frontend→rust→flutter）（`apps/desktop-tauri/src/pages/about/oss-components-model.ts:1-83`）。
- `InfoRow`：左标题右值，`px-4 py-3 text-sm`（`apps/desktop-tauri/src/pages/about/info-row.tsx:1-9`）。
- 命令：`changelogVersions`（`apps/desktop-tauri/src/lib/tauri.ts:2012`）、`ossComponents`（`apps/desktop-tauri/src/lib/tauri.ts:2032`）、`masterAuthHas`（`apps/desktop-tauri/src/lib/tauri.ts:193-310`）。

### 2.13 测试数据（仅 DEV）

- 仅 `import.meta.env.DEV` 可达；release 常量折叠（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:1-30`、`apps/desktop-tauri/src/components/settings/categories.ts:28-32`）。
- 规模档：300 / 1,200（默认）/ 5,000 条任务（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:38-60`）。
- 派生行：projects/labels/tasks（含回收站）/subtasks/reminders/comments/task_labels/task_relations（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:38-60`）。
- 生成：`devSeedDemoData({tasks})`，toast「已写入 N 行示例数据 / 用时 X ms；列表与统计已自动刷新」（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:90-160`）。
- 清除：`devSeedClear()`，toast「已清除 N 行示例数据 / 用时 X ms；手工数据不受影响」（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:120-155`）。
- 两步确认 + 3 秒冷静期：`DangerousConfirmDialog holdSeconds={3}`；`key` 随步骤重挂以重置计时（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:220-288`）。
- 文案纯函数：第 1 步「生成/清除示例数据（第 1 步 / 共 2 步）」按钮「继续」；第 2 步「再次确认…（第 2 步 / 共 2 步）」按钮「确认生成/确认清除」；清除描述「删除是物理删除、不可撤销…」（`apps/desktop-tauri/src/components/settings/test-data-confirm.ts:22-47`）。
- 示例数据约定：标题带「【示例】」前缀、uuid `dev-seed-`、生成前先清上一批、release 下 Rust 命令拒绝执行（`apps/desktop-tauri/src/components/settings/test-data-section.tsx:1-30`）。
- 命令：`devSeedDemoData/devSeedClear`（`apps/desktop-tauri/src/lib/tauri.ts:1986-1989`）。

## 3. 独立页面

### 3.1 关于页（about-page）

- 见 §2.12 后半；补充结构：四分区左导航 `w-48 p-3 border-r`，右内容 `max-w-3xl p-6`（`apps/desktop-tauri/src/pages/about-page.tsx:50-80`）。
- 分区切换是内部 state（`AboutCategory`），默认「应用信息」（`apps/desktop-tauri/src/pages/about-page.tsx:38-50`）。
- 页面可返回：命令面板/标题栏进入，无页面内返回按钮（`apps/desktop-tauri/src/router.tsx:30`、`apps/desktop-tauri/src/components/layout/title-bar.tsx:114`）。
- 版本/日志/组件三块都是「列表 → 原地详情」两态，无弹层（`apps/desktop-tauri/src/pages/about-page.tsx:220-389`）。
- GPUI 需把 changelog/oss 数据从 orbit-core 直读（无需 Tauri 命令层），见 §5。

### 3.2 同步恢复页（sync-recovery）

- 触发：同步错误 `tag=recovery`（本机 Data Key 与云端不匹配）→ 设置页导航到此页（`apps/desktop-tauri/src/components/settings/sync-section.tsx:900-930`）。
- 布局 `max-w-lg mx-auto p-6`；核心文案说明 v2 之后只剩「云端由另一同步密码加密」一种成因（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:1-80`）。
- 路径 1：输入同步密码解锁（`syncCryptoUnlock(password, false)`）；成功 toast「已解锁。若此密码正是加密云端的密码，请回到设置点「立即同步」完成对账」+ `navigate("/settings")`；错误含 `wrong_password` →「同步密码错误」；回车提交（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:60-100`）。
- `syncCryptoMetaVersion()` 探测到 v1 才显示「升级到 v2」入口（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:40-60`）。
- 路径 3（密钥包导入）：`plugin-dialog open` filters json「选择密钥包文件」→ `readTextFile` + 校验 `salt` / `encrypted_data_key` 为 string，否则 toast「不是有效的密钥包文件（缺少 salt / encrypted_data_key 字段）」；`syncCryptoImportBundle(bundle,password,force)`；`local_meta_exists && !force` → 覆盖确认「本机已存在同步密钥 / 导入密钥包会覆盖本机现有的同步密钥…」confirmLabel「仍然导入」（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:100-180`）。
- 路径 2（以本机为准重置云端）：`cloudSyncRekey()`，toast「云端已重置：N 个模块、N 个附件已用本机密钥重传」；`DangerousConfirmDialog title="以本机为准重置云端"` confirmLabel「确认重置云端」，5 秒冷静期（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:130-160`）。
- v1 升级：`syncCryptoUpgradeV2(password)`，toast「已升级 v2 并完成云端重传。其他设备输入相同密码即可同步」；确认 `title="升级密钥方案到 v2"` confirmLabel「确认升级」（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:140-160`）。
- 底部「返回设置」`navigate(-1)`（`apps/desktop-tauri/src/pages/sync-recovery-page.tsx:300-349`）。
- 命令：`syncCryptoUnlock/ImportBundle/UpgradeV2/MetaVersion/cloudSyncRekey`（`apps/desktop-tauri/src/lib/tauri.ts:830-852`、`apps/desktop-tauri/src/lib/tauri.ts:897-1009`）。

### 3.3 解锁页（unlock-page）

- 启动状态机 `checking → unlock → ready`；`boot === "unlock"` 时整屏渲染（`apps/desktop-tauri/src/App.tsx:33`、`apps/desktop-tauri/src/App.tsx:187`）。
- 提交：`masterAuthUnlock(password)` → `onUnlocked()`（App 随后 `dbInitEncrypted()`）（`apps/desktop-tauri/src/pages/unlock-page.tsx:1-62`、`apps/desktop-tauri/src/App.tsx:29`）。
- 错误：直接显示 `err.message` 红字（`apps/desktop-tauri/src/pages/unlock-page.tsx:20-40`）。
- 表单 `max-w-xs`、图标 `/app-icon.png` `size-16`、标题「循迹」、副标题「请输入主密码解锁」、Label「主密码」、`autoFocus`、按钮 `disabled={!password || loading}`、文案「解锁中… / 解锁」（`apps/desktop-tauri/src/pages/unlock-page.tsx:20-62`）。
- 无「忘记密码」、无失败次数退避/锁定、无剩余尝试提示（`apps/desktop-tauri/src/pages/unlock-page.tsx` 全文件；`crates/orbit-core/src/crypto/master_auth.rs:128` 无计数）。
- 无「切换明文库」入口：数据库是否加密由 `master_auth.json` 是否存在决定（`apps/desktop-tauri/src-tauri/src/commands/db_cmd.rs:4-6`）。
- 密钥不回传前端：F80 起 `db_key` 由 Rust 进程内 `PendingDbKey` 传递，前端不接收 `db_key_hex`（`apps/desktop-tauri/src-tauri/src/commands/db_cmd.rs:53-62`）。
- GPUI 迁移要点：解锁页必须仍在**任何业务查询之前**完成，DB 初始化在 Rust 侧完成后才进主界面（`apps/desktop-tauri/src/App.tsx:29`）。

## 4. 存储与命令总表（GPUI 数据层对照）

### 4.1 设置相关 localStorage 键

| 键 | 类型/取值 | 默认 | 写入点 | 证据 |
|---|---|---|---|---|
| `color_palette` | 预设 id / `system` / 自定义选中标记 | `obsidian` | 主题分区点击 | `apps/desktop-tauri/src/lib/color-theme.ts:32`、`apps/desktop-tauri/src/lib/color-theme.ts:381-383` |
| `custom_palette_accent` | 自定义强调色（hex） | `#0EA5E9` | 自定义主题保存 | `apps/desktop-tauri/src/lib/color-theme.ts:33`、`apps/desktop-tauri/src/lib/color-theme.ts:383` |
| `theme_mode` | `light` / `dark` / `system` | `system` | 显示模式三态 | `apps/desktop-tauri/src/lib/color-theme.ts:37`、`apps/desktop-tauri/src/lib/color-theme.ts:403` |
| `color_theme_custom_themes` | `CustomTheme[]` JSON（见 §2.3） | `[]` | 自定义主题 CRUD | `apps/desktop-tauri/src/lib/color-theme.ts:59`、`apps/desktop-tauri/src/lib/color-theme.ts:112` |
| `color_theme_current_custom_id` | 自定义主题 id | 无 | 选中/删除自定义 | `apps/desktop-tauri/src/lib/color-theme.ts:60`、`apps/desktop-tauri/src/lib/color-theme.ts:197` |
| `color_theme_custom_themes__corrupt_backup` | 原始损坏串（只写不读） | 无 | 检测损坏时 | `apps/desktop-tauri/src/lib/color-theme.ts:62-63`、`apps/desktop-tauri/src/lib/color-theme.ts:100` |
| `font_family` | 字体族名（**无 UI 写入**） | 无 | 仅启动读取/应用 | `apps/desktop-tauri/src/lib/theme.ts:62`、`apps/desktop-tauri/src/lib/theme.ts:173` |
| `font_size_level` | `0..4` 字符串 | `1` | 字号按钮 | `apps/desktop-tauri/src/lib/theme.ts:100-101`、`apps/desktop-tauri/src/components/settings/theme-section.tsx:210` |
| `font_weight_level` | `0..4` 字符串 | `1` | 字重按钮 | `apps/desktop-tauri/src/lib/theme.ts:137-138`、`apps/desktop-tauri/src/components/settings/theme-section.tsx:216` |
| `desc_preview_enabled` | `"1"` / `"0"` | `"1"` | 待办开关 | `apps/desktop-tauri/src/features/todo/shared/constants.ts:118`、`apps/desktop-tauri/src/features/todo/shared/desc-preview-pref.ts:35` |
| `desc_preview_delay` | 毫秒字符串（0–60000） | `800` | 待办 Select | `apps/desktop-tauri/src/features/todo/shared/constants.ts:120`、`apps/desktop-tauri/src/features/todo/shared/desc-preview-pref.ts:57` |
| `todo_constant_interval_default` | 分钟字符串（1–1440） | `5` | 待办 Select | `apps/desktop-tauri/src/features/todo/shared/constants.ts:122`、`apps/desktop-tauri/src/features/todo/shared/constant-interval.ts:69-85` |

### 4.2 sqlite / 文件存储

| 数据 | 位置 | 证据 |
|---|---|---|
| 同步连接配置 | sqlite `sync_configs`（激活互斥、`last_synced_at`）+ `sync_config.enc` | `apps/desktop-tauri/src-tauri/src/commands/sync_cmd.rs:1-10` |
| 同步密码 meta | `sync_crypto_meta.json` | `crates/orbit-core/src/sync_crypto/meta_store.rs:66` |
| 主密码 | `master_auth.json`（v1→v2 自动升级） | `crates/orbit-core/src/crypto/master_auth.rs:1-46` |
| 自动备份偏好 | `full_sync_backup_prefs.enc`，降级 `.json` | `crates/orbit-core/src/full_sync_backup/backup_prefs.rs:16`、`crates/orbit-core/src/full_sync_backup/backup_prefs.rs:219-258` |
| 备份文件 | `app_data_dir/backups/backup{yyyy-MM-dd}-{设备码}.orfullsync` | `crates/orbit-core/src/full_sync_backup/backup_naming.rs:3-56` |
| 回收站保留天数 | sqlite `cfg_kv.trash_retention_days` | `crates/orbit-core/src/api/trash_api.rs:16-46` |
| 每日摘要 | sqlite `cfg_kv.digest_enabled` / `digest_time` | `crates/orbit-core/src/api/digest_api.rs:58-61` |
| 节假日缓存 | sqlite `cfg_holidays` + `cfg_kv.holiday_auto_enabled` | `apps/desktop-tauri/src/components/settings/calendar-cache-format.ts:1-5`、`crates/orbit-core/src/api/digest_api.rs:19` |
| 冲突记录 | sqlite `sync_conflict`（本地、不同步、不进备份） | `apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:1-30` |
| 通知历史 | sqlite 本地日志表（`notificationLogList` 命令；各端各自记录） | `apps/desktop-tauri/src/lib/tauri.ts:1830-1832`、`apps/desktop-tauri/src/components/settings/notification-history-section.tsx:1-30` |
| 任务模板 | sqlite `todo_templates`（同步白名单） | `apps/desktop-tauri/src/components/settings/templates-section.tsx:1-20` |
| 未使用附件清单 | core 账本 `attachments_unused_list`（本地文件 + 账本行） | `apps/desktop-tauri/src/components/settings/unused-attachments-dialog.tsx:1-12` |
| 云端孤儿附件 | 云端对象集 − 云端引用集，30 天年龄窗 | `apps/desktop-tauri/src/components/settings/cloud-unused-attachments-dialog.tsx:1-14` |

### 4.3 命令对照（Tauri command → GPUI 直连 core API 建议）

- 主密码：`masterAuthHas/Init/Unlock/Verify/ChangePassword/Clear`（`apps/desktop-tauri/src-tauri/src/commands/crypto_cmd.rs:83-187`）。
- DB 初始化：`dbInitPlaintext/dbInitEncrypted/dbMigrateToEncrypted/dbMigrateToPlaintext`（`apps/desktop-tauri/src-tauri/src/commands/db_cmd.rs:4-6`、`apps/desktop-tauri/src/lib/tauri.ts:193-310`）。
- 同步配置：`syncConfigGet/Save/TestConnection/Disconnect`（`apps/desktop-tauri/src/lib/tauri.ts:897-1009`）。
- 同步执行：`cloudSyncNow/Cancel/PushOnly/PullThenPush/GetState/History/Rekey`（`apps/desktop-tauri/src/lib/tauri.ts:897-1028`）。
- 同步密码：`syncCrypto*`（`apps/desktop-tauri/src/lib/tauri.ts:830-852`）。
- 冲突：`syncConflictList/Count/Restore/Dismiss/Clear`（`apps/desktop-tauri/src/lib/tauri.ts:1055-1070`）。
- 备份：`fullBackupExport/Import/ListLocal/ListCloud/RestoreCloud/PeekLocal/PeekCloud/DeviceInfo`（`apps/desktop-tauri/src/lib/tauri.ts:1098-1171`）。
- 自动备份：`backupPrefsGet/Save`（`apps/desktop-tauri/src/lib/tauri.ts:1208-1209`）。
- 导出/导入：`plaintextExportJson/Csv`、`icsExport`、`csvImport*`（`apps/desktop-tauri/src/lib/tauri.ts:1231-1315`、`apps/desktop-tauri/src/lib/tauri.ts:1805-1818`）。
- 待办设置：`trashMeta/trashSetRetentionDays`、`digestPrefs/digestSetPrefs/digestSummary`（`apps/desktop-tauri/src/lib/tauri.ts:1431-1482`）。
- 日历：`holidaysMeta/List/Update/SetAutoEnabled/FetchYear/FetchRange/CancelFetch`（`apps/desktop-tauri/src/lib/tauri.ts:1376-1407`）。
- 诊断：`diagnosticsSnapshot`、`logOverview`、`micaDiagnostics`、`cloudOrphanChunksGc`、`attachmentsUnusedList/Delete`、`cloudUnusedAttachmentsScan/Delete`（`apps/desktop-tauri/src/lib/tauri.ts:1684-1744`、`apps/desktop-tauri/src/lib/tauri.ts:1903-1955`）。
- 通知历史：`notificationLogList/Clear`（`apps/desktop-tauri/src/lib/tauri.ts:1830-1832`）。
- 模板：`templatesList/Create/Update/Delete`（`apps/desktop-tauri/src/lib/tauri.ts:1872-1877`）。
- 关于：`changelogVersions`、`ossComponents`（`apps/desktop-tauri/src/lib/tauri.ts:2012`、`apps/desktop-tauri/src/lib/tauri.ts:2032`）。
- 维护/DEV：`dbMaintenance`、`devSeedDemoData/devSeedClear`（`apps/desktop-tauri/src/lib/tauri.ts:1763`、`apps/desktop-tauri/src/lib/tauri.ts:1986-1989`）。

## 5. GPUI 设置视图模块建议（复刻用）

### 5.1 目录与模块划分

- 建议一屏一模块：`apps/desktop-gpui/src/views/settings/` 下按分区拆文件，`mod.rs` 只做导航与分发；分区名与 `settingsCategories` 一一对应，避免「一个 sync 文件 2600 行」在 GPUI 重现。
- 建议文件：`settings/mod.rs`（外壳 + 左侧导航 + 冲突角标轮询）、`general.rs`、`security.rs`、`theme.rs`、`todo.rs`、`calendar.rs`、`sync/{mod,connection,password,run,history,ledger,auto_backup,backup,export,import,maintenance}.rs`、`conflicts.rs`、`shortcuts.rs`、`templates.rs`、`notifications.rs`、`diagnostics.rs`、`updater.rs`、`test_data.rs`。
- 独立页：`views/about/{mod,info,changelog,licenses,components}.rs`、`views/sync_recovery.rs`、`views/unlock.rs`。
- 共享原语：`ui/{card,section_header,form_row,setting_pill,segmented,five_second_confirm,preview_body}.rs`；危险确认弹层只做一份（对应 `dangerous-confirm-dialog.tsx` 的 5 秒冷静期语义），所有恢复/重置/改密/删除复用。
- 数据层：`data/settings_repo.rs` 包 orbit-core 的 `*_api`，向视图暴露 `Entity`/`spawn` 友好的 async 方法；**不要**在视图里直接拼 SQL 或调 `sqlx`。

### 5.2 与现有 Tauri 命令的映射原则

- 业务在 `crates/orbit-core`：GPUI 绕过 Tauri，直接调用 core API（`apps/desktop-tauri/src-tauri/src/commands/*` 只是薄转发，见 `apps/desktop-tauri/src-tauri/src/commands/crypto_cmd.rs:83-187` 的结构）。
- 文件选择/保存：`plugin-dialog` → 用 `rfd`（`AsyncFileDialog`）实现；`plugin-fs writeTextFile` → `std::fs::write`。
- 打开日志/外部链接：`plugin-shell open` → `open` crate / 平台 `ShellExecute`；GPUI 侧要保留「日志目录/最新日志」两个动作。
- 系统自启动：`plugin-autostart` → `auto-launch` crate；保留回读校验与失败 toast。
- 更新：`@tauri-apps/plugin-updater` 不可用 → 自建 `latest.json` 拉取 + 平台安装器调用（Windows NSIS/MSI、macOS dmg、Linux AppImage/deb），保留「检查/下载/安装/重启失败」四段 toast。
- 事件：Tauri `emit`（`sync-progress`/`sync-finished`/`auto-backup-finished`/`sync-config-changed`/`holiday-progress`）→ GPUI 用 core `eventbus` 订阅或进程内 broadcast，视图侧保持同样的阶段文案。
- 剪贴板：`navigator.clipboard` → `gpui::ClipboardItem` / `arboard`；更新失败「复制下载链接」需保留。
- Mica：Tauri `apply_mica/disable_mica` → Windows `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)` + 主题监听（`use-mica-effect.ts` 的语义：亮色开、暗色关），保留诊断读数。
- 主密码/DB Key：GPUI 启动流程必须复刻「unlock 页先于任何业务查询」的顺序（`apps/desktop-tauri/src/App.tsx:29-33`），DB Key 只留进程内。
- 冲突角标：用 core 的 `syncConflictCount("unresolved")` 定时/事件刷新，避免 GPUI 每帧查询。

### 5.3 视觉与交互还原要点

- 左导航宽度 10rem/12rem 两档（窄窗 900–1023 收窄），右内容限宽 42rem，页面内边距 1rem/1.5rem（`apps/desktop-tauri/src/pages/settings-page.tsx:50`、`apps/desktop-tauri/src/pages/settings-page.tsx:79`）。
- 选中导航项是「accent 底 + accent 前景」，不是描边或左侧竖条（`apps/desktop-tauri/src/pages/settings-page.tsx:56-61`）。
- 分区卡片统一「图标 + 标题 + 说明」头部；表单行 Label 左、控件右；说明文字小号灰（`apps/desktop-tauri/src/components/settings/theme-section.tsx:376`、`apps/desktop-tauri/src/components/settings/sync-section.tsx:1589-1591`）。
- 危险操作统一 5 秒冷静期：确认按钮先显示「请阅读后果（Ns）」再变「确认」，且默认焦点在「取消」上（`apps/desktop-tauri/src/components/ui/dangerous-confirm-dialog.tsx:26-49`、`apps/desktop-tauri/src/components/ui/dangerous-confirm-dialog.tsx:134-145`）。
- 备份恢复必须是两段式：第一段看预览（loading 时暂停倒计时），第二段才允许覆盖；schema 不一致再加第三段（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2015-2073`）。
- 破坏性按钮文案用动作语义（「确认清除/确认恢复/删除」），不用泛化的「确定」；取消永远在左（`apps/desktop-tauri/src/components/settings/security-section.tsx:345-383`）。
- 冲突列表的字段差异是「三列表格」而不是单段 JSON（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:300-360`）。
- 色板卡两色 swatch + 名称；自定义卡 hover 才出编辑/删除（`apps/desktop-tauri/src/components/settings/theme-section.tsx:245-348`）。
- 字号/字重是「分段按钮 + 预览句」；预览句用中英文各一行（`apps/desktop-tauri/src/components/settings/theme-section.tsx:376-420`）。
- 更新分区无版本号；版本与日志在关于页（`apps/desktop-tauri/src/components/settings/updater-section.tsx:1-156`、`apps/desktop-tauri/src/pages/about-page.tsx:38-43`）。
- 空态统一「图标 + 一句主文案 + 一句说明」（例未使用附件：`apps/desktop-tauri/src/components/settings/unused-attachments-dialog.tsx:148-155`）。

### 5.4 建议实施顺序

1. 外壳 + 导航 + 分区切换 + 危险确认原语（先把所有 5 秒确认复用起来）。
2. 纯 localStorage 分区：主题、待办（前端偏好部分）、快捷键只读。
3. 低风险 core 分区：通用、日历、通知历史、模板。
4. 安全 + 解锁页（启动链路，必须最先保证不锁死用户）。
5. 同步/备份/冲突/诊断（最大、风险最高，按卡片逐个迁移，先只读卡后写卡）。
6. 关于页 + 更新（最后接更新器与日志数据源）。
7. DEV 测试数据（可延后，release 不需要）。

## 6. 差异候选 / 风险

- 「主题 5 色板」只在 `design-tokens.ts` 里是 oklch 字面量；GPUI 需一套颜色解析/转换（oklch → sRGB），否则 1:1 会偏色（`apps/desktop-tauri/src/lib/design-tokens.ts:84-127`）。
- 自定义主题的派生依赖 CSS `color-mix`（半透明主色）；GPUI 无 CSS，需要自己实现混色与 alpha 合成（`apps/desktop-tauri/src/lib/design-tokens.ts:157+`）。
- 自定义主题删除无确认，属现状缺陷；GPUI 若补确认即与现状不一致，需产品确认（`apps/desktop-tauri/src/components/settings/theme-section.tsx:196-206`）。
- `font_family` 键存在但无设置 UI：GPUI 复刻时不要凭空造字体族选择器；若要造，需产品新增需求（`apps/desktop-tauri/src/lib/theme.ts:62`、全仓无 setItem）。
- Mica 无开关、随主题自动联动；GPUI 不能用「有开关」的假设去设计（`apps/desktop-tauri/src/hooks/use-mica-effect.ts:2-44`）。
- 快捷键分区是只读常量；任务书要求的「录制/冲突检测/恢复默认」现状不存在，属新增功能，工作量另计（`apps/desktop-tauri/src/components/settings/shortcuts-section.tsx:18-48`）。
- 主密码解锁无失败退避/锁定，理论上可无限尝试（仅 PBKDF2 600k 的自然延迟）；GPUI 是否补速率限制需安全评审（`crates/orbit-core/src/crypto/master_auth.rs:128`、`apps/desktop-tauri/src/pages/unlock-page.tsx:20-62`）。
- 主密码无找回流程：忘记即永久失去加密库访问；GPUI 不应「好心」加后门，但需在 UI 上明确警告（现状设置页有「建议先备份」但无忘记提示）。
- 备份恢复的 schema 强制走「第三段确认」，且靠错误消息含 `schema` 判断（字符串匹配），GPUI 迁移时应改为结构化错误码，否则多语言/文案变更会失灵（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1770-1800`）。
- 明文导出用 `AlertDialog`（非 5 秒冷静期）就可直接继续；与「不可撤销」类操作的冷静期口径不一致，迁移时应统一（`apps/desktop-tauri/src/components/settings/sync-section.tsx:2100-2135`）。
- 诊断分区没有「导出诊断包」；任务书要求「导出内容与路径」在现状不存在，若 GPUI 补导出属新增（`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74`）。
- 更新器与关于页分离：设置「关于与更新」不显示版本/日志，容易让用户以为更新分区就是关于页；GPUI 可保留现状或合并，需产品决定（`apps/desktop-tauri/src/components/settings/updater-section.tsx:1-156`）。
- 关于页更新日志数据源在 orbit-core `models/changelog/data.rs`，GPUI 应直读 core（不要内联常量），否则双端漂移（`apps/desktop-tauri/src/pages/about-page.tsx:1-12`）。
- 开源许可 20 条是前端静态清单，GPUI 需复制或上收共享数据，否则与桌面/移动三份漂移（`apps/desktop-tauri/src/pages/about-page.tsx:1-12`）。
- Tauri 事件（`sync-progress` 等）在 GPUI 需要 core eventbus 直连；若照抄前端轮询会引入竞态（`apps/desktop-tauri/src/components/settings/sync-section.tsx:810-900`）。
- `dangerous-confirm-dialog` 刻意内联 fixed 而非 Portal，是为绕 WebView2 坑；GPUI 无此坑，应用原生 Modal/Overlay，但必须保留「5 秒 + 暂停门控 + 默认焦点取消」三语义（`apps/desktop-tauri/src/components/ui/dangerous-confirm-dialog.tsx:1-18`、`:134-145`）。
- 冲突记录的「恢复」会把败方内容作为新修改回放；GPUI 必须保证回放产生的 version/uuid 语义与 core 一致，不能在 UI 层拼 payload（`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:160-200`）。
- 同步密码导出密钥包是 JSON 明文文件（含 salt/encrypted_data_key），GPUI 保存对话框默认名要沿用 `orbit-crypto-bundle-YYYY-MM-DD.json`，否则用户找不到（`apps/desktop-tauri/src/components/settings/sync-section.tsx:712-730`）。
- 备份导出/导入的扩展名过滤三档 `orfullsync/waitfullsync/orsync`，GPUI 文件对话框必须同口径，否则旧备份不可选（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1820-1900`）。
- 时区：自动备份「时刻按 UTC 计算、展示为本地时间」，GPUI 迁移时不要顺手改成 UTC 显示（`apps/desktop-tauri/src/components/settings/sync-section.tsx:1595-1612`）。
- 8 张业务表的「表名 → 中文」映射在备份预览与冲突页各有一份，GPUI 应上收单一常量表，避免两份漂移（`apps/desktop-tauri/src/components/settings/backup-preview-body.tsx:18-30`、`apps/desktop-tauri/src/components/settings/sync-conflict-section.tsx:30-60`）。
- 冲突角标依赖 react-query `["sync_conflicts"]` 前缀失效；GPUI 需事件驱动刷新，否则角标会长期停留（`apps/desktop-tauri/src/pages/settings-page.tsx:32-38`）。
- 当前分区不持久化（回设置总回「安全」）；GPUI 若加「记住上次分区」是行为变更（`apps/desktop-tauri/src/pages/settings-page.tsx:31`）。
- 副标题/说明文案里有大量产品语义（如「已同步删除才受保留时间影响」「时刻按 UTC」），迁移时必须逐字保留，不能只搬控件（§2.4、§2.6.6）。
- 主题三态切换会**改写色板**（light→daylight、dark→obsidian），存在「用户自定义色板被覆盖」的隐性行为；GPUI 需确认是否保留（`apps/desktop-tauri/src/components/settings/theme-section.tsx:147-152`）。

## 7. 未确认点（≤5）

1. 「设置页默认分区」是否要在 GPUI 保留「每次进入都回安全」：现状 `useState` 不持久化（`apps/desktop-tauri/src/pages/settings-page.tsx:31`），若产品要求记忆需新增存储键。
2. 「Mica 开关」任务书与实现冲突：现状无开关、随主题自动联动（`apps/desktop-tauri/src/hooks/use-mica-effect.ts:2-44`），需产品确认 GPUI 是保持自动还是新增手动开关。
3. 快捷键「录制 + 冲突检测 + 恢复默认」任务书要求 vs 现状只读常量表（`apps/desktop-tauri/src/features/todo/shared/shortcut-help.ts:1-11`、`apps/desktop-tauri/src/components/settings/shortcuts-section.tsx:18-48`）：属新增功能，需确认是否纳入本次 1:1 范围。
4. 诊断「导出内容与路径」任务书要求 vs 现状无导出（仅只读 + 打开日志目录，`apps/desktop-tauri/src/components/settings/diagnostics-section.tsx:74`）：是否补「诊断包导出」需产品确认（涉及新 core API 与脱敏口径）。
5. 字体族 `font_family` 有存储键与启动应用路径、但无设置 UI（`apps/desktop-tauri/src/lib/theme.ts:62`、`apps/desktop-tauri/src/lib/theme.ts:173`）；GPUI 是否需要补一个字体族选择器，需确认是否属于「1:1 复刻」之外的增量。

---

### 附：文档统计

- 覆盖文件数：settings 31 + 页面 4 + about 子目录 4 = 39 个（另引用 router/App/tauri/color-theme/design-tokens/theme/use-mica-effect/dangerous-confirm-dialog/shortcut-help 等 9 个支撑文件）。
- 三级结构：分区（13）→ 区块（约 40）→ 表单项/动作（约 120）。
- 所有事实均带 `路径:行号`；行号以 2026-12-02 工作区为准，若后续重排需重新 grep。