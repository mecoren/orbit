# 功能与流程对标表（Flutter → Compose Multiplatform）

> 状态源：本文件。对照对象：`apps/mobile`（Flutter）。最近更新：2026-12-14（第三轮端到端清零）。
> 图例：✅ 已对齐主路径｜🟡 部分/有明确边界｜⛔ 未实现（原因见备注）

## 一、上一轮遗留项（本轮清零情况）

| 项 | 状态 | 落地证据 |
| --- | --- | --- |
| 看板视图 | ✅ | 状态/优先级/项目三档分组，横向列卡片；模拟器 + 离屏 UI 截图 |
| 表格视图 | ✅ | 完成/标题/优先级/截止四列，多选沿用列表；截图 `09-table` |
| 保存筛选器 | ✅ | 状态/优先级/项目/标签/截止/收藏/我的一天/提醒/附件条件；保存/编辑/应用；可从列表 ⋮「保存为筛选器」 |
| 收件箱分诊 | ✅ | 一次一卡：归项目/优先级/日期/清日期/删除/跳过，全部可撤销；空态截图 `10-triage` |
| 本机加密 | ✅ | 主密码 PBKDF2 600k → AES-256-GCM 信封落盘；启动解锁门；开启/修改/关闭；`UnlockGateTest` 全链路 |
| 云同步 | ✅ | WebDAV 与 S3/OSS 单文件同步 + 同步口令 E2E 加密 + uuid 合并 + 墓碑保留 + 真并发冲突留档；本地假服务集成测试通过 |
| 备份 | ✅ | JSON 全量（含附件 base64）、CSV 追加、ICS(VTODO) 导出；JSON 覆盖恢复 / CSV 追加导入；Android SAF / 桌面对话框 |
| 系统提醒调度 | ✅ Android / 🟡 桌面 | Android AlarmManager + 通知渠道 + 开机恢复（`ReminderReceiver`/`BootReceiver`）；桌面前台 30s 轮询轻提示；iOS 未接 |
| 通知历史 | ✅ | 本地轨迹表（到期/推迟/完成/跳过）+ 类型筛选/分页（50→200）/清空 + 提醒总开关；Android 广播先写 SharedPreferences，启动或进页导入仓库；轨迹不进云同步（对齐 Flutter notification_log 本地表） |
| 今日横向 TodayStrip | ✅ | 40dp 固定条：今日已达成 N 项 + 今日已排/预算（超载/偏紧分档）+ 每日容量编辑；三空自隐藏；今天与各任务列表均挂载 |
| 保存筛选器绝对日期 | ✅ | 截止区间左闭右开（due_from / due_until）+ 创建/完成下限；表单内联月历选日、区间与「N 天内」互斥 |
| 周回顾向导 | ✅ | 三步（逾期/无日期/停滞，可重叠）+ 行内今天/明天/下周/动一动/跳过 + 逾期整组顺延；列表 ⋮ 与回顾中心「开始回顾」双入口 |
| 同步冲突记录页 | ✅ | 真并发（双方都在上次同步后修改）留档，500 条上限；列表/差异展开/恢复败方/忽略/清空；留档不进云同步 |
| S3 / 阿里云 OSS 同步 | ✅ | SigV4 单文件同步（AWS 官方向量校验）；OSS `*.aliyuncs.com` 自动 service=oss，AWS/OSS virtual-host、自建 path-style；STS 会话令牌支持 |
| 自动备份 | ✅ | 六档频率（时/日/周/月/年）进程内 60s tick + 下次打开补做；加密库写主密码可解信封，保留最新 10 份或仅 1 份；列表可恢复 |
| 日历周档 / 议程 | ✅ | 月历/周/议程三档；周档单周条 + 本周按日分组（周位移翻页），议程整月按日分组；空日不生成组 |
| 日历时间轴档 | ✅ | 24h 时段轴 + 1/3/7/14 天跨度；按时长倒推起点、无时长零长度；长按拖拽 15 分钟吸附改期（可撤销） |
| 生物识别解锁 | ✅ Android | BiometricPrompt 闸门 + Android Keystore AES-GCM 保存主密码；启动门「指纹解锁」、设置页开启/关闭、改密/关密自动清理；真机指纹待人工验收 |
| 附件 | ✅ | 添加（≤5MB）/列表/删除/导出，随 JSON 备份迁移；图片 32dp 缩略图 + 全屏预览（双指缩放、点按关闭） |
| 导入导出 | ✅ | 见「备份」；CSV 项目/标签按名称自动创建；ICS 仅未完成任务 |
| 农历 / 节气 | ✅ | 1900–2100 全量 lunarInfo/lTermInfo 离线表；月历显示农历日/初一称月/节气 |
| 节假日 | ✅ | 内置 2025–2026（NateScarlet/holiday-cn 快照）+ 设置页按年联网更新缓存；月历「休/班」标记 |
| 左滑 / 右滑 | ✅ | 左滑完成、右滑顺延明天（删除走长按菜单，避免误删）；组件级 UI 测试断言 |
| 拖拽排序 | ✅ | 手动排序档行尾手柄长按拖拽，落库 `reorderTasks`；支持撤销 |
| 版本最新稳定线 | ✅ | CMP 1.13.0 + Miuix 0.9.4 + Kotlin 2.4.21 + AGP 9.5.3（Miuix 0.9.5 仅 RC，无稳定版） |
| 模块结构 | ✅ | AGP 9 官方拆分：`composeApp`(KMP 库) + `androidApp` + `desktopApp` |
| MSI 安装包 | ✅ | `Orbit-0.1.4.msi` 62MB（jpackage + WiX 3.11；中文控制台需 `chcp 65001`） |
| Android 真机验收 | ✅ | Pixel_9_Pro_XL 模拟器：安装/启动/今天/设置/清单/看板/表格截图，无崩溃 |
| 桌面截图 | ✅ | 锁屏下用离屏 Compose 渲染（15 张），不依赖桌面会话 |

## 二、仍存差距

| 项 | 状态 | 说明 |
| --- | --- | --- |
| iOS 端本地验证 | 🟡 | Kotlin/Swift 入口、NSUserDefaults、Darwin/Apple provider 已写；Windows 无法编译，CI 增加 macOS framework job |
| iOS 文件选择 / 提醒调度 / 自动备份 / 生物识别 | ⛔ | `PlatformFileIO` / `ReminderPlatform` / `BackupStore` / `BiometricVault` iOS 为空实现 |
| 桌面/iOS 生物识别 | ⛔ | 无系统闸门（iOS Face ID 未接；桌面无等价能力） |
| 附件云端分片 / 孤儿 GC | ✅ 不适用 | 架构差异：附件随整份加密 JSON 同步，无独立对象/分片/孤儿概念（单文件 ≤5MB） |

## 三、交互与数据

| 项 | 状态 |
| --- | --- |
| 长按任务操作 / 多选批量 / 撤销 | ✅ |
| 表格 / 看板内联编辑 | ✅ 不做（YAGNI，与 Flutter/桌面同口径；编辑走详情与长按菜单） |
| 快速添加 NLP | ✅ 今天/明天/周X/下周/M月D日/HH:mm/P1-P5/#项目/@标签/每天每周每月 |
| 主题三态/字号/字重/强调色 | ✅ 即时生效 |
| 各页签独立返回栈 / Android 返回键 | ✅ 先关弹层再退栈，栈底交系统 |
| 软删/回收站/TTL | ✅ 快照撤销 |
| 主密码加密 | ✅ 信封存储、解锁门、改密/关密 |
| 云同步加密 | ✅ 同步口令独立派生，远端密文（测试断言不含明文） |
| 数据模型 | ✅ 任务/项目/标签/子任务/评论/提醒/模板/筛选器/附件/节假日/同步配置 |
| Rust 核心（FRB） | ⛔ 本端为 Kotlin 本地仓库；DTO 语义与 Rust 对齐，可后续替换桥接 |

## 四、发版流程

| 环节 | 状态 |
| --- | --- |
| 版本单一来源 + sync-version | ✅ `apps/desktop/package.json` → androidApp/desktopApp |
| CI：版本门禁 + 对标门禁 + 单测 + APK | ✅ `.github/workflows/mobile-cmp.yml` |
| Release：AAB/APK + 桌面产物 + GitHub Release | ✅ `mobile-cmp-release.yml` |
| 签名密钥环境变量注入 | ✅ 仓库不存密钥 |
| MSI/DMG/DEB | ✅ 配置完成；Windows MSI 本机产出 |
| iOS framework CI | ✅ macOS job（本机未跑） |
| 灰度 / 回滚 | 🟡 文档定义，需商店账号执行 |

## 五、验证命令

```bash
cd apps/mobile-cmp
./gradlew :composeApp:desktopTest        # 66/66
./gradlew :androidApp:assembleDebug      # APK 16.4MB
./gradlew :desktopApp:packageMsi         # MSI 62MB（chcp 65001 + WiX 3.11）
node scripts/sync-version.mjs --check
node scripts/parity-check.mjs
```

> 结论：上一轮列出的功能差距已全部关闭或给出明确边界（S3/OSS、冲突页、自动备份、周回顾、
> 绝对日期、通知历史、TodayStrip、附件预览、周/议程/时间轴）。剩余项集中在 iOS 平台能力
> （本机无 macOS 运行时）与 Kotlin 本地仓库替代 FRB Rust 核心的架构边界；核心日常工作流
> 与发版链路可完整使用。
