# ADR 0004 — M5 发布工程：签名/公证/分发决策

日期：2026-09-03 ｜ 状态：已采纳（证书物料清单待用户补齐）

## 背景

MVP 发布（06 文档 §二 M5）要求五端产物签名/分发就绪。现状：

- `tauri.conf.json` 的 macOS `signingIdentity: null`（未签名）；
- Windows 无代码签名证书，NSIS/MSI 未签名；
- Linux deb/AppImage 未校验；
- Android APK 以 debug 密钥签出（release 签名密钥未配置）；
- 桌面图标为 Tauri 默认图，移动端为 Flutter 默认图。

## 决策

### 1. 图标/启动屏（2026-09-08 v5 换版、2026-11-11 v6 换版，产物入库）

- **品牌设计（v6，现行，2026-11-11）**：全平台换为用户指定的扁平图标
  `scripts/icon-asset-2026-11-11.png`（1080² 透明底）——深蓝 #126FFD 的
  C 形粗环 + 中心对勾 + 右上卫星球 + 浅蓝斜向轨道带，无 glow、无底板。
  源图由脚本按 alpha>16 动态裁紧框后走既有短轴定标（PAD=0.07），不再
  硬编码旧图 bbox；自检从「环带十二点蓝色采样」改为与构图无关的「透明底
  + 不透明/蓝色覆盖率」，适配非闭合 C 环。全族仍由
  `scripts/generate_icons.py` 一次产出（另覆盖历史文件
  `icon-transparent.png`、新增 `apps/desktop-tauri/public/favicon.ico`）：
  桌面 favicon / 关于页 / 解锁页 / 标题栏与移动端解锁页 / 关于页 / 开源
  许可品牌卡均直接引用同源资产；功能型图标（快捷方式、小组件、Lucide）
  不属品牌位，保持原样。以下 v5 段落为历史口径存档，现行参数以脚本顶部
  注释为准。
- 品牌设计（v5，历史，2026-09-08 ~ 2026-11-11）：**透明底 + AI 生图「圆环轨道」构图（加强版）**
  ——加粗正圆环（#246CF6，环带宽 ~165px、内嵌带拖尾的卫星球）、左上
  月牙形行星（被环咬出缺口）、彗星自中心越环、环内柔光 glow。全族无
  底板（用户口径「扣成透明背景」）：桌面任务栏/Android 桌面/关于页
  背景由宿主提供；Android 启动屏白底由 `launch_background.xml` 的
  `launch_bg` 承载，图标层透明直贴（2026-09-19 白底口径）。**注意「全族
  无底板」仅对桌面与启动屏图成立**：Android 自适应图标背景层已于 2026-11-16
  改白底板（见下文「Android 启动器」条），换版只覆盖位图、不动该口径。
  - 源图：`scripts/icon-source-2026-09-08b.png`（1254²，ChatGPT 生图
    自带透明通道）。质量实测后**直接栅格使用、不重描**：主环外缘段内
    圆度 ±1px（左右长轴椭圆 rx 364 / ry 347，段内 std≤1.2）、主体蓝
    std<3 纯色、glow 99.7% 集中环内、al≥15 主域单连通（散噪共
    ~250px 剔除）。
  - 资产管线：最大连通域去散点 → 裁主体紧框 920×816 固化
    `scripts/icon-asset-2026-09-08b.png`（solid 915×812 几乎填满，
    glow 仅边缘 23..44px 柔边）；`generate_icons.py` **短轴定标**——
    `fit_scale` 以 solid 短轴（=蓝色圆环外径 812，视觉主体）撑满画布
    86%（PAD=0.07），并夹逼 `ss/资产宽` 保证整幅资产不越出画布（尾梢
    零裁切；源图已紧框裁过、glow 余量≈0，环占 88.2% 为 clip-free 上
    限）；通知剪影复用同一 fit_scale 铺放后取 alpha>128 二值化纯白
    （pad=0.10，防状态栏内缩切 24px 档尾梢）。
  - 小尺寸特调（2026-09-08 起，任务栏模糊反馈；2026-09-18 起仅存
    alpha 档）：≤32px 走 SMALL_TIERS alpha 陡化（16/20: [160,235]→
    [0,255]；24: [150,240]；32: [140,245]）去抗锯齿灰雾；旧分档自带的
    PAD 几何放大维度（width 口径 0.05~0.08）已被全局短轴定标取代（环
    占画布 71%→86%），实测 16px 实蓝像素 55→58、不透明覆盖 ≥22%。
    ICO 改手写多槽容器（Pillow sizes 不支持
    20px 槽且为二次缩放）：16/20/24/32/40/48/64/96/128/256 十槽，
    覆盖任务栏 96-200% DPI 取值，每槽独立从母版渲染。
  - 历史版本：v1 渐变椭圆轨道 → v2 手绘描摹（`icon_shapes.json`，
    波纹被否）→ v3 高斯平滑重阈值（`extract_icon_shapes.py`）→
    v4/v4.1 AI 生图圆环+透明底（`icon-asset-2026-09-08.png`）→ v5
    现行。v2/v3 脚本与 v4 资产仍入库（换源图可复用）。
- 全族由 `scripts/generate_icons.py`（Pillow，含生成后自检）一次产出：
  - 桌面 `apps/desktop-tauri/src-tauri/icons/`：PNG 全尺寸族 + `icon.ico`
    （10 槽含 DPI 缩放档，手写容器）+ `icon.icns`（ic07–ic10，Pillow 手写 ICNS 容器，无需
    macOS iconutil）+ Windows Store Square 族；
  - 桌面关于页 `apps/desktop-tauri/public/app-icon.png`（256，透明底同主图）；
  - 移动端 Flutter 资产 `apps/mobile-flutter/assets/app_icon.png`（512，启动等待
    画面白底居中显示；与桌面端同一枚图标）；
  - Android `mipmap-*/ic_launcher.png`（48–192 五密度）+ 自适应图标
    `mipmap-anydpi-v26/{ic_launcher,ic_launcher_round}.xml`（**白色**背景层
    `@color/ic_launcher_background` + 前景层 `mipmap-*/ic_launcher_foreground.png`，
    108dp 画布、内容缩入 60% 安全区；背景层口径见下条）——缺分层时系统会给
    legacy 位图自造模糊底板（脏底），故分层写法必须保留，Manifest 同步声明
    `roundIcon`；**像素按 2x 规格给**（48dp 图标 96px、108dp 画布 216px，
    同族翻倍）：启动器与系统/OEM 启动画面都会放大绘制（API 31+ 图标区
    288dp、可见 192dp），1x 像素放大即糊；
  - 已知 ROM 行为与处置（2026-11-16 收口）：部分 ROM（反馈机型：应用信息 /
    「闹钟和提醒」权限页 / 个别启动器）把 adaptive icon 画在**不透光的黑色
    圆角底板**上，透明背景处露出黑底（「黑图标」观感）。2026-11-13 曾按
    「透明底与桌面口径一致」不处理；2026-11-16 用户口径改为**「宁要白底，
    不要黑底」**，背景层改 `#FFFFFFFF`——黑底在各 ROM/各系统页上确定性消失，
    代价是启动器上出现白色（圆角）方块，已被接受。仍无效/不采用的方案留档：
    `#00FFFFFF`（alpha=0 的透明白）该 ROM 仍黑（合成按 alpha 判可见、RGB
    不参与）；深浅双底板（需给启动屏拆独立色资源，且深色系统下启动器图标
    变深卡）。`windowSplashScreenIconBackgroundColor` 与背景层共用该色——
    白圆底压在白启动屏上不可见，口径自洽；
  - 通知小图标 `drawable-*/ic_stat_orbit.png`（主体白色剪影，
    API 21+ alpha 语义），`notification_service.dart` 已接线（初始化
    小图标 + 文档注明 22.x 无 channelIcon 参数）。
- Android 启动屏（2026-09-19 改白底 + 居中品牌图）：`launch_background.xml`
  （含 -v21）`@color/launch_bg`（白）+ 居中 `@mipmap/launch_image`
  （xxxhdpi 512，全出血无圆角版），亮暗共用白底；API 31+ 另由
  `values-v31` / `values-night-v31` 的 `windowSplashScreenBackground`
  显式锁白（系统 SplashScreen 缺省回落主题 colorBackground，深色主题会
  变黑，且 night 限定符优先于 version 故两份都要写），并同组显式指定
  `windowSplashScreenAnimatedIcon`（自适应图标前景层）+ 
  `windowSplashScreenIconBackgroundColor`（同 `@color/ic_launcher_background`，
  即白色——白圆底压在白启动屏上不可见）——缺省时系统会给 legacy 位图自造
  模糊底板；Flutter 侧首帧前的
  等待画面（`BootGate` booting 态）同为白底 + 居中 `assets/app_icon.png`，
  与原生启动屏无缝衔接（口径见 `AGENTS.md` 移动端约定）；桌面
  窗口 `visible:false` + 前端就绪后 `getCurrentWindow().show()`
  （main.tsx），消除原生空窗白闪。
- 源图：`docs/adr/assets/orbit-icon-master.png`（1024px）。

### 2. 签名矩阵

| 平台 | MVP 决策 | 证书物料（用户待办） |
|---|---|---|
| Windows | **暂不购买证书**：OV 代码签名证书年费成本 + 单人维护量，MVP 以「下载后校验哈希」过渡；README/Release 注明未签名 + SmartScreen 提示的处理说明 | 若购证：配置 `TAURI_SIGNING_PRIVATE_KEY` 环境变量 + tauri-action 自动签名（参考 `.github/workflows/release.yml` 注释段） |
| macOS | **不签名不公证发布 MVP**（ad-hoc 签名仅本机构建）；Gatekeeper 提示 xattr 处理说明写入 Release 模板 | Apple Developer ID（$99/年）到位后：`signingIdentity` 填 "Developer ID Application: …" + `APPLE_ID/APASSWORD/TEAM_ID` 公证三件套 + `tauri.conf.json` `entitlements` |
| Linux | deb/AppImage 无签名惯例（仓库/镜像分发），CI 产出即发布；校验哈希随 Release 附 `SHA256SUMS` | — |
| Android | release 签名密钥**已硬化（2026-10-28）**：`android/key.properties`（gitignore）+ `build.gradle.kts` signingConfigs 读取；缺 `key.properties` 的 release 任务直接抛 `GradleException`，**不再回落 debug 签名**（随机 debug 签名会让后续版本无法覆盖安装） | 本地 `pnpm keystore:android` 生成正式 keystore 与两个密码并离线备份；CI 由 `ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD` 四个 Secrets 还原（`release.yml` audit job 强校验） |
| 安装包完整性（ updater） | **已落地（2026-09-15 修订）**：`tauri signer generate` 生成 minisign 密钥对，公钥入 `tauri.conf.json` 的 `plugins.updater.pubkey`，私钥入 Secrets；`bundle.createUpdaterArtifacts: true` 使每个平台产出 `.sig`，由 `publish-updater-manifest` 合成 `latest.json` | 私钥已生成（Secrets 待用户配置）；轮换会让旧客户端拒升级，口径见 `docs/08` §3.6 |

> 原则：**没有证书物料的环节一律明示「未签名」并给出用户侧校验/放行指引**，
> 不静默伪装已签名。证书到位后仅改配置/环境变量，无需动流程。

### 3. 分发与版本机制（2026-09-15 修订：版本单点口径改为「唯一数据源 + 脚本同步」）

- 分发：GitHub Releases。触发：push tag `v*`；发版前可用
  `workflow_dispatch(dry_run)` 预演（详见 `docs/08_发布与更新流程.md`）。
- **版本收敛（2026-09-15）**：历史 tag 的全部工作内容并入单一 **0.1.0** 条目
  （`CHANGELOG.md` 与应用内更新日志同源双写），清单各处统一为 `0.1.0`。
- **版本唯一数据源**：`apps/desktop-tauri/package.json#version`。其余五处由
  `scripts/bump-version.mjs`（`pnpm bump X.Y.Z`）同步，**不手改**：
  `apps/desktop-tauri/src-tauri/tauri.conf.json#version`、
  `apps/desktop-tauri/src-tauri/Cargo.toml [package]`、
  根 `Cargo.toml [workspace.package]`、`apps/mobile-flutter/pubspec.yaml#version`、
  以及两个 `Cargo.lock` 的本地包版本行（漏改会让 `cargo --locked` 失败）。
  前端版本经 `vite.config.ts` 构建期注入 `__APP_VERSION__`，源码不硬编码。
  修订动因：2026-09-15 发现 `apps/desktop-tauri/package.json` 与其余清单已实际漂移、
  关于页版本徽标停在 0.1.0——手工三处同步不可持续。
- 一致性由 `pnpm bump:check`（发版门禁）与
  `apps/desktop-tauri/src/test/release-consistency.test.ts`（回归护栏）双向守护。
- 更新日志**两份同源双写**：`CHANGELOG.md`（Keep a Changelog 1.1.0 + semver，
  发版时把 `[Unreleased]` 改为版本段并归档）+ `crates/orbit-core/src/models/changelog/data.rs`
  （应用内「关于 → 更新日志」唯一数据源，桌面 `changelog_versions` 命令与移动 FRB 同名桥
  转发，壳层不再内联日志常量；2026-11-06 由桌面 `src/lib/changelog.ts` 收口而来），
  同一次提交写完；Android 端 pubspec 版本
  `major.minor.patch+build` 中 build 号每次发版 +1（由脚本自增）。

### 4. Release CI 脚手架（2026-09-15 修订：作业拆分与更新清单单点化）

`.github/workflows/release.yml`：push tag `v*` 触发（`workflow_dispatch` 可预演）——

1. **`audit` 发版前置门禁**（廉价 job 先失败）：`pnpm bump:check` 版本一致性、
   tag 名 = 清单版本、updater 签名私钥就位、`cargo audit`×2 lock + `pnpm audit`
   （观察期不拦截，转硬拦截条件见 `docs/08` §6）；
2. 桌面矩阵（windows/msvc → NSIS+MSI；macos-aarch64 → DMG；ubuntu →
   deb+AppImage）tauri-action 打包并创建**公开** Release（草稿态会让
   `latest.json` 的 `latest/download` 地址 404），产物与 `.sig` 由本平台上传；
   `includeUpdaterJson: false`——全平台清单改由第 4 步单点合成（矩阵并发
   读改写 manifest 会撞 PATCH 竞态）；
3. Android APK（java 17 + flutter，cargokit 构建 orbit-flutter；release 签名
   就绪后自动生效）只构建传 artifact，上传 Release 交给第 5 步，避免与
   tauri-action 抢建 Release 造成草稿化；
4. `publish-updater-manifest`：读各平台 `.sig` 合成唯一 `latest.json`
   （平台键含安装方式后缀 + 基础键双写，写法依据 tauri-plugin-updater 的
   查找顺序），临时名 → 删旧 → 改名三步上传（崩溃安全、可重跑）；
5. `publish-extras`：上传 APK 并汇总 `SHA256SUMS`（未签名产物的主要完整性
   依据，覆盖含 APK 与 `latest.json` 在内的全部资产）。
6. 证书类环境变量未注入时全部走未签名路径并打 `unsigned` 标注，
   Release 模板注明校验方式；但 **updater 签名私钥必填**
   （`bundle.createUpdaterArtifacts: true` 下缺失即构建失败，刻意保护）。

## 后果

- 正面：发布链路无外部工具依赖（图标脚手架/ICNS 手写容器可跨平台复现）；
  证书环节解耦，随时可升级签名而流程不变。
- 负面/已知让步：Windows SmartScreen / macOS Gatekeeper 首次运行提示
  需用户手动放行（Release 说明缓解）；Android 正式签名前不可上架商店。
- 遗留：MVP tag（v0.1.0）待 M4 真机清单全过后打（06 §一 M5 Gate）。
- 修订（2026-09-15）：版本单点与 Release 作业拆分口径见 §3/§4 修订段，
  完整流程（触发条件/步骤/角色/异常处置）以 `docs/08_发布与更新流程.md` 为准。

## 证书物料 TODO（用户操作项）

- [ ] Windows：决定是否购买 OV 代码签名证书（否 → 维持哈希校验过渡）
- [ ] macOS：Apple Developer Program 账号（$99/年）→ Developer ID 证书
- [ ] Android：运行 `pnpm keystore:android` 生成 release keystore + `apps/mobile-flutter/android/key.properties`，并配置 `ANDROID_KEYSTORE_BASE64` / `ANDROID_KEYSTORE_PASSWORD` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD` 四个 Secrets。release 构建缺 `key.properties` 时已改为硬失败（2026-10-28），禁止 debug keystore 兜底——随机签名会让跨版本覆盖安装报 `INSTALL_FAILED_UPDATE_INCOMPATIBLE`。keystore 丢失 = 存量用户卸载重装。
- [x] tauri artifacts 签名密钥 + updater 公钥 —— 2026-09-13 落地（07 #20）：
  `plugins.updater.pubkey` 入库、`release.yml` 开 `includeUpdaterJson`；
  2026-09-15 进一步开 `bundle.createUpdaterArtifacts` 并把清单合成单点化。
  私钥需在 repo Secrets 配置（`TAURI_SIGNING_PRIVATE_KEY[_PASSWORD]`），
  轮换口径见 `docs/08` §3.6
