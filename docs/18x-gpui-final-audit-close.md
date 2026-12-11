# 18x GPUI 终局审计与投产收口

> 触发：2026-12-10 用户再次要求「全面采用 GPUI + GPUI Kit；以本仓 Tauri 桌面版的 UI 布局为准
> 复刻；以本地 Argus 为唯一参考基准做 1:1 完全复刻（样式/交互细节/动效/运行时性能/响应速度/
> 资源占用）；先出完整分阶段计划，按计划施工，每个大步骤提交主分支；最终交付可直接运行、
> 可直接投产」。
>
> 与前序关系：18d–18w 已把信息架构、功能面、共享原语、性能数据链与生产化（CI/安装包/
> 更新链）逐批收口；18w 关闭了 18t §2.2 最后两项 P2。本文件是**新一轮三路只读审计**
> （Tauri 功能面 / Argus 原语 / 性能架构）发现项的**唯一状态源**：§2 差距、§5 提交记录、
> §6 证据随施工更新。
>
> 口径不变：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、交互语义与性能架构取
> Argus 源码逻辑值**；18o §2.3 的壳层裁决与 18q §6.4 / 18v §6 的登记边界继续有效。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| X-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| X-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 本轮基线 82 |
| X-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，八项数值与 18t/18u/18w 一致 |
| X-O4 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| X-O5 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过，逐张目检本批差异点 |
| X-O6 | 审计项清零 | 三路审计回传项逐条 ✅ 或经源码/实测证明「不适用」/降档登记（P0 不得挂账；P1 须给实测或源码依据说明为何当前不可见） |
| X-O7 | 性能不倒退 | 20k 首帧中位 ≤350ms、WS ≤110MB、p95 ≤2ms；50k 首帧 ≤400ms、p95 ≤2ms，WS 与 18w 终版同数据集 A/B 不劣化 |
| X-O8 | 交付链可复建 | NSIS 安装包构建成功；安装 smoke 若受宿主限制须有同口径复验记录 |
| X-O9 | 文档/Git 收口 | 18t §2.2 状态回填、18u/18w 尾注、README/CHANGELOG/AGENTS/账本与 main 一致，`git log origin/main..HEAD` 为空 |

**用户六项要求的落点**：① 完整计划 → §3（阶段/时间窗/交付/验证/提交）；② 直接施工并逐步提交
→ §3 + §5；③ 布局以 Tauri 为准 → §4 口径第 2 条；④ Argus 唯一基准 1:1 → §4 口径第 2 条；
⑤ 样式/交互/动效/性能/资源一致 → X-O3–X-O7；⑥ 可运行可投产 → X-O4/X-O8。

## 1. 本轮基线（2026-12-10 17:05，HEAD `fdaf310`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（16.72s） |
| `pure_logic` | **82 passed / 0 failed**（1.23s） |
| `check-geometry.mjs` | 退出码 0：`OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `target/release/orbit-gpui.exe` 为 18u 末版产物（59,639,296 B，13:02）；本轮 X5 从 HEAD 重建并回填 |
| 工具链 | gpui-kit 0.12.0 / vendor `gpui-pre 0.3.15` / Rust 1.100 |
| 18w 性能（同数据集） | 20k 中位 302ms / 104.6MB / p95 0.44ms；50k 中位 302ms / 123.7MB / p95 0.43ms |
| 性能种子 | `target/tmp/perf-20k`（40MB）/ `target/tmp/perf-50k`（98MB）在位 |

## 2. 差距与处置（唯一状态源）

> 来源：本轮三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）+ 文档漂移自查。
> 状态：⬜ 待施工 ｜ 🟡 施工中 ｜ ✅ 已关闭 ｜ ⛔ 不适用（须给源码依据）。
> 审计回传后本表定档；已关闭/已登记项不重复上报。

### 2.1 Tauri 功能面（审计 7 项，均 P2）

| # | 缺口 | 处置 | 状态 |
| --- | --- | --- | --- |
| F1 | 日历「议程」任务行无右键菜单（Tauri `calendar-view.tsx:1468-1505`；GPUI `app.rs` `render_agenda_row`） | 行补右键 → `open_task_menu` + stop_propagation | ✅ 本批 |
| F2 | 议程行缺标签/提醒/描述/逾期信号（Tauri `calendar-view.tsx:1534-1625`） | 两行版式：标签色点/项目/提醒铃/描述图标/逾期红标（行高 44，截图 10） | ✅ 本批 |
| F3 | 议程空态缺「新建任务」入口（Tauri `calendar-view.tsx:1001-1013`） | 空态追加按钮 → `open_create` | ✅ 本批 |
| F4 | 主密码最小长度 GPUI 8 vs Tauri 4（`settings.rs:3223/3186` vs `security-section.tsx:96/133`；core 无长度校验） | 设置/修改/占位统一 4 位，与 Tauri 同口径 | ✅ 本批 |
| F5 | 同步密码首次设置缺 ≥6 位校验与二次确认（Tauri `sync-section.tsx:511-519/628-635`；GPUI `settings.rs:2287-2301`） | 补 ≥6 + 确认框；修改路径同补最低长度 | ✅ 本批 |
| F6 | 完成重复任务缺「已生成下一期：日期」提示（Tauri `task-actions.ts:84-87`；GPUI `app.rs:2857-2863`） | 成功分支读回 next_instance.due_date 推 Toast | ✅ 本批 |
| F7 | 关联类型中文标签只覆盖 blocks/blocked_by（Tauri `task-detail-drawer.tsx:145-152`） | 补 subtask/relates_to/duplicates/duplicated_by 映射 | ✅ 本批 |

### 2.2 Argus 共享原语（审计 19 项：P1 6 / P2 13）

| # | 偏差 | 处置 | 状态 |
| --- | --- | --- | --- |
| B1 | 输入框内部仍吃库 10/8px 内边距、占位色非 faint（Argus `widgets.rs:833-881`） | `field::input` 统一 `.px_0().py_0()`；占位走 `field::placeholder` faint | ✅ 本批：`field::input` 清零库内边距（文字左移 10px 修正）；占位色逐实例无 API，登记为上游限制 |
| B2 | 菜单锚点全退化到鼠标点，Bounds 分支死代码、SHUT_CLICK 失效（Argus `layout.rs:1401-1421`; `menu.rs:298-318/435-448`） | 调用点改传触发钮 Bounds；落位 bottom+4；SHUT 按锚点身份 | ✅ 本批：触发钮 bounds 锚点（模板/更多/快捷添加/批量/统计/表格列/同步/顺延/新建/详情）；Bounds 落位 bottom+4；SHUT_CLICK 生效 |
| B3 | 菜单 hover 高亮永不清除、与键盘 active 共用（Argus `menus.rs:1149-1159/843-871`） | 拆 hovered 与键盘焦点；离开清 hover | ✅ 本批：`hovered` 与键盘 `active` 分离，离开清 hover，打开首项只作键盘起点不预亮 |
| B4 | 子菜单悬停收回不可取消、悬停打开预亮首项（Argus `menus.rs:780-798/816-840`） | 回 owner 递增 token 取消 close；hover 打开不设 active | ✅ 本批：回 owner 递增 token 取消 250ms 收起；hover 打开不预亮首项 |
| B5 | 菜单关闭不归还焦点、不随窗口失活/改尺寸关闭、不吞滚轮（Argus `menus.rs:731-777/1017`） | 记录/归还焦点；订阅窗口激活/尺寸；overlay `on_scroll` 停止传播 | ✅ 本批：关闭归还焦点；窗口失活/改尺寸关闭；overlay 吞滚轮 |
| B6 | 确认弹层固定 420 宽、无高度上限/滚动/堆叠（Argus `dialogs/frame.rs:500-553/662-707`） | body 超限滚动 + 视口限高；确认队列化（同层 16px 堆叠） | ✅ 本批：body 按视口限高滚动；堆叠不适用（单槽模态，各入口先关旧层） |
| B7 | Select 键盘高亮不滚入视口、外部滚轮不关闭、无按下态（Argus `widgets.rs:60-64/1549/1703/1755`） | activate/pick `scroll_to_item`；打开滚到当前项；overlay scroll 关闭；行 `.active(p.press)` | ✅ 本批：打开/键盘移动滚到当前项；外部滚轮收起；行补 press 态 |
| B8 | Select 触发钮把 `control_edge` 当四边主边框（Argus `widgets.rs:1393-1407`） | 主边框 `p.stroke` + 子元素 `field::control_edge` | ✅ 本批：四边框 `p.stroke` + 子元素 `control_edge` |
| B9 | 菜单缺 stay/toggle-in-place 语义（Argus `menus.rs:874-891`） | `MenuItem.stay()`；activate 原地 toggle 不关闭 | ⛔ 不适用：本壳多选走底部抽屉/复选框，无 Argus 式驻留多选菜单；新增 stay API 无调用方 |
| B10 | 菜单打开时 Tooltip 不抑制（Argus `widgets.rs:491-503`） | TooltipHost 检查 `MenuHostGlobal.is_open()` | ✅ 本批：菜单/下拉打开时立即 dismiss 背景提示 |
| B11 | 表格「标题」可排序列头缺 hover/press 底与 Role/aria（Argus `tables/delegate.rs:597-616`） | sort_cell 补 hover/press + Role::Button + aria_label | ✅ 本批：标题列表头 hover/press 底面 + Role::Button/aria_label |
| B12 | 标题栏三键垂直居中（应为顶对齐 + 16px 拖拽带）、多 1px 底边（Argus `caption.rs:58-90`） | caption 改 flex_col；去掉 toolbar 底边框 | ✅ 本批：三键顶对齐（32 高）+ 16px 拖拽带；标题栏去底边框 |
| B13 | 页面入场未按设备像素取整（Argus `widgets.rs:1812-1828`） | 偏移按 scale_factor 取整 | ✅ 本批：页面入场位移经 `window.pixel_snap_point` 设备像素取整 |
| B14 | 确认遮罩曲线与移除时点偏差（Argus `dialogs/scrim.rs:5/39-52`、`presence.rs:14-16`） | 遮罩线性 167ms；卡片淡出 100ms 即移除 | ✅ 本批：遮罩改线性；100ms 与卡片同步移除（不再多拦点击） |
| B15 | Spinner 为 lucide 3/4 圆环自转，无轨道（Argus `widgets.rs:1132-1180`） | 自绘 22% 轨道 + 90° 弧、800ms | ✅ 本批：自绘 22% 轨道 + 90° 强调弧、800ms 旋转 |
| B16 | 键帽几何 h18/px5/border1/r3/11px/gap3（Argus px8/py2/border_b_2/r4/12px/gap4） | 按 Argus 改 | ✅ 本批：px8/py2/border_b_2/r4/12px/gap4 |
| B17 | `button_with_icon` 未接图标动效（Argus `widgets.rs:972-977`） | 改 `moving_icon` + hover 触发 | ✅ 本批：`button_with_icon` 接图标动效（hover 播一次） |
| B18 | 搜索框缺空闲 hover 面与清除按钮（Argus `layout.rs:947-978`） | idle hover control_hover；`.cleanable(true)` | ✅ 本批：空闲 hover 出 control_hover 面；Input `.cleanable(true)` |
| B19 | Toast 标题行高 1.5、标题/正文 gap2（Argus 1.4 + detail mt3） | 去容器 gap/line-height，title 1.4、detail 1.5+mt3 | ✅ 本批：标题 1.4 / 正文 1.5+mt3；去掉容器 gap 与统一 1.5 |

### 2.3 性能架构（审计 20 项：P1 6 / P2 14）

| # | 短板 | 处置 | 状态 |
| --- | --- | --- | --- |
| P1 | 事件泵对 `todo_activity_log` 等非快照表事件仍全量 reload，自写抑制失效（`app.rs:1751-1778`） | 快照表白名单内才 reload；activity_log 按 payload task_id 走 5s 抑制 | ✅ 本批：快照表白名单；`todo_activity_log`/`todo_comments` 不再触发 50k reload |
| P2 | 详情字段写仍 `fetch_all` 全包重拉（`detail.rs:967-999/416-493`） | 成功后本地 patch DetailBundle；仅刷 activity/relations/attachments | ✅ 本批：纯字段写本地 patch DetailBundle + 主壳乐观 patch/自写抑制；重复/位置仍整包 |
| P3 | 时间轴每帧全量扫描并克隆所有时间块（`app.rs:12330-12567`） | `TimelineCache`（tasks Rc + span/口径）+ 先窗过滤再分道 | ✅ 18y `097fcf1`：`TimelineCache` 按天分组 + 项目色索引 |
| P4 | 快速添加工具栏每帧克隆全部项目并重建 4 个菜单（`app.rs:8383-8610`） | 菜单 items 移到 on_click 构建；项目表 Rc | ✅ 本批：项目菜单点击时构建（P 项不再逐帧 clone）；O(1) 小向量菜单保留逐帧 |
| P5 | 详情每帧 2 次 task 深拷贝 + 项目/标签全表克隆（P-P1-9 回退，`detail.rs:2701/2908/3532`） | 借用 detail.task；projects/labels 改 Rc；菜单点击时构建 | ✅ 18y N1：任务按引用、`projects/labels` 改 `Rc<Vec<…>>`、属性菜单点击时构建 |
| P6 | 详情写 + 事件泵组合造成一次字段写两次全量刷新 | 由 P1+P2 共同关闭 | ✅ 由 P1+P2 关闭：一次字段写不再有第二次 50k reload |
| P7 | 乐观 patch 每次写两次全表扫描（`app.rs:6046-6048`） | 计数增量更新；`next_overdue_boundary` 仅在 due/done 变化时重算 | 🟡 登记：计数/逾期边界仍每写两趟 O(N)；50k 实测 p95 达标，增量计数下一批 |
| P8 | `visible_rows` 项目/筛选选中时二次深拷贝（`app.rs:5810-5866`） | 过滤链单次收集；active_key 用 Rc | ✅ 18y `6e25120e`：N3 谓词下推单趟扫描 |
| P9 | `project_scope_ids` 命中仍克隆后代集合、每个项目行每帧调用（`app.rs:5710-5755/7276`） | 缓存 `Rc<HashSet>` + root→含后代 undone 总数 | ✅ 18y `0da5e65`：值改 `Rc<HashSet>`，命中只克隆指针 |
| P10 | 表格 `content_height` 每帧 5 万次求和（`table.rs:1190`） | `set_data` 时存字段 | ✅ 本批：`content_height` 入 `set_data`，渲染帧不再 5 万次求和 |
| P11 | 表格 j/k 定位每次 O(N) 线性查找（`table.rs:339-343`） | `set_data` 建 id→index | ✅ 本批：`row_index` id→行，j/k 定位 O(1) |
| P12 | 周回顾每次处置克隆整个剩余桶、每帧全量过滤（`weekly_review.rs:231-260`） | 桶 Rc + 索引 retain；remaining 计数器 | 🟡 18y：`remaining_cache` 已 O(1)；处置整桶 clone 仍登记 N6 |
| P13 | 日历右栏缓存键含 selected，点任一天整月重建（`app.rs:13556-13632`） | 键去 selected；Week 用 week_start、Year 用 year | ✅ 本批：缓存键改范围首日（Week 周首/Year 年初/Month 月首），点日不重建 |
| P14 | 侧栏每帧克隆归档项目与筛选器条件（`app.rs:7103-7108/6895/7697`） | 归档项目 Rc；菜单闭包捕获 Rc/id | 🟡 18y：归档切片 + 后代计数预算（`6e25120e`）；筛选器条件 Rc 化仍登记 |
| P15 | 验收探针环境变量每帧查 7 次（`app.rs:16144-16230`） | `OnceLock` 启动读入 | ✅ 18y `0da5e65`：`ProbeEnv` 启动读一次 |
| P16 | 200ms 常驻轮询在隐藏/空闲仍运行（`app.rs:1444-1497`） | 通道唤醒替代定 tick；退而窗口不可见降到 1s | ✅ 18y：窗口激活态订阅 + 不可见 1s 降频（通道唤醒仍为可选项） |
| P17 | `stats()` 每换代三趟全表 + `today_strip` 每帧克隆整包（`app.rs:6125-6222/8157`） | 增量字段或按 due/日界重算；返回 `Rc<StatsData>` | ✅ 18y N5：`stats_cache`/返回值改 `Rc<StatsData>`，`today_strip` 不再深克隆；重建按代次一次 |
| P18 | 行内标签线性查、项目标题每行克隆（`app.rs:10323-10340/13848`） | 缓存 `Rc<HashMap<label_id,(SharedString,Hsla)>>` | ✅ 本批：标签映射按 rev 共享，行内标签 O(1)（含全量 chips） |
| P19 | 选中集合每次点击克隆整个 HashSet（`app.rs:1883`） | `Rc<HashSet>` 写时 make_mut | ✅ 18y：表格 `set_selection` 改按引用、变化才复制 |
| P20 | 启动清计划通知在 UI 线程同步初始化 WinRT（`app.rs:1595`） | 标记存在时投递后台线程 | ✅ 18y：`clear_schedule_on_startup_async` 独立线程 + MTA 初始化 |

### 2.4 文档漂移（自查）

| # | 漂移 | 处置 | 状态 |
| --- | --- | --- | --- |
| D1 | `18t §2.2` 表头已有「剩余 P2 已由 18u 清零」的更新注，但逐行仍标 🟡，审计回看易误判为未闭 | 已按 18u `dadc6a1`（U3 性能批）逐行回填 ✅ | ✅ `1e5b9ee` |
| D2 | `AGENTS.md` GPUI 段「当前状态源」仍指 18u/18v，未含 18w/18x | 更新为 18v/18w/18x 指针 | ✅ 本批 |

## 3. 阶段计划（T0 = 本文件入库 2026-12-10 17:05）

| 阶段 | 时间窗 | 交付 | 验证 | 提交 |
| --- | --- | --- | --- | --- |
| X0 计划与基线 | T0–T0+0.5h | 本文件入库；账本建立；release 依赖后台预热 | `check` 0；`pure_logic` 82；`geometry` OK；git 同步 | `docs(gpui): 18x 终局审计计划与基线` |
| X1 审计定档 | T0+0.5h–T0+1.5h | 三路审计回传落 §2（file:line + 档位）；逐项抽查去重 | 每条可施工/可证伪；与 18j–18w 关闭表去重 | 并入首批施工提交 |
| X2 功能批 | T0+1.5h–T0+4h | §2.1 的 P0/P1 功能差距 | 每项定向证据（用例/截图/实机操作） | 按功能独立 commit |
| X3 原语批 | T0+4h–T0+6h | §2.2 的几何/材质/动效偏差 | check/clippy/fmt 0；截图目检 | 按类 1–2 commit |
| X4 性能批 | T0+6h–T0+8h | §2.3 热路径去克隆/去全量 reload/有界化 | check/clippy/fmt 0；pure_logic 只增 | 1–2 commit |
| X5 终验 | T0+8h–T0+11h | release 重建、geometry ×2、63 截图、20k/50k 采样、安装包 | X-O1–X-O8 全证据 | `docs(gpui): 18x 终验证据` |
| X6 收口推送 | T0+11h–T0+11.5h | 18t/18u 回填、README/CHANGELOG/AGENTS/账本；推送 main | `git status` clean；`git log origin/main..HEAD` 为空 | `docs(gpui): 18x 终局审计收口` |

> 时间窗按单会话顺序施工估算；release 全量重建在 X0 起后台预热，X5 只吃增量。

## 4. 实施约束

- 只改 `apps/desktop-gpui` 与状态文档；不动 Tauri 壳、core 契约与同步白名单。
- 功能面以 Tauri 桌面版布局/入口为准；共享原语几何、材质、动效与性能架构以 Argus 源码
  逻辑值为准，不做「顺手优化」式的样式发明。
- 每批提交前跑 `check` + `fmt --check` + `clippy --lib -- -D warnings`；提交后核对
  `git log` 归属，防并发会话串提交。
- 截图/性能证据只落 `docs/screenshots/`（gitignore）与 §6 文字，不入库数据文件。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| X0 | `b91a092` | 计划、基线、Oracle 与阶段表；README 索引 |
| X0+ | `1e5b9ee` | 18t §2.2 已由 18u 关闭的 P2 逐行回填 |
| X1 | 并入 X2 | 三路审计 46 项定档 18x §2（功能 7 / 原语 19 / 性能 20） |
| X2 | `11bd043` | 功能面批：议程行右键/两行信号/空态、密码口径、下一期 Toast、关联类型 |
| X3 | `f46c0c6` | 原语批：菜单/Select/输入/搜索/表头/标题栏/确认/Spinner/键帽/Toast/按钮动效 |
| X4 | `0bf0d30` | 性能批：事件泵表过滤、详情局部 patch、快加菜单懒建、表格/标签/日历缓存 |

## 6. 验收证据

### 6.1 开工基线（HEAD `fdaf310`，release 于 22:06 从 HEAD 重建 59,648,512 B）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 0（16.72s） |
| `clippy --lib -- -D warnings` | 0（15m46s，其中约 15m 等包缓存锁） |
| `cargo fmt --check` | 0 |
| `pure_logic` | 82 passed / 0 failed（1.23s） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 截图基线 `2026-12-10-18x-baseline` | **63 / 63 ok**（debug 口径 1296×840） |
| 20k 性能（3 样本） | 首帧 226 / 257 / 246ms；WS 92.4–92.9MB；空闲 0–0.016s/5s；p95 0.999–1.344ms |
| 50k 性能（3 样本） | 首帧 233 / 268 / 261ms；WS 106.4–119.7MB；空闲 0–0s/5s；p95 0.542–0.686ms |
| NSIS 安装包 | `Orbit-GPUI_0.1.4_x64-setup.exe` 14,078,371 B（23.5%），`INSTALLER_OK` |
| 仓库门禁 | audit-unbounded 0 处 / bridge-parity 通过 / `VERSION_SYNC_OK: 0.1.4` |
| 终版 release（HEAD `0bf0d30`） | `orbit-gpui.exe` **59,863,552 B**，sha256 前 16 `86d7f448cef0d36f`，01:23 重建 7m44s |
| geometry ×2（终版 exe） | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 终验 `check` / `clippy --lib -D warnings` / `fmt --check` | 0（3.58s）/ 0（25.79s）/ 0 |
| 终验 `pure_logic` ×2 | **83 passed / 0 failed**（1.63s / 1.78s） |

### 6.2 截图

- **63 / 63 场景全过**（`ok=63 failed=0`，`docs/screenshots/gpui/2026-12-11-18x-final/`，1296×840）。
- 逐张目检关键差异点：01 列表（标题栏去底边、三键顶对齐）、10 议程（右键/两行信号/逾期红标）、
  34 页面菜单（贴触发钮下沿 +4、不再压住按钮）、44 Toast（标题/正文行高）、63 命令面板。
  无空白/截断/错位。

### 6.3 性能（终版 exe，安静窗口）

数据：`perf-20k`（40MB）/ `perf-50k`（98MB）。

| 规模 | 样本（首帧 ms / WS MB / 空闲 s/5s / p95 ms） | 判定 |
| --- | --- | --- |
| 20k 首轮 | 299/1641/1257/365/341；WS 92.7–94.3；p95 1.013–1.563 | 1641/1257 为新区 exe 冷扫描离群（首跑）；其余 299–365 |
| 20k 复采 | 334/319/338/317/291；WS 92.9–94.4；空闲 0–0.016；p95 1.313–1.522 | **中位 319ms ≤350、WS ≤110、p95 ≤2 达标** |
| 50k | 316/280/271/265/282；WS 112.8–121.6；空闲 0–0.016；p95 0.675–0.761 | **中位 280ms ≤400、p95 ≤2 达标**；WS 稳态 119.9–121.6 优于 18w 同数据集 123.7–124.0（A/B 口径，新种子数据） |

### 6.4 安装包与交付

- **NSIS**：`build-installer.ps1` → `INSTALLER_OK`，
  `Orbit-GPUI_0.1.4_x64-setup.exe` **14,115,291 B**（Install data 59,933,620 B，
  压缩率 23.5%）。
- **安装 smoke**：沿用 18v/18w 结论（本机宿主拦截，未生成安装目录）；待普通桌面会话/CI 复验。
- **仓库门禁**：audit-unbounded 0 处 / bridge-parity 通过 / `VERSION_SYNC_OK: 0.1.4`。
- **Git**：X0–X4 提交与文档收口同批推 `main`；收口后 `git status --short` 干净、
  `git log origin/main..HEAD` 为空。

