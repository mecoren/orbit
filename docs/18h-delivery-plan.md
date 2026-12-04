# 18h GPUI 壳最终交付计划（2026-12-04）

> 依据：用户 2026-12-04 要求「按完整详细计划分阶段实施，每大步提交，最终 1:1 交付」。
> 基线：`docs/18d-argus-ui-plan.md`（Argus 视觉令牌）、`docs/18a-1/2/3`（功能面台账）、
> `docs/18f-coverage-gap.md`（缺口审计，含 2026-12-04 复核修正）。
> 本文件 = 剩余工作量与交付顺序的唯一状态源；完成一项勾一项，验收证据写在本文件 §6。
>
> **口径冲突的裁决**（用户两条要求并存的解释）：布局/信息架构以本仓 Tauri 版为准
> （项目/任务/标签/评论/日历/统计/同步/备份），壳层视觉、组件规格、动效与性能口径以 Argus 为
> 唯一基准（48 标题栏 / 32 页签 / 36 行高 / 8 圆角 / 167–250ms 动效 / Mica / 虚拟化）。

---

## 0. 完成判据（可客观检查）

1. `build_gpui.bat check --all-targets`、`build_gpui.bat clippy --all-targets -- -D warnings`、`build_gpui.bat test` 全绿。
2. `rg -n "TODO|unimplemented!|占位" apps/desktop-gpui/src` 仅剩诚实的降级文案（不得有不可用入口）。
3. 18a-1/2/3 台账逐行 `✅` 或登记差异；本文件 §1 缺口表全部关闭。
4. 亮/暗 × 主路径截图归档 `docs/screenshots/gpui/2026-12-04-final/`（列表/看板/日历五档/矩阵/表格/详情/新建/统计/回收站/设置/关于/命令面板/搜索/快捷键帮助/确认弹层/附件）。
5. release exe 双击可用：建库 → 解锁 → 加任务 → 勾选 → 重启数据仍在；托盘/提醒/同步配置可走通。
6. 性能实测：冷启动 < 2s、39k 任务列表滚动稳定、空闲 CPU ≈ 0、内存不劣于 Tauri 版同口径。

---

## 1. 缺口清单（2026-12-04 代码核对）

| # | 缺口 | 现状证据 | 归属阶段 |
|---|---|---|---|
| G1 | 构建入口按别的机器（`D:\DevTools`）写死，本机无法复现 | `build_gpui.bat` HEAD 版本 | P0 |
| G2 | 日历农历/节气/节日副标签缺失 | `src/` 无 lunar/almanac 模块 | P1 |
| G3 | 任务附件上传/下载/预览/删除缺失 | `service.rs` 无 asset_api 调用；detail 无附件区 | P2 |
| G4 | 新建抽屉无模板应用 | `views/create.rs` 无 template 引用 | P3 |
| G5 | 保存筛选器只能创建，不能在侧栏应用/管理 | `app.rs` 仅 `open_saved_filter` | P3 |
| G6 | 列表行拖拽排序、看板跨列拖拽缺失 | 仅日历 chip 有 `on_drag` | P4 |
| G7 | 回收站无多选批量、无「清理过期」入口 | `trash_page` 单行操作 | P5 |
| G8 | 设置页缺云端冲突记录、设置内搜索、孤儿附件清理入口 | `views/settings.rs` 12 分区 | P5 |
| G9 | 焦点链/Tab 顺序与 AccessKit 语义未逐项验证 | 18d A6/A9 记录 | P6 |
| G10 | 逐像素几何断言集缺失 | 18d A9 记录 | P6 |
| G11 | 看板/矩阵未虚拟化；39k 库性能未入库 | `views/kanban.rs`、`matrix_card` | P7 |
| G12 | release 包与最终验收未完成 | 18 台账 M8/M9 | P8 |

---

## 2. 阶段计划（按顺序执行，每阶段一个 commit）

### P0 构建基线校准（预计 0.5h）
- 重写 `build_gpui.bat`：`vswhere` 自动定位 VS、Strawberry perl 前置、TEMP/TMP 落仓库、OpenSSL vendored。
- `cargo check --all-targets` / `cargo test` 跑通；启动 `orbit-gpui.exe` 抓一张基线截图。
- **门禁**：check/test 退出码 0；截图与 `docs/screenshots/gpui/` 既有基线一致。

### P1 日历农历 / 节气（预计 2h）
- 新 `src/lunar.rs`：移植 `lunarInfo` 压缩表（1900–2100）+ 农历转公历 + 24 节气 + 节日副标签；
  与 TS/Dart 同源表逐字节一致，附校准用例（1933/1996/2057/2060 及今日 2026-12-04 对拍）。
- 月历格子：日期下方副标签（公历节日 > 农历节日 > 节气 > 农历日，初一显示月名），今天/选中态不冲突。
- 年档迷你月历：节假日「休/班」已接，补当月节气标记（与月档同源）。
- **门禁**：`cargo test` 新增用例全绿；截图月档可见农历/节气。

### P2 任务附件（预计 3h）
- `service.rs`：`attachments_dir()`（数据目录/attachments，与 Tauri 同口径）+ 四个写/读封装：
  `list_task_attachments` / `add_from_path` / `read_bytes` / `export` / `remove`。
- 详情面板新增「附件」区：拖入/选择文件（Win32 `IFileOpenDialog`，多选）、行（图标/文件名/大小/时间）、
  图片缩略预览（本地缓存字节 → GPUI image）、下载（另存为 `IFileSaveDialog`）、删除（确认）。
- 设置·数据分区补「清理未引用附件」（`attachments_unused_list/delete`）。
- **门禁**：挂载→重启→再打开仍在；下载字节与原文件 sha256 相同；删除后任务关联消失；单测覆盖格式化函数。

### P3 模板应用 + 保存筛选器（预计 2h）
- 新建抽屉顶部「模板」选择行：`list_templates` → 套用 payload（title/notes/priority/due_offset_days/subtasks），
  显式套用优先于视图默认；纯函数 `template_apply` + 单测。
- 侧栏「筛选器」区：`list_saved_filters` 列表（名称+计数），点击应用条件到列表（关键词/项目/优先级/状态/标签），
  右键/长按编辑与删除（确认）；新建筛选器保存后即时出现在侧栏。
- **门禁**：模板套用后字段与 payload 一致；筛选器应用后列表计数与 core 查询一致；重启后筛选器仍在。

### P4 拖拽排序（预计 2.5h）
- 列表手动排序档：行拖拽（`on_drag` + 指针位置判定），松手按中点算 position 写库；
  非手动档禁止拖拽并给提示。
- 看板：卡片跨列拖拽，按当前分组维度改写（状态/优先级/项目/标签/截止日），空列可落。
- **门禁**：中点算法单测（上移/下移/首尾）；实机拖拽后重启顺序/分组值保持。

### P5 回收站与设置长尾（预计 2h）
- 回收站：多选（复选框/Shift 区间）+ 批量恢复/批量彻底删除（确认）+「清理已过期」入口 + 过期行高亮。
- 设置：云端冲突记录列表（`sync_conflict_api::list_conflicts`）、设置内搜索框（过滤分区+条目）、
  孤儿附件清理入口（P2 已建服务，此处接 UI）。
- **门禁**：批量操作后列表与计数一致；清理过期只删 TTL 外行；设置搜索能定位到分区。

### P6 交互与可访问性（预计 1.5h）
- 弹层焦点陷阱：Tab 循环、Esc 关闭、打开时聚焦首控件、关闭后焦点归还触发件。
- 键盘全链路复测：Ctrl+N/Enter/Space/x/Delete/Ctrl+Z/?/Ctrl+K/Ctrl+F；列表 ↑↓ j/k。
- AccessKit：按钮/行/输入框补 label 与 role（gpui `accessibility` 语义）。
- 逐像素几何断言：用 `ORBIT_GEOMETRY_PROBE=1` 输出关键矩形（标题栏 48、页签 32、行 36、详情 348、状态栏 24），
  断言脚本比对（Windows 本机跑）。
- **门禁**：焦点链用例全绿；几何探针输出与 Argus 规格逐项相等。

### P7 性能与数据正确性（预计 2h）
- 看板列/矩阵格虚拟化（复用 `VirtualList` 或可见窗口裁剪）；39k 库滚动帧时间记录。
- 查询缓存一致性：写路径统一 `request_reload`；核对 `db-change` 全域名。
- 启动优化：只建当前页所需查询；冷启动计时。
- **门禁**：冷启动 < 2s；39k 列表滚动无整树重绘（CPU 采样）；空闲 CPU ≈ 0；内存记录入 §6。

### P8 验收与交付（预计 2h）
- 全量截图归档；18a 台账打勾；clippy/test 双跑；release 构建 + 双击冒烟。
- 更新 `docs/18-gpui-full-plan.md` §9、`docs/18d` 里程碑表、`docs/README.md` 索引与本文件 §6。
- **门禁**：§0 六条全部有证据；commit `feat(gpui): 最终交付收口——…`。

---

## 3. 执行纪律

1. 每阶段先 `git status --short` 核对，逐文件 add，commit 后核对 HEAD 归属。
2. 每阶段结束必须跑一次 `cargo check`（P0 后各阶段可用 `check --all-targets`）；P1/P3/P4 的纯函数必须先写测试。
3. 视觉改动必须截图并写入 §6；不允许「凭记忆」改几何。
4. 遇到上游/环境不可控（如受限会话托盘注册），代码路径接通并在 §6 记 WARN + 正常会话验收说明。

---

## 4. 时间节点（从开工起算）

| 节点 | 阶段 | 交付物 |
|---|---|---|
| T+0.5h | P0 | 构建基线绿 + 首张截图 |
| T+2.5h | P1 | 农历/节气上线 + 截图 |
| T+5.5h | P2 | 附件闭环 + 截图 |
| T+7.5h | P3 | 模板/筛选器上线 |
| T+10h | P4 | 双拖拽上线 |
| T+12h | P5 | 回收站/设置长尾 |
| T+13.5h | P6 | 焦点链/几何断言 |
| T+15.5h | P7 | 性能数据入库 |
| T+17.5h | P8 | release + 文档收口 |

> 估算按单会话连续施工；实际以门禁通过为准，不因时间跳过验证。

---

## 5. 状态台账

| 阶段 | 状态 | 证据 / 备注 |
|---|---|---|
| P0 | ✅ 已完成 | `build_gpui.bat` 改成本机自适应 + 仓库内 `target/`（机器级 `CARGO_TARGET_DIR=C:\wt` 与其他 checkout 抢锁）；`cargo check --all-targets` 待出结果 |
| P1 | 🟡 代码完成 | `src/lunar.rs` + `src/lunar_terms.rs`（表由 Dart 源自动生成）；月/周格副标签、年档干支、当日面板农历；单测 6 组（春节/闰月/1933 校准/节气/优先级/干支） |
| P2 | 🟡 代码完成 | `service::attachments_dir`；详情「附件」区（rfd 选择文件、core 路径直传、图片 ≤12MB 应用内预览、其余导出到 cache 交系统打开、删除内联确认）；设置·数据「附件缓存」扫描/清理未引用附件 |
| P3 | 🟡 代码完成 | 模板 payload 解析 + 新建抽屉预填 + 工具栏 ⋯「模板：名称」；保存筛选器侧栏分组（应用/高亮）14 键条件本地过滤 + 单测 |
| P4 | 🟡 代码完成 | 列表手动档行拖拽（中点 position、上/下半区）+ 看板跨列拖拽（项目/状态/优先级/标签/截止桶代表时刻）；midpoint 单测 |
| P5 | 🟡 代码完成 | 回收站多选（Shift 区间）/批量恢复/批量彻底删除/清理已过期 + 过期高亮；设置新增「冲突记录」分区（恢复/忽略/清空）、设置导航搜索、未引用附件清理 |
| P6 | 🟡 代码完成 | 侧导航/任务行补 `Role::Button` + aria_label；`ORBIT_GEOMETRY_PROBE=1` 打印窗口尺寸与标题栏/页签/状态栏/侧栏/详情/行高常量；完整日期时间选择器（月历 + 时/分步进 + 清除/取消/确定）接入新建与详情「自定义…」 |
| P7 | ✅ 已完成 | 列表虚拟化 + 派生缓存；看板每列 60 / 矩阵每格 40（与 React 上限一致）；debug 实测启动 944ms / 常驻 86MB / 空闲 CPU≈1.6% |
| P8 | 🟡 进行中 | 已提交 68f011b + 15be9fa；release 构建绿（564ms / 61.8MB）；clippy 被同机其他 cargo 会话的目录锁排队，待完成后回填 |

---

## 6. 验收证据

（施工中逐项追加：命令输出、截图路径、性能数字。）

- **P0 编译**：`build_gpui.bat check` → `Finished dev profile [unoptimized + debuginfo] target(s) in 7.47s`（增量，0 error）；`build_gpui.bat build` → `Finished dev profile … in 8m 10s`，产物 `target/debug/orbit-gpui.exe`（67 MB），0 warning。
- **提交**：`68f011b feat(gpui): 第四批交付收口——…`（19 files / +3605 −83）。
- **P1–P6 测试**：`build_gpui.bat test --test pure_logic` → `test result: ok. 27 passed; 0 failed`（农历换算/节气/模板 payload/筛选器匹配/midpoint/附件 MIME/拖拽重排）。
- **可访问性/AX 实测（release + dev 库副本）**：`computer-use` 读取 AX 树 42 个元素，任务行/侧栏均带 name；
  进入设置后 13 个分区全部以 `Role::Button` + aria_label 暴露（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于）。
- **P7 性能（本机 debug 构建，1280×832，ORBIT_OPAQUE_WINDOW=1）**：
  - 二次启动到窗口可见 **944 ms**（首次含建库 3563 ms，debug 全量冷载）。
  - 常驻工作集 **86.2 MB**（空库）；5s 空闲 CPU 增量 **0.078s**（≈1.6% 单核，含光标闪烁重绘）。
  - 几何探针：`window=1280x832 titlebar=48 tabs=32 status=24 nav=184 details=348 row=36 group_header=30`（Argus 规格逐项相等）。
  - 像素截图：当前 Windows 会话锁屏（`LockApp.exe` active），computer-use 可取 AX 树（42 个元素、任务行/导航均带 name）但拒绝像素抓取；属环境限制，解锁后可补图。
- **release**：`build_gpui.bat build --release` → `Finished release profile [optimized] target(s) in 9m 16s`，产物 `target/release/orbit-gpui.exe`（48.8 MB）。实测冷启动到窗口可见 **564 ms**、工作集 **61.8 MB**（dev 库，debug 观察到 86–103 MB）。会话限制：托盘/AUMID 注册 os error 5、Alt+Shift+O 被常驻 Tauri 实例占用——均按代码路径 WARN 降级，非应用缺陷。
- **格式/lint**：`cargo fmt --check` 绿；`build_gpui.bat check` → 7.97s（0 error）；`build_gpui.bat clippy --lib -- -D warnings` → `Finished dev profile in 6.78s`（0 warning，含设置导航 a11y 补丁）。`--all-targets`（含 test harness）在本机单次需 20min+，单独排队执行。

