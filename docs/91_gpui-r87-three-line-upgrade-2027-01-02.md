# 91 GPUI R87：单字符关键词倒排索引 1000×、命令面板补全与项目行选中淡入（2027-01-02）

> 目标：先同步 `main`，随后对 `apps/desktop-gpui` 的**运行时性能 / 功能覆盖 / UI 表现力**三线继续推进；
> 每个独立阶段从 `main` 开分支、验证通过后立即提交并 `--no-ff` 合入 `main` 并推送。
> 「1000×」口径沿用 docs/63/64/72：只对可复算的运行时路径设 ≥1000× 硬门禁（耗时比 + 源码守卫）；
> UI 表现力与功能覆盖用审计项、纯逻辑用例与静态门禁验收，不把不可测标量包装成倍数。

## 1. 基线与流程

- 主线同步：`git fetch origin` 后本地 `main` 已包含远端全部提交（本地领先 50 个，均为此前 R85/R86 与
  CMP 第五十五–五十七轮的本地收口），先推送 `cd9d091..56f1fe2` 与远端同步；同批合入 CMP 第五十七轮云同步
  修复（`dca4673` / `e7d5f11`）后再按三线推进 GPUI R87。
- 基线（改动前）：`pure_logic` 246 passed；`workflow` 4 passed；`gpui-style-audit` 169/169；
  `gpui-scorecard --gate` 绿；命令面板 38 条。
- 构建口径：Windows 11；GPUI 目录级 Rust 1.100 + 显式注入 MSVC / Windows SDK 环境（同 R79 §5）；
  全程 `cargo check --offline`、`clippy --offline --lib -- -D warnings`、`pure_logic`、`workflow` 与
  `--example scorecard` 在本机 dev profile（`[profile.dev.package."*"] opt-level=3`）实测。

## 2. 提交链（均合入 `main` 并推送）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 单字符关键词一元组倒排索引 | `gpui/r87-runtime` | `09456c4` | `667ad54` |
| 二 功能覆盖 + UI 表现力 · 命令面板补全 + 侧栏项目行选中淡入 | `gpui/r87-feature-ui` | `97989d5` | `5bec4cd` |
| 三 收口 | `docs/r87-closeout` | 本文档 / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 3. 步骤一：运行时性能——单字符关键词检索走一元组倒排索引

### 3.1 实现

- **一元组 posting**（`src/search_index.rs`）：`TaskSearchIndex` 新增 `unigrams: GramMap<Vec<u32>>`，
  键 = `UNIGRAM_TAG | char`（最高位标签位，与 `(c1 << 32) | c2` 二元组键空间互不重叠）；标题、描述、
  标题拼音全拼/首字母四路文本统一经 `lower_grams_into` 同时产出字符一元组与相邻二元组，与
  `keyword_matches` 的原文子串 + 拼音通道逐字同源；`build`/`add`/`strip` 按标签位分流维护，
  `approx_bytes`/`unigram_count` 同步计入。
- **查询路径**（`search_index.rs` → `app/queries.rs`）：`candidates` 对 1 字符查询返回该字符的一元组
  posting（空查询仍返回 `None`），`matching_indices` 照旧用 `keyword_matches` 精确校验；`visible_rows`
  的关键词门限由 `chars().count() >= 2` 改为 `!keyword.trim().is_empty()`——旧实现单字符查询回落全表
  扫描，ASCII 单字还会对每条任务重算 `pinyin_index_text`（10 万条规模实测 242ms 主线程卡顿）。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` +
  `gpui-scorecard-baselines.json`）：
  - 新增 `searchUnigramScanMs`（旧单字符全表 `logic::keyword_matches` 扫描，夹具字符 `v` 不命中）与
    `searchUnigramQueryMs`（`matching_indices("v")` 2000 次均摊），断言扫描命中与索引一致；
  - 新增倍率门禁 `searchUnigramSpeedup ≥1000×`（20k/100k）与阈值上限（`searchUnigramScanMs ≤ 20/300/1500ms`、
    `searchUnigramQueryMs ≤ 0.05ms`）；
  - 源码守卫：`search_index.rs` 必须含 `UNIGRAM_TAG` / `unigrams: GramMap<Vec<u32>>` / `lower_grams_into` /
    `unigram_count`；`app/queries.rs` 不得再出现 `chars().count() >= 2` 单字符门限；
  - 基线回写新增两项实测值，`searchIndexBytes` 同步为该代码口径实测（100k 21,861,892→35,844,012B，
    一元组 posting 增量约 +64%，仍远低于 64MB 阈值）。

### 3.2 记分板读数（本机 dev profile，1000 / 20k / 100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 单字符全表扫描基线 `searchUnigramScanMs` | 3.0277 | 54.8737 | 242.4367 |
| 一元组索引查询 `searchUnigramQueryMs` | 0.0005282 | 0.0005718 | 0.0005818 |
| 检索倍率（门禁 20k/100k ≥1000×） | 5,732× | **95,966×** | **416,701×** |

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` 全过。
- 边界：新增两项指标为 dev profile 实测，其余既有指标沿用 release 基线；一元组 posting 让索引常驻内存
  增约 64%（100k 35.84MB，阈值 64MB 内），换得单字符检索从 O(N×拼音转换) 降为 O(命中数)。

### 3.3 用例

- `tests/pure_logic.rs` 更新既有搜索索引对拍断言（单字符不再返回 `None`），新增
  `search_index_single_char_unigrams_match_scan_across_local_writes`：插入 / `swap_remove` 搬移 / 替换后
  单字符查询（含 CJK 原文、拼音单字、描述单字、不命中字符）与全量扫描逐次一致；`pure_logic` 246 → **247 passed**。

## 4. 步骤二：功能覆盖 + UI 表现力——命令面板补全与侧栏项目行选中淡入

### 4.1 实现

- **命令覆盖**（`src/views/command_palette.rs` + `src/app.rs` + `src/app/navigation.rs`）：
  - `Command` 新增 `ToggleHelp`（设置与导航组，label「快捷键面板」，id `toggle_help`，keywords
    `shortcuts help panel keys 快捷键 帮助 面板`）、`SettingsTemplates`（设置分区组，label「任务模板设置」，
    id `settings_templates`，keywords `settings templates template 模板 任务模板`）、
    `SettingsSyncConflicts`（设置分区组，label「同步冲突记录」，id `settings_sync_conflicts`，keywords
    `settings sync conflicts conflict 冲突 同步冲突`），ALL 38 → **41**；
  - `app.rs` 抽出 `OrbitApp::open_help(window, cx)`（`?` 与命令面板共用：复位滚动、播放入场、接管焦点），
    `navigation.rs` 新增 `toggle_help`（开/关都走既有过渡）；`SettingsTemplates` / `SettingsSyncConflicts`
    分派到 `open_settings_section` 直达模板与同步冲突分区。
- **UI 表现力**（`src/app/sidebar.rs`）：
  - 侧栏项目行选中态底色（`accent_soft`）加入 120ms 淡入：选中行叠一层与 `nav_row` R81 同源的
    绝对定位底色覆盖层，由 `Animation::new(motion::duration(120ms))` + `with_animation` 驱动
    `opacity 1→0`，终帧 `opacity=0` 与旧版静态像素一致；减弱动效 `duration=0` 直接落位。
- **守卫与测试**：
  - `tests/pure_logic.rs` 命令数断言 38 → 41，新增「快捷键面板」「help panel」「任务模板」「同步冲突」
    检索命中断言；
  - `perf-metrics/gpui-style-audit.mjs` 命令数守卫同步 41，新增 R87 运行时与功能/UI 两项守卫，
    **169 → 171/171**。

### 4.2 验证

- `cargo fmt -- --check` 0；`cargo check --offline --lib --bins --examples` 0；
- `cargo clippy --offline --lib -- -D warnings` 0；
- `pure_logic` **247 passed / 0 failed**（`--test-threads=1`）；`workflow` **4 passed**；
- `node perf-metrics/gpui-style-audit.mjs` → `GPUI_STYLE_AUDIT_OK（171/171）`；
- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK`，`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。

## 5. 环境边界（如实登记）

- 本轮完成 `cargo fmt` / `check` / `clippy`、`pure_logic` 全量、`workflow` 全量、scorecard 示例（dev profile）
  与全部静态门禁；**未重跑** `ui_behavior`（`--features ui-test`）、release 构建 / 安装包 / 真窗几何探针，
  未在 macOS / Linux 验收；侧栏项目行选中淡入仅由样式审计 + 编译锁定，未做逐帧录屏验证。
- 新增 `searchUnigram*` 两项指标为 dev profile 实测（其余基线保持既有档位读数）；`searchIndexBytes`
  按新索引结构回写为实测值（与 profile 无关的确定性字节数），100k 档 35.84MB 仍低于 64MB 阈值。
- 清理本机旧 GPUI 测试临时数据目录（`target/tmp/r75-*`、`r83-smoke-data` 等）与已更名为只读参考的
  `apps/mobile-flutter/build` 构建产物以释放构建所需磁盘空间，仅触及 gitignore 的构建/测试产物，未触及
  源码与正式数据目录。
- CMP 第五十七轮（Miuix 0.9.5-rc08 + 云同步一致性对齐）由并行会话收口（`dca4673` / `e7d5f11`），
  本轮未触碰其改动文件；CMP 第五十八轮三线升级另见 `apps/mobile-cmp/docs/PLAN-2027-01-02-round58.md`。
