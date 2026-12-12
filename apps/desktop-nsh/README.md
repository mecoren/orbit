# Orbit · NSH 桌面壳（apps/desktop-nsh）

用 **Native Shell（nsh 0.9）** + **nsh-miuix 0.1.5** 复刻 Orbit 桌面端的独立壳。
信息架构与功能面以本仓 Tauri 桌面版为准；布局几何对齐 GPUI 壳（Argus 基线）；
视觉表面（材质/控件/圆角/动效）按 nsh-miuix（HyperOS 4）设计语言。

## 结构

```text
App.tsx                 入口：ThemeScope + 标题栏 + 侧栏 + 列表/详情
app/                    壳层与页面（store / ui / detail / dialogs / views / more_views）
ext/orbit-native/       Rust nshm：OrbitCore.request(route, body) 转发 orbit-core
themes/miuix.json       nsh-miuix 设计令牌（从 nsh-miuix 0.1.5 复制）
nsh.json                应用清单（id/version/窗口/依赖）
nsh.lock                nshm 锁定版本（提交）
scripts/test.mjs        无头用例（每次全新临时数据库）
scripts/sync-version.mjs 版本单一真源同步
```

## 架构约束

- 业务全部在 `crates/orbit-core`；`ext/orbit-native` 只做 JSON 路由搬运，
  TSX 不写 SQL、不碰数据库。
- 数据目录与 GPUI/Rune 壳同口径：`cn.wait.orbit`（debug `cn.wait.orbit.dev`，
  `ORBIT_DATA_DIR` 可覆盖），共用同一 SQLCipher 库、主密码元数据与设备标识。
- UI 只用 `nsh` 宿主元素 + `nsh-miuix` 组件；不引入其它 UI 框架。

## 常用命令

```bash
# 开发（Windows 原生 Win32；需 nsh.exe 与 nsh-windows-host.exe 同目录）
nsh run apps/desktop-nsh --target windows

# 类型检查 / 无头测试（测试用临时库，不污染真实数据）
nsh check apps/desktop-nsh
node apps/desktop-nsh/scripts/test.mjs

# 打包（产物 apps/desktop-nsh/.nsh/out/Orbit/）
nsh package apps/desktop-nsh --target windows

# 版本同步（apps/desktop/package.json → nsh.json）
node apps/desktop-nsh/scripts/sync-version.mjs
```

## 数据桥路由

`OrbitCore.request(route, body)`（JSON 字符串进出），详见 `docs/21_nsh-desktop-plan.md` §4：
`boot` / `unlock` / `snapshot` / `task.*` / `subtask.*` / `comment.*` / `project.*` /
`label.*` / `trash.*` / `search` / `stats.aggregate`。
