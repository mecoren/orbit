//! 应用内更新日志数据（**发版时只改这一处**：在 `vec!` 头部追加一条）
//!
//! 与仓库根 `CHANGELOG.md` 分工见 [super] 模块注释；本文件是双端「关于 → 更新日志」
//! 的唯一数据源，桌面 Tauri 与移动 FRB 都经 `api::changelog_api::changelog_versions` 读取。
//!
//! 版本边界以 tag 为准：0.1.0 条目是该版发布时按当时代码全量归并（含发版前全部批次，
//! 逐批明细见 `CHANGELOG.md` 的 `## [0.1.0]` 段），其后每版在头部追加一条、历史不回溯改；
//! `date` 是发版日期。桌面与移动渲染同一份，
//! 端特有形态在条目内分别标注，不写成「两端全功能」。
//! 2026-11-11 的按代码重写与 2026-11-15 的发版日改期均为用户显式要求：改期时 `version`
//! 不动，`date` 与仓库 `## [0.1.0]` 标题同步改为 `2026-11-15`（[Unreleased] 清空、其内容
//! 全部并入本条目），下次发版仍在头部按 tag 边界追加新版本条目。
//!
//! 条目一律用 `v("x.y.z", "YYYY-MM-DD", "summary", vec![e(...)])` 形式追加：
//! `release-consistency.test.ts` 用最小正则解析首条 `vec![v(...)`，手写成结构体字面量会让护栏失明。
use std::sync::LazyLock;

use super::{ChangelogCategory as C, ChangelogEntry, ChangelogVersion};

fn e(category: C, description: &str) -> ChangelogEntry {
    ChangelogEntry {
        category,
        description: description.to_string(),
    }
}

fn v(version: &str, date: &str, summary: &str, changes: Vec<ChangelogEntry>) -> ChangelogVersion {
    ChangelogVersion {
        version: version.to_string(),
        date: date.to_string(),
        summary: summary.to_string(),
        changes,
    }
}

/// 全部已发布版本（新版本在前；首条必须等于 workspace 版本）
// bounded-by-data: 编译期静态只读常量，上界 = 已发布版本数（每次发版 +1，历史不可删）
pub static ALL_VERSIONS: LazyLock<Vec<ChangelogVersion>> = LazyLock::new(|| {
    vec![
        v(
            "0.1.5",
            "2026-12-21",
            "多壳集中发版：Compose Multiplatform 移动端切换 Miuix OS4 纯栈（唯一 UI 库 Miuix、移除 SaltUI，OS4 玻璃顶栏/胶囊底栏/偏好设置/主题种子色，OFS2 备份与 Flutter/core 双向互通，性能与发版门禁硬化）；Rune 桌面壳落地 R48–R50（主题预设/回收站 3s 时停/GPU-Mica 默认/>100k 键集分页/探针门禁）；NSH 第 21 轮与 GPUI 第 38/39 轮对齐收口。",
            vec![
                e(
                    C::Feature,
                    "CMP 端切换 Miuix OS4 纯栈并移除 SaltUI：唯一 UI 组件库收敛为 Compose Multiplatform 1.13.0 + Miuix 0.9.5-rc06 全家桶（miuix-ui/blur/glass/preference/material/icons-symbol）；ThemeController 驱动默认 #3482FF 原生亮/暗与 18 档种子色 Monet 派生，语义色全由 Miuix 色板派生；GlassTopAppBar 渐进模糊页头、GlassNavigationBar OS4 胶囊底栏（手势区让位、选中胶囊可拖动）、模块根页 HorizontalPager 弹簧切页；设置/外观页改 Card + ArrowPreference/SwitchPreference/GlassDropdownPreference 偏好行与亮暗预览卡、主题色下拉+自定义取色；按压反馈走 LocalIndication（ADR 0020）。",
                ),
                e(
                    C::Feature,
                    "CMP 备份与数据互通：.orfullsync 全量备份采用 Flutter/Rust core 同容器 OFS2 v2（PBKDF2 600k 随机盐 + 分帧 AES-256-GCM + 帧序号 AAD），11 张 core 表双向映射，end 帧后 CMP 扩展帧无损保留附件/回收站/设置；跨语言夹具 + Rust cmp_backup_interop 2/2 双向验证；修复 >4MiB 单行跨帧读取，旧 JSON 信封读兼容，云端备份列表同时列出两端备份。",
                ),
                e(
                    C::Feature,
                    "CMP 功能/交互对齐：云同步信息面板与设置内联取消/阶段进度、侧栏下拉双向同步；冲突恢复覆盖标签/模板/筛选器/任务关联并保留本机附件；附件上限统一、日期选择器节假日透传、活动流 30→100 分页与 repeat_rule 文案、子对象活动事件同口径；已完成左滑恢复、搜索三态、保存筛选器自定义天数、项目编辑预览卡、分享直建任务、通知完成/推迟后台队列、大列表窗口化加载更多。",
                ),
                e(
                    C::Feature,
                    "Rune 桌面壳 R48–R50：上游追新（b8a1011e57/c5cfdca44d）、外观主题预设（默认墨色 + 5 套 Tauri 预设）、回收站 3s 时停确认、Windows 真窗默认 GPU/Mica 与 ORBIT_RUNE_CPU 回退、>100k 键集分页（上限 200k）、present 趋势门禁与定时探针、900×600 表格横滚、筛选器日期选择器/热力图月份刻度/减少动效/高对比度/文本缩放与 20k/50k/100k/交互/呈现性能复验。",
                ),
                e(
                    C::Feature,
                    "NSH 与 GPUI 桌面壳对齐收口：NSH 第 21 轮升级最新 nightly（f82061a）完成同步进度/项目撤销闭环与生产复验；GPUI 第 38/39 轮完成日历五档 1:1、设置全窗模态与 Esc 拦截、详情写后刷新、日历开始日期拖拽、列表排序、表格跨时刷新/统计切年等交互审计修复与性能长尾。",
                ),
                e(
                    C::Fix,
                    "CMP 数据语义与性能修复：重复引擎结束日/次数与提醒真实时间差平移对齐 core、CSV/ICS 跨端兼容、子任务搜索、云合并远端 ID 重映射、恢复任务解绑已删项目、明文导出剔除回收站任务关联轨迹；派生索引 @Volatile 整体发布、单落盘 worker、batchUpdate/batchSetDone 单趟、CSV 哈希索引、搜索 top-K、日历/侧栏热路径单遍与缓存。",
                ),
                e(
                    C::Chore,
                    "CMP 发版/性能门禁硬化：cmp-mobile --record 强制 --gate、精确 CMP 包名、--expect-version/--expect-code 校验、warm p95 阈值、adb 失败 fail-closed、--self-test 14 项；发布先传安装包/校验和后传 latest-cmp.json 并远端复核；release-readiness 8 项精确负向变异与基线版本绑定；version-monotonic fail-closed；release-rollback SemVer 数值排序与上一版资产哈希复核（13 项）；Gradle wrapper/ktlint SHA-256 固定与 CI 性能模拟器门禁。",
                ),
                e(
                    C::Chore,
                    "发版版本 0.1.5 集中归档：十一处版本清单与四个 Cargo.lock 同步至 0.1.5（Android versionCode 11 / pubspec build 11），CHANGELOG.md / core data.rs / CMP AboutContent 三处更新日志同源并补第三十二轮 CMP 收尾；文档链（README/RELEASE/PARITY/ADR 0020/对齐报告）同步。",
                ),
            ],
        ),
        v(
            "0.1.4",
            "2026-11-28",
            "桌面稳定性修复：关窗驻留超过 5 分钟（主窗被空闲回收销毁）后再点托盘或双击图标会卡死主线程——窗口建出来却不显示、托盘完全无响应，且每双击一次 exe 就多一个卡在同步消息上的僵尸进程；唤起改投递到事件循环上下文执行，从根上消除窗口过程内重建窗口的死锁，另加二次实例启动看门狗与主线程心跳留痕。顺带把到期提醒卡从常驻改为 10 秒自动收",
            vec![
                e(
                    C::Fix,
                    "桌面关窗驻留回收后主窗建出来却打不开：唤起入口原在窗口过程（托盘 / 单实例 WM_COPYDATA / 热键 WndProc）里同步重建主窗，tao 此刻不在事件回调内，窗口几何变化产生的 Moved/Resized 被内联派发、与 window-state 插件的 restore_state 互斥量互等 → 主线程卡在 futex 上永不返回（托盘从此无响应，每双击一次 exe 多一个卡在同步 SendMessage 的僵尸进程）；唤起改为「工作线程 → run_on_main_thread」投递到事件循环上下文执行，窗口事件走排队而非内联",
                ),
                e(
                    C::Fix,
                    "二次实例不再卡死：单实例插件在 Windows 用同步 SendMessageW 转交 argv（无超时），首实例主线程无响应时新进程既不启动也不退出；新增启动看门狗（30s 未完成 setup 且首实例 IsHungAppWindow + 1s WM_NULL 探测双条件确认卡死才结束它并重新拉起，判不出来只留痕不误杀）与主线程心跳（连续 20s 无响应写 crash.log，供后续排障）",
                ),
                e(
                    C::Fix,
                    "桌面到期提醒卡改为停留 10 秒自动收：此前 duration 为 Infinity 常驻，一直压在右上角挡标题栏；悬停/按在卡上时暂停计时不打断操作，到点自动收时补清理僵尸登记项",
                ),
                e(
                    C::Fix,
                    "冷启动 8s 兜底 show 不再重弹用户自己刚关掉的窗口：此前启动 8s 内关窗会被兜底重新弹出，且窗口重新可见会让空闲回收排程误判「用户在用」而取消",
                ),
            ],
        ),
        v(
            "0.1.3",
            "2026-11-27",
            "双端能力对齐与一批数据一致性修复：移动端列表状态筛选改多选（对齐桌面 #118），移动端「检查更新」可在应用内下载并安装 APK（未授权/失败回退发布页）；桌面修复关窗驻留过久后托盘/通知唤起窗口停在后台打不开、详情「添加提醒」缺相对截止档；数据层收口同步 push 快照误记已消费、v2 备份导出跳行/重复、ICS 导出往返退一天、统计热力图与小组件日界、节假日跨年写入失败等缺陷。含一次增量迁移（0003：补同步表 uuid 唯一索引与 FTS 活行谓词，存量数据行为不变）",
            vec![
                e(
                    C::Feature,
                    "移动端列表状态筛选改多选：全部 / 未完成 / 待办 / 进行中 / 已完成可多档并选（多档为「或」，空集 = 全部），「未完成」保留为一键选中/取消「待办 + 进行中」的派生快捷档；恰好单档待办/进行中仍走等值谓词，已完成或多档改下推 core status_in（done 兼容 done=1 与 status='done'，未知 status 回落 pending）；逾期置顶段剔除 done、「已完成 N」卡与 Logbook 仅取 done 子集、保存筛选器等值 status 与列表多选取交集",
                ),
                e(
                    C::Feature,
                    "移动端应用内下载并安装 APK：core 清单补 apk_url（按 Orbit_<ver>.apk 资产名拼直链），Android 新增安装通道（未知来源权限检查、授权页跳转、FileProvider + 安装器 Intent）；下载流式化（200ms 进度节流、可取消、截断与非 ZIP 头拒绝、版本串净化），下载完成确认后交系统安装器；未授权/下载失败/拉起失败均回退发布页，仍不轮询、不静默安装、不校验包签名（覆盖安装由 Android 安装器按固定 release keystore 判定）",
                ),
                e(
                    C::Fix,
                    "托盘/任务栏唤起打不开界面：关窗驻留超过 5 分钟（主窗被空闲回收销毁）后点托盘图标或通知正文，窗口重建却停在别的应用后面且不聚焦——统一走 activate_window（show + unminimize + Windows SetWindowPos(HWND_TOP) + AttachThreadInput 绕前台锁 + set_focus），重建分支起守候泵补最大化/置前/聚焦并二次复核；顺带修复重建窗口丢最大化与重建并发防护，唤起链路改 log 落盘（此前 eprintln 在 release 下不可见）",
                ),
                e(
                    C::Fix,
                    "桌面详情「添加提醒」缺相对截止/结束档：新增提醒草稿分支漏传 dueDateMs/endMs，快捷选项不渲染「结束与截止」组，与编辑既有提醒两套行为；补齐同一组上下文并加回归 testid",
                ),
                e(
                    C::Fix,
                    "同步 push 快照只由 pull 写：push 结束不再 update_from_manifest 把本机从未下载过的他端桶指纹与 manifest_epoch 记进 sync_state（否则下一轮 pull 命中假快照跳过，他端数据在本机永久不可见）；代价是本轮自推的桶下次 pull 重下一次（LWW 同版本幂等）",
                ),
                e(
                    C::Fix,
                    "v2 备份导出改键集分页（is_deleted = 0 AND rowid > ? ORDER BY rowid）：原 LIMIT/OFFSET 每页独立读快照，导出期间软删导致跳行、插入导致重复，恢复侧计数不符会整份拒收；游标 rowid 只作分页不进 JSON",
                ),
                e(
                    C::Fix,
                    "迁移 0003：attachments / saved_filters / templates 三张同步表补 uuid 唯一索引（先回填去重再建索引，防同步主键僵尸行复活），四个 FTS *_ai 触发器补 is_deleted = 0 并清理已索引墓碑（同步合并/备份恢复直写墓碑会占 MATCH 名额致存活结果漏命中）",
                ),
                e(
                    C::Fix,
                    "输入边界与解析：repeat_after 增上界 1000（weekly 掩码逐日扫描按 N 线性放大，脏数据可钉死 async 线程）与另两处 as u32 截断钳制；项目分页 offset 用规范化 page_size（page_size=0 时第 2 页起恒返第一页）；CSV 空行跳过改迭代（递归下 20MB 纯换行文件栈深=行数，panic=abort 直接退进程）；迁移 ATTACH 路径单引号转义",
                ),
                e(
                    C::Fix,
                    "日界与缓存：ICS 导出 DTSTART;VALUE=DATE 改取本地日期（原先毫秒→UTC 截前 8 位，东八区本地零点落到前一天，往返一次退一天），导入 unfold 去 UTF-8 BOM（带 BOM 首行识别失败整份解析 0 行）；节假日 created_at 改毫秒、整年替换改 INSERT OR REPLACE（12 月跨年条目被两个年份响应各给一次会整年事务回滚）、自动更新失败也累计 failure_count；统计热力图去掉 NaiveDate→and_utc→local_day_index 往返（负偏移时区整体错一天并丢 12-31），小组件「今天」改明日本地零点（原 now+24h 在 18:00 后把明天任务算进今天）",
                ),
                e(
                    C::Fix,
                    "桌面写路径失败反馈：回顾中心/周回顾统一 toast + errMsg（此前裸 try/finally 或只 console.error），回顾中心改为先写库成功再关向导、周回顾顺延部分失败不再整批标处置；星标撤销白名单字段名 favorite → is_favorite（此前恒不命中、静默不可撤销）；子任务删除与项目拖拽失败补 catch 并重拉真值回滚乐观排序",
                ),
                e(
                    C::Fix,
                    "桌面窗口化视图与跨零点：周回顾/收件箱分诊在看板/日历/四象限/Logbook 下拿到空数组（判据漏 board/calendar，查询 enabled 也漏 calendar），统一 windowedTasks；visibleTasks memo 补 taskReminders/attachmentTaskIds/openSubtaskTaskIds 依赖（「有提醒/有附件/有未完成子任务」筛选此前不重算）；壳层 todayZero 补 60s tick（托盘跨零点后「我的一天」与今日角标停在昨天）",
                ),
                e(
                    C::Fix,
                    "移动端失效链与交互：todo_labels 补 taskLabelProjection（标签改名/改色后列表 chip 不再停在旧色）；节日补写进度层被返回键弹掉后不再误关节日缓存页、ref.invalidate 前判 mounted、CSV 预览 await 后补 mounted、BootGate listenManual 订阅 dispose close、提醒重排进行中请求记 dirty 结束后补跑（此前直接丢弃致漏排）；搜索页区分加载/失败、保存筛选器前 20 条加条数提示、回顾中心按钮档位对齐、子任务「提到顶层」失败不再弹成功",
                ),
                e(
                    C::Fix,
                    "设置页缓存与回读：断开云同步补失效 sync-config（断开不产生 sync-progress 事件，标题栏云图标仍显示已配置）；诊断卡 sync_config 与设置页 sync-config 两份缓存统一 key（保存后诊断卡最长 60s 读旧值）；CSV 导入轮询失败在 finally 回收 job 并清 jobRef；自启回读失败改为「已提交但未核实」而非拿假设值冒充系统真值",
                ),
                e(
                    C::Chore,
                    "开源组件清单对齐真实依赖：补 npm 18 条、Rust 31 条（许可证/仓库取自 cargo metadata 与 node_modules），删跨来源重名的 flutter_rust_bridge 与零使用的 anyhow；新增 perf-metrics/oss-parity.mjs 比对四个 Cargo.toml + package.json + pubspec.yaml 的直接依赖（未登记 / 幽灵条目 / 重名），--gate 缺项即红并接入 CI perf-gate",
                ),
                e(
                    C::Chore,
                    "依赖审计基线：补录 advisory-db 新收录的 RUSTSEC-2026-0545 / 0548（同属 zip 4.6.1 读取路径例外），解除 0.1.2 发版卡点；docs/08 同步告警计数与复跑前置要求",
                ),
                e(
                    C::Chore,
                    "依赖升级与 lock 同步：cookie 0.18.2→0.18.3、url 2.5.8→2.5.9（连带 form_urlencoded）消除 advisory-db 新补录的 RUSTSEC-2026-0594 / 0592，解除 0.1.3 首发 audit 卡点；桌面壳 lock 的 orbit-core 版本与依赖行跟上，bump 脚本与发版一致性护栏改为同时校验",
                ),
            ],
        ),
        v(
            "0.1.2",
            "2026-11-20",
            "持续提醒可按条设置间隔：提醒间隔从写死 5 分钟改为行级可选（1/5/10/15/30/60 分钟），双端表单与详情页可直接调整、设置页提供新建默认值；桌面端修复每次双击 exe 多开一个托盘图标与进程，`--hidden` 自启后唤起主窗不显示。含一次增量迁移（存量行为默认值，语义不变）",
            vec![
                e(
                    C::Feature,
                    "持续提醒行级间隔：todo_reminders.constant_interval_ms（迁移 0002，默认 300000，存量行语义零变化），core 写入侧钳到 [1 分钟, 24 小时]、0/负值回落 5 分钟；到期扫描与顺延、重复任务实例平移、双端推迟与移动后台补齐计划全链路随行传递，点一次推迟不会回落默认档",
                ),
                e(
                    C::Feature,
                    "间隔设置入口：桌面详情/新建抽屉「持续提醒」下新增档位选择，行内徽标与系统通知正文显示真实间隔；移动表单抽屉与详情页「持续」徽标点按给出档位菜单（含关闭持续提醒），未开启时预设指向设置页默认档",
                ),
                e(
                    C::Feature,
                    "默认间隔偏好：桌面 设置 → 待办、移动 设置 → 持续提醒 各加「默认提醒间隔」（本机存储，不随云同步），只作新建初值，不回改已有提醒",
                ),
                e(
                    C::Fix,
                    "桌面端多实例：注册 tauri-plugin-single-instance，第二次启动只把命令行转交首实例并聚焦/重建主窗（含托盘回收后的找回路径），不再多建窗口、托盘图标与提醒/同步/备份守护线程；单实例 key 取包标识，dev 与安装版共用一把锁",
                ),
                e(
                    C::Fix,
                    "自启驻留态唤起不显窗：窗口被空闲回收后重建的 webview 仍读到启动隐藏标志而跳过 show，托盘单击/全局热键/重复双击 exe 统一在重建入口清除该标志",
                ),
            ],
        ),
        v(
            "0.1.1",
            "2026-11-16",
            "计划内视图与移动端图标观感修复：双端新增「先前 / 今天 / 明天 / 稍后」四段计划内视图；Android 自适应图标背景改白底板。无 schema 与同步白名单改动",
            vec![
                e(
                    C::Feature,
                    "计划内视图：全部有截止日期的未完成任务按本地日界分四段，空段不占位、段头带条数与折叠（折叠态本机保存）；取数复用 has_due + done 谓词，无 schema 与同步白名单改动；组内按截止时刻升序、同刻回落拖拽序，不叠逾期置顶段并禁用拖拽重排，视图内新建任务默认截止今天 18:00",
                ),
                e(
                    C::Fix,
                    "移动端启动器图标黑底：自适应图标背景层由全透明改白底板（亮暗同值），启动屏图标背景色随之统一；桌面图标与 assets/app_icon.png 仍为透明底",
                ),
            ],
        ),
        v(
            "0.1.0",
            "2026-11-15",
            "首个版本：本地优先、端到端加密的跨平台待办。桌面与移动共享 Rust 核心，能力大体对齐；条目按 2026-11-15 当前代码全量归并（覆盖 2026-08-23 首个提交起的全部工作），端特有形态（桌面托盘/自动更新安装、移动主屏小组件/生物识别等）在下文分别标注",
            vec![
                e(
                    C::Feature,
                    "任务核心：项目（含文件夹层级、跨层级拖拽改父与父清单聚合）/ 子任务多层嵌套 / 标签 / 评论 / 任务关联 / 六档优先级 / 多提醒 / 开始日期与预计时长 / 完成进度 / 收藏",
                ),
                e(
                    C::Feature,
                    "重复规则：每周几、结束条件、when done 三档 + 每月第 N 个星期 X 高级语义 + 「下次 M月d日」具体日预览 + 完成后自动推进（滚周期留痕可溯源，双端同一入口）",
                ),
                e(
                    C::Feature,
                    "五档视图：列表 / 看板 / 日历 / 表格 / 四象限矩阵，完成历史另走 Logbook 按日分组回看；看板 5 档自定义分组与跨列拖拽改归属，表格补「开始」列与表头排序，视图切换收口为工具栏单钮",
                ),
                e(
                    C::Feature,
                    "日历：月 / 周 / 时间轴 / 年 / 议程多档，按开始或截止日期排布、拖拽改期与时段拾起（多日/多周跨度）、农历/节气/休班徽标与节假日缓存查看（按年补写 + 立即更新）、滚轮翻月翻年；日期选择器与日历共用同一套日格",
                ),
                e(
                    C::Feature,
                    "效率入口：快捷视图（今天/近 7 天等）、NLP v2（时刻/时长/重复 + chips 逐项取消）、Ctrl+K 全局搜索（FTS5 + 拼音/首字母）、Ctrl+P 命令面板、? 快捷键面板、桌面 Alt+Shift+O 全局捕捉；桌面规划今天（三阶段可撤销 + 作息偏好）、收件箱分诊、项目回顾中心与周回顾",
                ),
                e(
                    C::Feature,
                    "批量与撤销：shift 区间多选 + 批量改期/优先级/项目 + Ctrl+Z 全局撤销（含详情单字段编辑）+ 删除 5s 撤销窗口；逾期区一键顺延、已完成折叠与页头进度线/未完成计数",
                ),
                e(
                    C::Feature,
                    "任务资产：任务模板、14 键保存筛选器构建器与编辑、一键复制任务（含子任务）、子任务转独立任务、项目归档与颜色、回收站软删墓碑 → 恢复/彻底删除/TTL 清理（彻底删除与清空同样可撤销）",
                ),
                e(
                    C::Feature,
                    "附件：内容寻址 + 端到端加密同步，桌面拖放直添 / Ctrl+V 粘贴截图 / 行内缩略图 / 应用内预览，大附件分片断点续传、未使用附件与云端孤儿清理",
                ),
                e(
                    C::Feature,
                    "提醒与通知：双端每日摘要、持续提醒、结束时提醒与相对档；桌面系统通知 10/30/60 分钟推迟 + 点击直达 + Windows 计划 Toast/AUMID/通知历史；移动后台闹钟 + 通知推迟/完成按钮 + 通知历史页",
                ),
                e(
                    C::Feature,
                    "移动端系统存在感：Android 主屏小组件 / 快捷设置磁贴 / 图标角标 + 静态快捷方式 / 系统分享接收 / 生物识别解锁（属手机主屏能力，不是 Windows 桌面端能力）",
                ),
                e(
                    C::Feature,
                    "可回看轨迹：通知历史中心 + 任务活动日志（变更集、子任务/评论/关联/提醒/附件独立轨迹、重复规则单条快照）+ 同步冲突记录字段级差异与一键恢复 + 同步历史与账本（终态自动刷新）",
                ),
                e(
                    C::Feature,
                    "安全：SQLCipher 本地加密库 + 主密码 + 移动端生物识别解锁；云同步 AES-256-GCM 端到端加密（密钥不出本机、PBKDF2 600k 强度下限 guard）、密钥方案 v2 / rekey 与密钥包导入导出",
                ),
                e(
                    C::Feature,
                    "云同步：WebDAV / S3 兼容存储两档引擎（阿里云 OSS 为 S3 方言，非第三协议），表级分桶差量 + 单一清单 CAS + 墓碑整行快照，单行编辑只重传 1 个分桶，进入/退出应用强制同步、变更后防抖推送、协作式取消与确定性失败指数退避、首轮「全量比对」提示",
                ),
                e(
                    C::Feature,
                    "同步诊断：页头云状态（同步中/成功/失败 + 悬浮详情 + 点击立即同步）、同步历史真实耗时与「拉取/推送 N 项」口径、历史按类型筛选、应用内诊断快照与日志入口、DEV 测试数据生成器（300/1200/5000）",
                ),
                e(
                    C::Feature,
                    "备份与数据出口：本地/云端全量备份单入口（云端为准）+ v2 帧式流式打包/上传 + 恢复预览与两段式确认/5s 时停 + `.orfullsync` 加密包（遗留 `.orsync` 读兼容）；导入进度/取消与硬上限；CSV（orbit/Todoist/TickTick 预设）/ICS（VTODO）导入，CSV/JSON/ICS/明文导出",
                ),
                e(
                    C::Feature,
                    "统计面板：完成热力图（按年视图 + 年份切换）、连续完成天数、项目/优先级/星期分布条；项目维度按 project_uuid 聚合，换机重同步后跨端结果可比；节假日数据层与日历徽标",
                ),
                e(
                    C::Feature,
                    "移动端（Flutter + FRB）：与桌面共享 Rust 核心，八模块可配置底栏（启停/排序/落盘、最多 4 页签 +「更多」面板、纯图标 + 页顶预览、横滑换段与跨段拖拽），首模块「视图」页头点选切快捷视图；返回统一回上一个操作页面，仅无上一页才退系统桌面",
                ),
                e(
                    C::Feature,
                    "移动端页面：列表 / 详情 / 表单 / 日历 / 统计 / 搜索 / 侧滑手势 / 长按拖拽重排 / NLP 输入 / 通知历史与冲突记录页；ICS 导入、提醒相对档、静态快捷方式、密钥治理与附件缩略图齐备",
                ),
                e(
                    C::Feature,
                    "移动端设计体系：flutter_miuix 1.3.0 组件主体 + OS4 玻璃形变弹层（页头菜单/锚定菜单/快速添加六档）、所有底部弹层浮起圆角卡片、OrbitDropdownPreference 就地档位选择、OrbitToast 顶部轻提示（动作恒贴右）；AlertDialog 清零，详情页评论 3 条 / 历史 9 条限高预览、危险操作 5s 时停",
                ),
                e(
                    C::Feature,
                    "桌面常驻与外观：托盘 + 关窗驻留 + 托盘快速新建、开机自启动（--hidden 静默驻留）、窗口回收、窄窗侧栏自适应、自绘标题栏 + Mica、主题三态 + 10 色预设/自定义 HEX、字号字重",
                ),
                e(
                    C::Feature,
                    "关于与更新：更新日志（双端同一份 Rust 数据源，列表 + 原地详情）、开源许可与开源组件清单（按端收窄）、手动检查更新；桌面完整走下载 → 验签 → 安装重启（失败可复制 Release 链接），移动只到版本比较 + 打开发布页（不下载、不静默安装）",
                ),
                e(
                    C::Feature,
                    "品牌：全平台统一扁平「C 环 + 对勾 + 轨道」图标，桌面标题栏/解锁页/关于页/favicon 与移动启动器/自适应图标/启动屏/通知小图标/解锁页/关于页同源资产",
                ),
                e(
                    C::Refactor,
                    "性能：双端列表/表格窗口化 + 键集分页（500 条/页、预取 20 行）+ 路由懒加载 + vendor 分包（首屏 chunk 985KB → 63KB）+ 图标字体子集化（5.1MB → 7KB）；逾期置顶段并入虚拟流，万级驻留 76MB → 37MB",
                ),
                e(
                    C::Refactor,
                    "数据层：谓词下推 SQL + 列表通道瘦行 DTO/列裁剪（万级 IPC 体积 -47%）+ FTS5 全文索引 + 软删前缀组合索引 + db-change 表级精确失效 + push 行级增量装载",
                ),
                e(
                    C::Refactor,
                    "流式与内存：全量备份 v2 帧式流式、上传请求体/下载链路零拷贝、同步逐桶流式化、导入流式解析、附件缓存上限、日志 TTL、连接池收紧与 PRAGMA 逐连接、数据库维护一键化；移动端内存门禁与无界容器审计",
                ),
                e(
                    C::Refactor,
                    "移动端动画性能：玻璃形变期冻结背景捕获 / 快照降采样 / 常驻动画暂停、卡面贴合触发件即收层（不等弹簧尾巴）、下拉刷新与骨架屏不再逐帧重录，mobile-jank 帧耗时门禁（5 场景 16.7ms 预算）",
                ),
                e(
                    C::Refactor,
                    "统一口径：双强调色体系（待办蓝 / 主题蓝）、tooltip 主题色底白字、滚动条标准、悬浮提示动作恒贴右、完成态收敛（方角勾选框、已完成整行置灰）、空状态居中与行高/溢出全库排查",
                ),
                e(
                    C::Fix,
                    "云同步多轮系统性探查收口：清单条件写、WebDAV 大附件分片、回收站守卫水位线、附件首传死锁、pull 漏拉窗口、rekey 后增量全跳、OSS 条件 PUT、Endpoint 不可见字符/残缺配置误报网络错误、STS 会话令牌未过桥",
                ),
                e(
                    C::Fix,
                    "端到端同步修复：首次全量恢复丢失软删行（墓碑带整行快照）、统计 project_uuid 跨端可比、冲突计数只算真并发且与留档一一对应、同步历史耗时恒 0.0s 与「项/行」计数口径、终态自动刷新诊断卡",
                ),
                e(
                    C::Fix,
                    "上线阻塞与本地链：首同步补传 crypto/config、Android release 补 INTERNET 权限、SQLCipher 多连接 PRAGMA 逐连接注入、KeyMismatch 恢复引导、Windows 通知 AUMID、附件预览 blob 泄漏、桌面启动「窗口不显示/进程直接死」三层收口",
                ),
                e(
                    C::Fix,
                    "移动端交互修复：提醒推迟落库、撤销浮层到期自动收、多选崩屏与逾期行重复、长按拖拽误弹菜单、日历翻月错位、快速添加开菜单时输入法先收再弹、侧滑方向锁、确认弹层安全区空白、占位文字叠输入",
                ),
                e(
                    C::Fix,
                    "桌面交互修复：看板列滚动条越拖越短、全视图行内右键菜单懒挂载（p95 帧间隔 33.3 → 16.7ms）、看板拖拽拆薄订阅（83 → 16.7ms）、热力图年份切换尺寸跳动、日历/表格表头同步、勾选框热区与完成态统一",
                ),
                e(
                    C::Chore,
                    "质量门禁：CI 四 job（web / rust-core / flutter-mobile / perf-gate）+ FRB codegen 一致性 + bridge-parity 双端命令配对 + 内存门禁（无界容器审计 / 增长曲线 / 操作探针）+ Playwright 冒烟 / vitest / cargo test / flutter analyze+test / 同步故障矩阵",
                ),
                e(
                    C::Chore,
                    "发布工程：版本单一来源与 pnpm bump、tag 触发三平台 + APK 流水线、latest.json 单点合成与签名校验、发版一致性护栏（五处清单 + 两份更新日志）、应用内更新日志收口到 Rust 核心（桌面/移动同一份）",
                ),
                e(
                    C::Chore,
                    "仓库卫生与测试稳定性：测试夹具与文档举例去蓝本化、e2e 并发钉死（CI 2）与慢用例显式标时、拼音索引白名单只留实际建表的 todo_*（删 13 个死分支）、移动测试种子任务截止改纯日期（修时间轴空态随跑测时刻漂移）、Android 系统页图标黑底归因 ROM 并保持透明底（ADR 0004）",
                ),
                e(
                    C::Chore,
                    "文档体系：AGENTS.md 单一真相源、docs/01-17 编号文档、ADR 0001-0007 / 0010-0013、性能/内存/云同步专项审查与端到端测试报告",
                ),
            ],
        ),
    ]
});
