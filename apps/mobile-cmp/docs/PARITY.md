# 功能与流程对标表（Flutter → Compose Multiplatform）

> 状态源：本文件。口径：Flutter `apps/mobile` 为主要参照，`apps/desktop` 为行为兜底。
> 完成度按「用户主路径可完整操作」计，不以代码文件存在与否计。
> 最近核对：2026-12-13。

## 一、页面 / 模块

| 域 | Flutter 参照 | CMP 状态 | 说明 |
| --- | --- | --- | --- |
| 今天视图 | `sub_list_screen` + `TodayStrip` | ✅ 已对齐 | 逾期/今天分段、进度线、完成撤销；未做横向 TodayStrip |
| 快捷视图（9 档） | `task_logic` quickViews | ✅ 已对齐 | 我的一天/今天/计划内/近7天/全部/未完成/已完成/收藏/无日期 |
| 清单首页 | `sidebar_screen` | ✅ 已对齐 | 快捷视图、项目树、归档、新建；未做拖拽排序 |
| 任务列表 | `sub_list_screen` | ✅ 已对齐（列表档） | 分组、排序、隐藏完成、优先级/标签筛选、多选批量 |
| 看板 / 表格 / 矩阵视图 | `kanban_view` / `table_view` / `matrix_view` | ⛔ 未实现 | 列表档内可切排序；视图模式切换未接入 |
| 日历 | `calendar_screen` | ✅ 月视图对齐 | 月历+选中日列表+年视图；周档/议程/时间轴未实现 |
| 四象限 | `matrix_screen` | ✅ 已对齐 | 轴口径与色板一致 |
| 统计 | `stats_screen` | ✅ 已对齐 | 概览/连续/热力图/三类分布均落地 |
| 搜索 | `search_screen` | ✅ 已对齐 | 任务/项目/评论三段 |
| 回收站 | `trash_screen` | ✅ 已对齐 | 恢复/彻底删除/清空/保留期；撤销通过轻提示 |
| 任务详情 | `detail_screen` | ✅ 主路径对齐 | 信息/描述/标签/子任务/提醒/评论/活动/复制/删除；附件与关联任务未做 |
| 快速添加 | `quick_add_sheet` | ✅ 子集对齐 | 详见 NLP 行；发送/更多菜单未逐项复刻 |
| 任务表单 | `form_bottom_sheet` | 🟡 部分 | 通过详情页就地编辑字段；独立「新建完整表单」未做 |
| 重复规则 | `repeat_edit_sheet` | 🟡 部分 | 支持每天/每周/每月与完成生成下一实例；星期位掩码/结束条件未做 |
| 保存的筛选器 | `saved_filters_screen` | ⛔ 未实现 | 数据模型与页面均未接入 |
| 项目回顾中心 | `review_center_page` | 🟡 部分 | 到期列表 + 稍后/已回顾/开始回顾；三步回顾向导未做 |
| 收件箱分诊 | `triage_page` | ⛔ 未实现 | |
| 设置 | `settings_screen` 等 19 页 | 🟡 核心子集 | 外观/标签/模板/模块/回收站/关于/通知历史已做；云同步、备份、冲突、诊断、存储清理、节假日、导入导出未做 |
| 主密码 / 生物识别 / 加密 | `unlock_page` / `boot_gate` | ⛔ 未实现 | 当前为明文本地库（与 Flutter 明文模式等价） |
| 云同步三协议 / 全量备份 | `sync_*` / `backup_*` | ⛔ 未实现 | 需 FRB 桥接 Rust 核心 |
| 提醒系统调度 | `reminder_scheduler` | 🟡 数据层 | 可添加/删除提醒并展示；系统级定时通知未接入 |
| 附件 / 图片 | `task_attachment` | ⛔ 未实现 | |
| CSV/JSON/ICS 导入导出 | `csv_import` / `plaintext_export` / `ics` | ⛔ 未实现 | |
| 节假日 / 农历 | `core/lunar` / `holiday_*` | ⛔ 未实现 | 月历暂只显示公历与任务圆点 |
| 桌面小组件 / 磁贴 | `android/widget` | ⛔ 未实现 | |
| 应用内更新 | `app_update` | ⛔ 未实现 | 关于页仅展示版本 |

## 二、交互细节

| 项 | CMP 状态 |
| --- | --- |
| 勾选完成 / 取消完成 + 撤销 | ✅ |
| 长按任务操作菜单 | ✅（Miuix 浮起卡） |
| 多选批量完成/删除 | ✅ |
| 左滑完成/延期/删除 | ⛔（改为长按菜单 + 勾选） |
| 手动拖拽排序 | ⛔（可切手动排序但无手柄拖拽） |
| 快速添加 NLP | ✅ 子集：相对日期/周X/下周/HH:mm/P1-P5/#项目/@标签/每天每周每月 |
| 日期选择（含时刻预设） | ✅ |
| 主题三态/字号/字重/强调色 | ✅ 即时生效 |
| 功能模块启用/排序 | ✅（上下移 + 启用/停用） |
| 项目删除保护 | ✅（有未完成任务拒绝删除） |
| 软删/恢复/彻底删除 | ✅ |
| 各页签独立返回栈 | ✅ |
| Android 系统返回键 | ✅（先关弹层再退栈，栈底交系统退出） |

## 三、数据与桥接

| 项 | 说明 |
| --- | --- |
| 本地持久化 | ✅ 桌面 `~/.orbit-mobile-cmp/data.json`；Android SharedPreferences；iOS NSUserDefaults |
| 与 Rust 核心同构 | 🟡 DTO/语义对齐（软删、epochDay、position、优先级 0-5），但未走 FRB |
| 事件总线（db-change） | 🟡 Compose 快照状态承担同进程失效；跨壳事件未接 |
| 端到端加密 | ⛔ |
| 同步白名单 | ⛔（无同步） |

## 四、发版流程对标

| 环节 | Flutter 口径 | CMP |
| --- | --- | --- |
| 版本单一来源 | `apps/desktop/package.json` | ✅ 同源，`scripts/sync-version.mjs` 同步 versionName/versionCode/packageVersion |
| CI 编译+测试 | flutter analyze/test | ✅ `.github/workflows/mobile-cmp.yml`：`desktopTest` + `assembleDebug` + 对标脚本 |
| 多平台打包 | APK/AAB | ✅ Debug APK 已产出；Release 走 workflow（AAB/APK）；Desktop MSI/DMG/DEB 已配置；iOS 走 macOS framework |
| 签名 | keystore 密钥 | 🟡 已接环境变量注入，仓库不含密钥 |
| 灰度 | Play 分阶段发布 | 🟡 流程文档已定义，需商店账号执行 |
| 回滚 | 停灰度 + 回推上一版 | 🟡 文档化；自动化待接 |

## 五、性能口径

已落地：LazyColumn 稳定 key、Canvas 热力图、不可变快照写路径、图标缓存、无第三方 UI 依赖。
待补：真机帧耗时（Macrobenchmark）、冷启动/内存基线、20k 任务列表压测。Flutter 侧的
`integration_test/perf_jank_test.dart` 尚无 CMP 对应物。

## 六、结论

- **日常工作流（看板外的增删改查、今天/清单/日历/统计/搜索/设置）可完整使用**，可视为 CMP 版 0.1.4 的核心可用形态。
- 与 Flutter 版的差距集中在：看板/表格/分诊/筛选器、加密与云同步、系统提醒、附件与导入导出、农历/节假日。
- 这些差距均依赖 Rust 核心桥（FRB）或平台系统能力，建议按 `docs/RELEASE.md` §6 的路线图补齐，而不是在 Compose 层重写业务。
