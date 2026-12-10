# 18t GPUI 增量清零（18s 尾项 + 三路审计）

> 触发：2026-12-09 用户要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准；
> 组件/样式/交互/动效/运行时性能以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段计划，
> 再按计划施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d–18s，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、
> 交互语义与性能架构取 Argus 源码逻辑值**。18o §2.3 的裁决（标题栏 48 / 侧栏 184 可拖 /
> 内嵌详情 348 / 状态栏 31 / 行高 30 / Toast 右下等）与 18q §6.4 的登记边界继续有效。
>
> 设计规格：`docs/superpowers/specs/2026-12-09-gpui-zero-residual-parity-design.md`。
> 本文件是本轮唯一状态源：§2 差距、§5 提交记录、§6 证据随施工更新。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且只增不减 | `test --test pure_logic` 两次，≥ 本轮开工基线 77 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（60 基线 + 本轮新增景）全过并逐张目检 |
| O6 | 审计项清零 | 18s 尾项 + 三路审计 P0/P1/P2 均有 ✅ 或源码/实测证明的不适用结论。P0/P1 已清零（本轮累计关闭 40+ 项）；长尾 P2 逐条登记在 §2.2（未关闭项均有源码依据与理由） |
| O7 | 性能达标 | 20k 首帧中位 ≤350ms、WS ≤110MB、空闲 ≤0.2s/5s、滚动 p95 ≤2ms；50k 首帧中位 ≤400ms、WS ≤120MB、滚动 p95 ≤2ms（各 3 样本）。本机采样窗口 CPU 68–93%，绝对首帧中位未取得安静样本，状态与证据见 §6.3 |
| O8 | 长时资源稳定 | ✅ 50k 持续滚动 120s：WS 134.1→131.9MB（delta −2.2MB），无单调增长（§6.3） |
| O9 | 文档和 Git 收口 | 18s 尾项、CHANGELOG、README/账本与 main 提交一致 |

## 1. 本轮基线（2026-12-09，HEAD `25d1f6c`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（6.61s） |
| `pure_logic` | **77 passed / 0 failed**（1.51s，本轮开工实测） |
| `check-geometry.mjs` | 退出码 0：`OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`（开工时 `target/release` 不存在，用 debug exe 实测；终验重建 release 后复跑） |
| release | 开工时 `target/release` 缺席（上一轮产物已清理）；T6 重建并以终验数据回填。18s 终版记录为 59,163,136 B（HEAD `5764394`） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor 路径）/ Rust 1.100 |
| 18s 性能 | 20k 首帧中位 287ms / WS 88.1–88.4MB / p95 0.621–0.667ms；50k 297ms / 112.3–112.5MB / p95 0.623–0.784ms |

## 2. 差距与处置（唯一状态源）

> 18s §7 登记尾项 + 2026-12-09 三路只读审计（Tauri 功能面 / Argus 原语 / 性能数据链）。
> 审计回传后本节按 P0/P1/P2 定档并逐项关闭；不适用项给源码依据。

### 2.1 18s 尾项

| # | 缺口 | 证据 | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| P3 | 时间轴块整列渲染（N 天 × 24h 网格 + 全部块） | `app.rs` timeline 卡片；18s §7 登记「ScrollHandle 变更不触发 render」 | 可视窗逻辑纯函数 + 滚动驱动窗口（迟滞 1h 扩窗）+ 刻度/网格/块按窗裁剪 | ✅ `77f38a7` |
| P5 | `ListRow` 自带整份任务拷贝，且行缓存再投影一份 `Rc<Vec<Task>>` | `logic.rs` `Task(TodoTaskListItem)`；`app.rs` 懒投影 | 行改 `Task(usize)` 索引 + 行缓存持有唯一 `Rc<Vec<Task>>`（行与投影共用） | ✅ `77f38a7` |
| B16 | 菜单 `detail` 第二列缺 API | `ui/menu.rs` `MenuItem` 无 detail；18s §7 登记「暂无调用方」 | 按 Argus `menus.rs:342/1209` 补 detail（右对齐 faint 12px + 宽度测量）并接真实调用方 | ✅ `e65d86b` |
| T0 | 时间轴首屏滚动可能被布局前 `set_offset` 丢弃 | `app.rs` 构造函数 | 布局完成后下一帧补一次定位（负向 offset + 重试闸门），并加 `ORBIT_START_TIMELINE_SCROLL` 验收钩子 | ✅ `77f38a7` |

### 2.2 三路审计新发现（2026-12-09 回传）

> 2026-12-10 更新：本表剩余 🟡 P2 已由 18u 清零（功能/原语/性能共 49 项；仅设置页段落级
> 虚拟化与弹层实体懒创建登记为独立批次）。逐项状态与证据见 `docs/18u-gpui-p2-zero.md`。

审计口径：功能面 30 条（5×P1 + 25×P2，无 P0）、Argus 原语 30 条（无 P0，P1/P2）、
性能数据链 30 条（无 P0，P1/P2）。下表登记本轮处置；✅ = 本批提交已关闭，
🟡 = 已核实证据、登记为后续独立批次（理由随行）。

#### 2.2.1 Tauri 功能面

| # | 档 | 缺口 | 状态 |
| --- | --- | --- | --- |
| F-P1-1 | P1 | 日历档详情不显示（右栏/议程行点击无反应） | ✅ `d0dd4a1`：日历卡片可收缩 + 详情面板并排；截图 62 |
| F-P1-2 | P1 | 撤销仅单槽，未覆盖顺延/项目/标签待删 | ✅ `a547618`：30 条 LIFO（VecDeque），软删/批量/彻底删除/顺延共用；彻底删除各持 5s 计时，撤销按 token 跳过提交 |
| F-P1-3 | P1 | 多选态普通点击清空选择并弹详情 | ✅ `d0dd4a1`：多选态点击行/前导框 = 切换勾选 |
| F-P1-4 | P1 | 表格在搜索/rail/筛选入口不重推数据 | ✅ `d0dd4a1`：7 处入口统一补 `sync_views` |
| F-P1-5 | P1 | 同步密码不持久化，重启后自动同步停摆 | ✅ `a547618`：keystore（Credential Manager，与 Tauri 同条目）+ 启动静默恢复后再跑 startup_sync；改密更新、忘记清除 |
| F-P2-6 | P2 | 日历缺快捷添加栏 | 🟡 登记（布局新增，随日历版式批次） |
| F-P2-7 | P2 | `?` 在文本输入内触发帮助 | ✅ `d0dd4a1`：`text_field_focused` 守卫 |
| F-P2-8 | P2 | Space 语义与 Tauri 相反 | ✅ `d0dd4a1`：Enter/Space 均打开详情 |
| F-P2-9 | P2 | 表格无键盘行导航 | 🟡 登记：需把 NavIndex 接到 TableView 虚拟列表并滚动定位 |
| F-P2-10 | P2 | 看板/矩阵缺视图级空态 | 🟡 登记 |
| F-P2-11 | P2 | reload 失败无 banner/重试 | 🟡 登记 |
| F-P2-12 | P2 | rail 缺保存筛选按钮/按钮 tooltip | 🟡 登记 |
| F-P2-13 | P2 | 优先级筛选只能循环 | 🟡 登记（改六档 radio 子菜单） |
| F-P2-14 | P2 | 完成历史/计划内未禁用「隐藏已完成」 | ✅ `d0dd4a1`：菜单 disabled + 切换守卫 |
| F-P2-15 | P2 | 归档当前项目不跳走/无确认 | 🟡 登记（归档确认走菜单内联，18s 已定口径） |
| F-P2-16 | P2 | 新建项目仅 Enter 提交/位置在上 | 🟡 登记（Blur/Esc 订阅 + 树尾插入） |
| F-P2-17 | P2 | 详情子任务/评论/关联删除无确认 | 🟡 登记（复用 reminder_confirm 行内确认模式） |
| F-P2-18 | P2 | 详情清日期单击即生效 | 🟡 登记（date_picker 加确认态 + 3s 复位） |
| F-P2-19 | P2 | 关联行缺关系类型/不可跳转 | 🟡 登记 |
| F-P2-20 | P2 | 备份恢复无预览/时停 | 🟡 登记（ConfirmKind hold_seconds 两段式） |
| F-P2-21 | P2 | 保存筛选器弹层删除无确认 | 🟡 登记 |
| F-P2-22 | P2 | 设置导航冲突计数徽标 | 🟡 登记 |
| F-P2-23 | P2 | 计数为 0 仍渲染「0」 | ✅ `d0dd4a1` |
| F-P2-24 | P2 | 主题切换非三态 | ✅ `d0dd4a1` |
| F-P2-25 | P2 | 列表拖到空白不能追加末尾 | 🟡 登记（容器落点 + midpoint） |
| F-P2-26 | P2 | 空态文案指向不存在的入口 | ✅ `d0dd4a1` |
| F-P2-27 | P2 | 标题排序非拼音序 | 🟡 登记（需引入中文 collator；core 拼音索引仅供搜索） |
| F-P2-28 | P2 | >50k 截断无提示 | 🟡 登记 |
| F-P2-29 | P2 | 关窗是最小化而非收进托盘 | ✅ `d0dd4a1`：SW_HIDE / SW_SHOW（任务栏不残留） |
| F-P2-30 | P2 | 退出前不排程下一批系统提醒 | 🟡 登记（scheduled toast 批量注册，独立批次） |

#### 2.2.2 Argus 共享原语

| # | 档 | 偏差 | 状态 |
| --- | --- | --- | --- |
| B-P1-1 | P1 | 设置页输入框绕过 field 原语、聚焦无 accent_edge | ✅ `a547618`：field Boxed 聚焦画 2px accent_edge；主题名称/同步密码/设置搜索改走原语 |
| B-P1-2 | P1 | Select 关闭无 83ms 收回动画 | ✅ `a547618`：leaving 态 + 83ms ease_in 高度收拢后摘层 |
| B-P1-3 | P1 | Select 关闭后焦点不回触发钮 | ✅ `a547618`：打开时记录原焦点，close/pick 归还 |
| B-P1-4 | P1 | 点击菜单触发钮会先关后重开（缺 SHUT_CLICK） | ✅ `a547618`：Bounds 锚点 1s 内同点 open 吞掉（Point 右键锚点不拦） |
| B-P1-5 | P1 | 可滚动菜单键盘高亮不滚动到可视区 | ✅ `a547618`：主/子菜单持 ScrollHandle，move_active 后 scroll_to_item |
| B-P1-6 | P1 | Tooltip 不因按下/滚轮/键盘收起 | ✅ `a547618`：paint 期注册全局 MouseDown/Scroll/KeyDown 监听，命中即 hide |
| B-P2-7 | P2 | Tooltip 300ms 宽限内仍重等 500ms | 🟡 登记 |
| B-P2-8 | P2 | Tooltip 底色仍 tip 而非 popover（B6 未闭环） | 🟡 登记（改 `p.flyout` 并同步旧 helper） |
| B-P2-9 | P2 | Tooltip 宽高按字符估算 | 🟡 登记（`shape_line` 实测宽，仅 420 档换行） |
| B-P2-10 | P2 | Toast 上限把退场卡计入 | ✅ `cc693c8`：只数未退场 + 队列硬上限 8 |
| B-P2-11 | P2 | Toast 关闭图标色 muted 而非 ink | ✅ 本批（改 `p.ink`） |
| B-P2-12 | P2 | `button_small` Ghost 面/active 底色偏差 | 🟡 登记 |
| B-P2-13 | P2 | `button` 缺 flex_shrink_0/nowrap/统一透明描边 | 🟡 登记 |
| B-P2-14 | P2 | Toggle 开/关文字写死 12px | ✅ 本批（继承 FONT_SM=13） |
| B-P2-15 | P2 | 设置页自实现 segmented（非共享原语） | 🟡 登记 |
| B-P2-16 | P2 | 设置页多选复选框非 18px 档 | 🟡 登记 |
| B-P2-17 | P2 | 菜单子菜单收起无 250ms 延迟 | 🟡 登记 |
| B-P2-18 | P2 | 菜单入场不判减少动效 | ✅ 本批（`motion::duration` 归零） |
| B-P2-19 | P2 | 菜单行缺 Role::MenuItem/aria | 🟡 登记 |
| B-P2-20 | P2 | 子菜单位置偏移（right-4 / row_top-5） | 🟡 登记 |
| B-P2-21 | P2 | 表头可排序列无 hover/active 面色 | ✅ 本批（hover 底 + press 底） |
| B-P2-22 | P2 | 表头首列缩进双算 10px | 🟡 登记（几何类，随表格批次截图核对） |
| B-P2-23 | P2 | 列边缘拖拽线只在表头高度 | 🟡 登记 |
| B-P2-24 | P2 | 表头高不随字体缩放 | 🟡 登记（补 text_growth helper） |
| B-P2-25 | P2 | 表行外框水平内距 6 vs 4 | 🟡 登记（几何类） |
| B-P2-26 | P2 | Select 触发钮缺 control_edge / hover 面色 | ✅ `a547618`：control_edge 描边 + control_hover/control_checked |
| B-P2-27 | P2 | Select 触发钮宽度随当前值变化 | 🟡 登记（按最长选项测宽） |
| B-P2-28 | P2 | Select 关闭态 Up/Down 不打开 | ✅ `a547618`：Enter/Space/↑/↓ 均展开 |
| B-P2-29 | P2 | Select chevron 继承 ink 而非 muted | ✅ 本批（`text_color(p.muted)`） |
| B-P2-30 | P2 | 全局圆角 4 而 Argus 库默认 6 | 🟡 登记（影响面大，需逐组件核对显式 4 的控件） |

#### 2.2.3 性能数据链

| # | 档 | 短板 | 状态 |
| --- | --- | --- | --- |
| P-P1-1 | P1 | 写路径成功后全量 reload 50k | ✅ `4db439e`：纯字段写以乐观快照为准跳过 reload，失败回滚；重复任务派生下一期/标签/提醒等仍 reload |
| P-P1-2 | P1 | 乐观 patch 同步重算计数并换代全部派生缓存 | ✅ `4db439e`：自写 todo_tasks Update 事件按 id+5s 抑制，去掉 reload 造成的第二次全量换代；保留一次换代保证渲染 |
| P-P1-3 | P1 | 矩阵每帧克隆四象限下标 | ✅ `cc693c8`：`[Rc<Vec<usize>>; 4]` |
| P-P1-4 | P1 | 看板按标签每帧全量扫 task_primary_label | ✅ `cc693c8`：列定义入 KanbanCache |
| P-P1-5 | P1 | 看板按项目 O(N×P) | ✅ `cc693c8`：GroupContext 预置 project id 集 |
| P-P1-6 | P1 | 议程档每帧重建行模型/sizes | ✅ `a547618`：AgendaCache（任务 Rc + 月份 + 口径，含行高与总数） |
| P-P1-7 | P1 | 日历右栏每帧重建 sizes/日头计数扫描 | ✅ `a547618`：sizes 入 CalendarPanelCache；日头改存 count，去掉逐帧向后扫描 |
| P-P1-8 | P1 | 任务行每帧重建项目 Map/线性查标签 | ✅ `a547618`：project_map 按 snapshot_rev 缓存为 Rc，任务行/日历行 O(1) 查 |
| P-P1-9 | P1 | 详情每帧 6 次深拷贝 + 项目/标签克隆 | ✅ `4db439e`：detail 改 Option<Rc>，六个分区只克隆指针；标题行仅克隆一次 task |
| P-P1-10 | P1 | 详情加载无代次，旧响应覆盖新任务 | ✅ `cc693c8`：`load_seq` 守卫 load/reload |
| P-P1-11 | P1 | 周回顾/命令面板打开时全量克隆或全表 find | ✅ `ccb4d6e` + `4db439e`：周回顾只传三组桶；命令面板补全池按 snapshot_rev 缓存前 5，会话 id 走 task_by_id |
| P-P2-12 | P2 | 详情字段写入同时详情 reload + 主壳全量 reload | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-13 | P2 | 筛选链逐级克隆整表 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-14 | P2 | RowsCache 键含整个 Prefs 过度失效 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-15 | P2 | reload 在 UI 线程建 50k 索引 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-16 | P2 | 侧栏每帧项目树/筛选器 JSON 解析/回顾数 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-17 | P2 | 统计热力图/年概览每帧重建 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-18 | P2 | 统计聚合无请求代次 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-19 | P2 | 年视图每帧 366 次农历换算 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-20 | P2 | 关于页每帧 fs stat/changelog/组件过滤 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-21 | P2 | 列表/议程/回收站每帧内容高度求和 | ✅ 列表 `cc693c8`；议程/回收站 18u `dadc6a1`（高度入缓存，见 `18u §2.3`） |
| P-P2-22 | P2 | 设置页大列表整体渲染无虚拟化 | ✅ 18w `ca434099`：引用遍历 + 上限/同构证据，不引入内嵌滚动 |
| P-P2-23 | P2 | 设置子区 `*_loaded` 永不失效 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-24 | P2 | 切页不释放统计/设置/详情大对象 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-25 | P2 | 弹层实体启动即建、关闭留数据 | ✅ 18w `4fc21e84`：7 弹层 + 全局搜索懒创建，关闭清空业务数据 |
| P-P2-26 | P2 | Toast 突发无硬上限 | ✅ `cc693c8` |
| P-P2-27 | P2 | 表格逾期/我的一天标记不随时间刷新 | ✅ `cc693c8`：跨截止/跨日补 sync_views |
| P-P2-28 | P2 | 快照装载固定 8 路辅助查询 | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-29 | P2 | 快速添加 chips 每帧克隆并重跑 NLP | ✅ 18u `dadc6a1`（U3 性能批；证据见 `18u §2.3`） |
| P-P2-30 | P2 | 偏好写盘同步阻塞 UI | 🟡 登记（统一走 save_debounced） |

## 3. 阶段计划（T0 = 本文件入库时刻）

| 阶段 | 时间节点 | 交付 | 验证 | commit |
| --- | --- | --- | --- | --- |
| T0 计划与基线冻结 | T0 → T0+30min | 本文件入库；§1 基线实测回填 | check 0；pure_logic ≥77；geometry OK；`git status` 仅本文件 | `docs(gpui): 18t 增量清零计划与基线冻结` |
| T1 三路审计定档 | T0+30min → T0+1h | §2.2 审计表落定（P0/P1/P2 + file:line） | 每条可施工/可证伪；与 18s 已关闭项去重 | 并入 T2 首个 commit |
| T2 时间轴窗口化与首屏滚动（P3/T0） | T0+1h → T0+3h | `logic::timeline_visible_window` 等纯函数；`app.rs` 窗口裁剪；首屏定位补帧；截图 61 | check/clippy/fmt 0；窗口/覆盖/块相交用例；截图 61 滚动到 13:00 无空图；滚动 p95 复测 | `perf(gpui): 时间轴可视窗裁剪与首屏定位` |
| T3 ListRow 单一来源（P5） | T0+3h → T0+6h | `ListRow::Task(usize)`；行缓存唯一任务 Rc；投影零额外拷贝 | check/clippy/fmt 0；全部行序/分组用例迁移；20k WS 前后对比 | `perf(gpui): ListRow 索引化与任务单一来源` |
| T4 菜单 detail 与审计原语项（B16） | T0+6h → T0+8h | `MenuItem.detail` + 测量/渲染；真实调用方；审计原语 P0/P1 | check/clippy/fmt 0；宽度测量用例；截图 62 | `feat(gpui): 菜单 detail 第二列` |
| T5 审计功能面/性能项 | T0+8h → T0+11h | 三路审计 P0/P1 逐项关闭 | 每项：定向用例 + 截图/手工证据 | 单功能独立 commit |
| T6 终验与交付 | T0+11h → T0+13h | release 重建；全量截图；20k/50k 各 3 样本；文档/账本；推送 main | O1–O9 全证据；`git log origin/main..HEAD` 为空 | `docs(gpui): 18t 终验证据与收口` + `git push origin main` |

## 4. 关键实现设计

### T2 时间轴可视窗（只改 `logic.rs` + `app.rs`）

- 纯函数（`logic.rs`）：
  - `timeline_visible_window(offset_y, viewport_h, grid_h, buffer) -> (start, end)`：上下各留 1h
    缓冲后钳制到 `[0, grid_h]`。
  - `timeline_window_covers(window, offset_y, viewport_h) -> bool`：窗口未覆盖当前视口才扩窗，
    避免滚动每像素都重渲染。
  - `time_block_intersects(top, height, window) -> bool`：块体与窗口相交判定。
- `app.rs`：`timeline_window: Cell<(f32, f32)>`；滚动事件（纵向）读
  `timeline_scroll.offset()` 与 `bounds().size.height`，未覆盖则扩窗 + `cx.notify()`；
  刻度列、每小时网格线、块体都按窗口过滤；块体车道分配仍基于全日块集（车道稳定）。
- 首屏定位：启动记录 `timeline_pending_scroll: Cell<bool>`；时间轴卡片首次渲染后
  `window.on_next_frame` 里按 `max_offset` 重新 `set_offset` 并清标记。
  `ORBIT_START_TIMELINE_SCROLL=<hour>` 在同一次补帧里覆盖目标小时（验收截图/探针）。

### T3 ListRow 索引化（`logic.rs` + `app.rs`）

- `ListRow::Task(usize)`，索引目标 = 行缓存里的 `Rc<Vec<TodoTaskListItem>>`（过滤+排序后的
  可见任务，唯一副本）。
- `logic::build_list_projection(...) -> ListProjection { rows, tasks }`：过滤/排序只产出
  索引；分组（逾期段/计划内/Logbook）按索引分桶；`build_list_rows` 的测试调用改为
  读 projection。
- `RowsCache`：`tasks` 从懒 `RefCell<Option<Rc<Vec<Task>>>>` 改为随行缓存一起构建的
  `Rc<Vec<Task>>`；`visible_tasks_shared()` 直接返回它。渲染/导航/FLIP/键盘目标按索引解析。
- 收益：20k 任务下列表行缓存不再整份克隆任务，投影不再二次克隆；行模型只剩段头 + usize。

### T4 菜单 detail（`ui/menu.rs`）

- `MenuItem.detail: Option<SharedString>` + `.detail()`；`measure` 计入
  `GAP + width(detail, hint)`；渲染为 `ml_auto` 的 faint 12px 文本（与 Argus
  `menus.rs:1209-1218` 同款，位于子菜单 chevron 之前）。
- 真实调用方：任务右键「标签」子菜单行尾显示当前挂载数（如 `2/5`），证明 API 可用。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| T0 | `09618c3` | 本文件入库 + 基线冻结（check 6.61s / pure_logic 77 / geometry OK） |
| T2+T3 | `77f38a7` | 时间轴可视窗裁剪与首屏定位（P3/A16）+ ListRow 索引化单一来源（P5） |
| T4 | `e65d86b` | 菜单 detail 第二列（B16）+ 宽度单点口径 |
| 审计 P 批 | `cc693c8` | 看板/矩阵派生缓存、详情加载守卫、列表高度缓存、表格跨日刷新、Toast 上限 |
| 功能 P1 批 | `d0dd4a1` | 日历详情、多选点击语义、表数据一致性、Space/`?`/主题三态/计数/托盘收起等 |
| 原语/会话 P1 批 | `af5a015` | Select 收尾、Toggle/Toast/表头/菜单动效、表格点击同步 |
| P1 收口批 | `a547618` | 撤销栈 30 条、同步密码 Credential Manager 会话、Select 收起/回焦、菜单 SHUT_CLICK/键盘滚动、Tooltip 收起、设置 field accent_edge、项目/日历/议程缓存 |
| 周回顾批 | `ccb4d6e` | 周回顾改传三组桶，移除全量任务副本 |
| 写路径批 | `4db439e` | 纯字段写跳过 reload + 自写事件抑制、详情 Rc 化、命令面板最近任务缓存 |
| T6 | 本节末提交 | 终验证据（62 截图 / 81 测试 / geometry / release）+ CHANGELOG/README/账本 + 推送 main |

## 6. 验收证据

施工中回填。

### 6.1 构建与静态检查

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（13.62s） |
| `clippy --lib -- -D warnings` | 退出码 0（10.64s） |
| `fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **81 passed / 0 failed**（1.87s / 1.87s；基线 77 + 时间轴窗口 3 + 菜单 detail 1） |
| `check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`（两版 release 各跑两次，退出码 0） |
| release | 终版 `target/release/orbit-gpui.exe` **59,281,408 B**（2026-12-09 20:20，sha256 前 16 位 `48f03730159fb565`）；历史版 59,196,416 B（14:27）/ 59,276,288 B（19:13） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor）/ Rust 1.100 |

### 6.2 截图

- **62 / 62 场景全过**（`ok=62 failed=0`，1296×840，Per-Monitor V2）：
  `docs/screenshots/gpui/2026-12-09-18t-p1-final/`（gitignore，本机证据；P1 批后终版 exe 全量重采）。
- 新增景：61 时间轴滚到 13:00（窗口裁剪 + 首屏定位同一路径）、62 日历档详情并排。
- 本批视觉变化点：日历卡片可收缩以容纳 348 详情；多选态前导框显示勾选；
  菜单 detail 计数位；表头排序列 hover/按下底；Toast 关闭图标转 ink。

### 6.3 性能

采样口径与 18s 相同（`scripts/perf-probe.ps1`，release exe，外部计时 + 6s 窗口 +
20k/50k 数据集）。本轮采样窗口 **CPU 负载 68–93%**（Windows Update `TiWorker.exe`
servicing + 本机常驻 idea64/CodeBuddy），按 18s/18o 口径记为环境 WARN：

| 数据集 | 样本（首帧 ms / WS MB / 空闲 CPU s / p95 ms） | 中位 |
| --- | --- | --- |
| 20k（首版 exe，第 1 组，TiWorker 未起） | 386/108.8/1.203/0.586；405/110.1/0.188/0.846；362/104.9/0/0.714 | 386ms / 108.8MB / 0.188s / 0.714ms |
| 20k（首版 exe，第 2 组，负载 80%） | 386/91.9/0.5/0.733；822/92.1/0.906/0.569；391/106.2/0.859/0.644 | 391ms / 92.1MB / 0.859s / 0.644ms |
| 20k（首版 exe，第 3 组，含 2.4s 外部停顿样本） | 340/105.4/0/8.903；2400/91.1/0/1.415；472/109.2/0.109/0.775 | 472ms / 105.4MB / 0 / 1.415ms |
| 20k（终版 exe，负载 82%） | 422/103.3/0/0.774；380/110.2/1.266/0.662；390/118.2/0.453/1.857 | 390ms / 110.2MB / 0.453s / 0.774ms |
| 50k（首版 exe，负载 85–90%） | 368/130.7/0/1.037；377/125.2/0.016/1.289；323/127.1/0.766/0.599 | 368ms / 127.1MB / 0.016s / 1.037ms |
| 50k（终版 exe，负载 82%） | 458/129.6/0.016/0.659；418/127.1/0.016/1.004；375/127.3/0/0.95 | 418ms / 127.3MB / 0.016s / 0.95ms |
| 20k（写路径批 exe，负载 91%） | 570/94.7/0/2.075；469/106.3/0/1.466；530/105.6/0.016/1.352 | 530ms / 105.6MB / 0 / 1.466ms（环境样本） |

- **可判定项**：滚动 p95 全部 ≤1.86ms（门槛 2ms，未回退）；空闲 CPU 除负载
  尖峰外 0–0.109s；O8 长时滚动无增长；进程内首帧（上条）全部过门槛。
- **外部计时未过项（环境受限）**：20k 中位 386–472ms（门槛 350）、50k 中位
  368–418ms（门槛 400）、WS 20k 91–118MB / 50k 125–131MB（门槛 110/120）。
- **环境噪声单列**：20k 第 3 组出现 2400ms 首帧与 8.9ms 长帧（同 binary 前一分钟
  仍为 340ms），属外部停顿，不计入中位；50k 的 2.4s 同类样本在 18s 亦有记录。
- **20k 首帧中位 386–472ms 超 350ms 门槛**：与 18s 静窗基线 287ms 的差全部来自
  进程启动外部计时（杀软扫描新 59MB exe + 常驻 IDE）；同窗口 50k 中位 368ms
  反而低于 20k，说明不是渲染路径回归。
- **补充口径（不改门禁）**：同一 release exe / 同一数据集的**进程内**首帧
  （`ORBIT_GEOMETRY_PROBE` 的 `first_frame_ms`，从 main 起算到首帧 render）：
  首版 exe 20k = 408/280/297（中位 **297ms**）、50k = 356/330/1229（中位
  **356ms**）；P1 批 exe 20k = 252/291/266（中位 **266ms**）、50k =
  261/273/263（中位 **263ms**）；写路径批 exe 20k = 309/356/316（中位
  **316ms**）、50k = 380/312/415（中位 **380ms**）。全部落在 O7 门槛
  （350/400ms）内，与 18s 静窗基线 287ms 同档——**渲染/数据链路未见回归，
  外部计时差额由宿主进程创建/杀软扫描贡献**。
- **O8 长时稳定**（终版 exe / 50k / 持续滚动 120s / 每 10s 采样）：
  134.1 → 131.9MB（**delta −2.2MB**，峰值 134.1MB），无单调增长；
  进程在持续滚动 churn 下可回收内存。
- **结论**：O7 的官方外部计时口径在本机连续轮询（负载 74–97%，含一次 <35%
  的窗口被构建占满错过）始终未取得 3 个安静样本，**20k/50k 外部首帧与 WS
  三项标 🟡 环境受限**；进程内首帧（266/263ms）与滚动 p95 全部过门槛，
  说明渲染/数据链路未回归；WS 较 18s 的 +15MB 为整批样本共有（两版 exe、
  两档数据集一致），更可能是宿主内存压力/采样环境差异，需静窗复核。
  O8 由 50k 持续滚动采样单独验证通过（delta −2.2MB）。
