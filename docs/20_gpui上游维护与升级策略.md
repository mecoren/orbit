# 20 GPUI 上游维护与升级策略

> 适用：`apps/desktop-gpui`（独立 Cargo workspace，包名 `orbit-gpui`）。
> 上游三件：`gpui-kit`、`gpui-pre`、`gpui-pre-windows`；本地 `vendor/` 保存后两者的
> Argus 同版补丁集。本文回答两个问题：**上游升级怎么升、vendor 补丁怎么维护**。
> 版本真值仍只在 `apps/desktop/package.json`（`pnpm bump` 同步六处清单），本文不重复。

## 1. 当前锁版基线

| 组件 | 版本 | 来源 | 说明 |
| --- | --- | --- | --- |
| `gpui-kit` | `=0.12.0` | crates.io 精确锁版 | 组件主体；不做 `^` 浮动 |
| `gpui-pre` | `=0.3.15` | `vendor/gpui-pre`（`[patch.crates-io]`） | Argus 同版补丁集，Apache-2.0 |
| `gpui-pre-windows` | `=0.3.15` | `vendor/gpui-pre-windows` | 与 `gpui-pre` 必须同源同版 |
| Rust | `1.100` | `apps/desktop-gpui/rust-toolchain.toml` | 目录级工具链，不进根 workspace |

**硬约束**：`gpui-pre` 与 `gpui-pre-windows` 是同一补丁集的两半（新增 atlas 变体等），
版本、源码修订必须一起动；只升一个会在 Windows 链接期或渲染路径炸。

## 2. 补丁集维护原则

1. **单一账本**：所有对 vendor 的改动逐条记在 `vendor/gpui-pre/ARGUS-PATCHES.md`，
   每条带「问题 / 改法 / 影响文件 / 上游状态（未提交 / 已提 PR / 已合入）」。
   没有账本条目的 vendor diff 视为脏改动，不得进 main。
2. **最小 diff**：只改复刻所必需的行为（视觉变换、文本测量缓存、滚轮滑行、
   AccessKit 节点等），不做顺手重构；上游原文件结构尽量保留，便于 rebase。
3. **优先上游**：能抽象成通用能力的补丁先提上游；上游接受后删除本地补丁并升级版本。
   上游明确拒绝的，才长期本地持有，并在账本写明拒绝理由与替代方案。
4. **升级与功能不混批**：上游升级单独 commit（`chore(gpui): 升级 …`），不与功能/样式
   改动同批；升级 commit 必须附基线对比数据，便于二分定位回归。
5. **许可证与来源**：vendor 保留上游 LICENSE 与版权头；新增文件在文件头注明来源与
   补丁编号。`oss-parity` 的清单同步更新（新增直接依赖必须登记）。

## 3. 上游升级流程（每次升版）

| 步骤 | 动作 | 通过标准 |
| --- | --- | --- |
| U1 | 读上游 release notes / diff，列出 API 变更与行为变更 | 形成「影响面清单」（本仓哪些文件/原语） |
| U2 | 在独立分支更新 `gpui-kit` / `gpui-pre` / `gpui-pre-windows` 三处版本 | 三者同版；`cargo update -p gpui-pre` 锁文件一致 |
| U3 | 重放 `ARGUS-PATCHES.md` 的本地补丁 | 每条补丁有对应 hunk；冲突逐条记录 |
| U4 | `build_gpui.bat check --bins --examples` + `clippy --lib -- -D warnings` + `fmt --check` | 退出码 0 |
| U5 | `build_gpui.bat test --test pure_logic` | 用例数只增不减，全绿 |
| U6 | `node scripts/check-geometry.mjs` ×2 | 八项几何值与升级前一致（或差异有书面裁决） |
| U7 | `scripts/capture-screens.ps1` 63 场景 | 逐张目检差异点，无未登记视觉回归 |
| U8 | 20k/50k 性能采样（`scripts/perf-probe.ps1`） | 首帧/WS/p95 不劣于升级前同数据集 |
| U9 | 更新 `about_data::ENGINE_LABEL` / `TECH_STACK_LABEL` | `pure_logic` 的 manifest 守护通过 |
| U10 | 更新 `ARGUS-PATCHES.md` 与 18ab 台账，提交 | 账本、代码、文档同一 commit |

> `check --all-targets` 在 GPUI 宏展开上会病态变慢（本机历史上 >16min CPU），
> 本地按 `--bins --examples`；CI 的 `gpui-shell` job 同口径（`ci.yml`），不跑 `--all-targets`。

## 4. 安全与依赖响应

- **RustSec / Cargo audit**：发布流水线的 audit job 覆盖 GPUI `Cargo.lock`；出现
  RUSTSEC 告警时先判断是否可达（GPUI 壳不使用网络/解析不可信输入的部分可降级），
  可达即升级对应依赖或打 vendor 补丁，48h 内出结论。
- **gpui 上游停更风险**：三件均为精确锁版 + vendor，上游停更不影响可构建性；
  风险在 Windows 新系统行为（DWM/输入法/DPI）变化——每季度用最新 Windows
   Insider/正式版跑一次 `check-geometry` + 截图 + UIA 探针。
- **不可用升级的止损**：若新版本在 20k/50k 或 63 截图上出现无法在当批修掉的回归，
  回退 `Cargo.toml` 三处版本 + vendor 到上一 tag，保留升级分支与失败证据，
  在 18ab 登记「暂缓原因 + 复查条件」。

## 5. 版本节奏

- **GPUI 上游升级不跟随每个 patch**：只在上游有本仓需要的修复/能力，或季度安全
  巡检时升级；避免把复刻基线变成移动靶。
- **Argus 基线变更**：`docs/18o §2.3` 的组件几何/材质/动效以 Argus 源码为准；
  Argus 升级后先 diff 其 `frontend/` 与 vendor 补丁，再决定是否跟随。
- **发布版本**：GPUI 壳与 Tauri 壳共用 `apps/desktop/package.json` 版本；
  `pnpm bump` 已覆盖 GPUI `Cargo.toml` 与 `Cargo.lock`，不需要单独改。

## 6. 回滚与取证

- 每个 GPUI 版本 tag 必须能复现：`vendor/` 与 `Cargo.lock` 入库，构建脚本与
  `build_gpui.bat` 入库；不依赖本机缓存。
- 升级失败时保留：上游 diff、补丁冲突文件、失败截图/日志（`docs/screenshots/`
  本机 gitignore）、性能采样原始行；文字结论进 18ab，不把大文件入库。
- 回滚只回退三处版本与 vendor，不动业务代码；回滚后必须重跑 U4–U9。
