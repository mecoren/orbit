// 设置跨分区搜索目录（对齐 GPUI `ui/settings.rs::SETTINGS_CATALOG` 与 Rune 搜索目录）。
// 仅静态可检索标题与关键词；点击结果切到对应分区。动态数据（模板/冲突记录等）由本目录覆盖入口。
import type { SettingsSectionKey } from "./store";

export interface SettingsSearchEntry {
  section: SettingsSectionKey;
  title: string;
  keywords?: string;
}

export const SETTINGS_SEARCH_CATALOG: SettingsSearchEntry[] = [
  // 外观
  { section: "appearance", title: "主题模式", keywords: "theme 浅色 深色 跟随系统" },
  { section: "appearance", title: "字体家族", keywords: "字体族 字体 font family 系统默认" },
  { section: "appearance", title: "字号", keywords: "font size 很小 标准 大" },
  { section: "appearance", title: "字重", keywords: "font weight 细 粗" },
  { section: "appearance", title: "界面密度", keywords: "density 紧凑 舒适 宽松" },
  { section: "appearance", title: "减弱动态效果", keywords: "减少动效 motion 动画" },
  // 数据
  { section: "data", title: "数据目录", keywords: "data dir 路径 打开" },
  { section: "data", title: "数据库", keywords: "database sqlite sqlcipher 加密" },
  { section: "data", title: "回收站", keywords: "trash 保留 天数" },
  { section: "data", title: "开机自启", keywords: "auto start 启动 登录" },
  { section: "data", title: "平台能力", keywords: "platform 能力 支持" },
  { section: "data", title: "附件缓存", keywords: "attachment cache 清理" },
  { section: "data", title: "明文导出", keywords: "export json 明文" },
  { section: "data", title: "日历导出", keywords: "ics 日历 导出" },
  { section: "data", title: "CSV 导入", keywords: "csv import 导入" },
  { section: "data", title: "数据库维护", keywords: "维护 vacuum 优化" },
  { section: "data", title: "云端孤儿附件", keywords: "cloud orphan 附件 孤儿" },
  // 待办
  { section: "todo", title: "默认视图", keywords: "default view 布局" },
  { section: "todo", title: "排序方式", keywords: "sort 排序 方向" },
  { section: "todo", title: "已完成", keywords: "done 显示 隐藏" },
  { section: "todo", title: "回收站保留", keywords: "trash retention 保留期" },
  { section: "todo", title: "描述预览", keywords: "desc preview 描述 悬停" },
  { section: "todo", title: "预览延迟", keywords: "delay 延迟" },
  { section: "todo", title: "持续提醒", keywords: "reminder 提醒 间隔" },
  { section: "todo", title: "每日摘要", keywords: "digest 摘要 每日" },
  { section: "todo", title: "摘要时刻", keywords: "digest time 时刻" },
  { section: "todo", title: "今日摘要预览", keywords: "digest preview 预览" },
  // 日历
  { section: "calendar", title: "内置节假日", keywords: "holiday 节假日 缓存" },
  { section: "calendar", title: "上次更新", keywords: "holiday updated 更新" },
  { section: "calendar", title: "上次尝试", keywords: "holiday attempt 尝试" },
  { section: "calendar", title: "连续失败", keywords: "failure 失败" },
  { section: "calendar", title: "更新时机", keywords: "holiday refresh 时机" },
  { section: "calendar", title: "按年补写", keywords: "holiday year 补写 三年" },
  { section: "calendar", title: "补写范围", keywords: "range 范围" },
  // 安全
  { section: "security", title: "主密码", keywords: "master password 密码 加密" },
  { section: "security", title: "修改", keywords: "change password 修改" },
  { section: "security", title: "清除主密码", keywords: "remove password 清除" },
  { section: "security", title: "启用加密", keywords: "enable encrypt 加密" },
  { section: "security", title: "当前密码", keywords: "current password" },
  { section: "security", title: "新密码", keywords: "new password" },
  { section: "security", title: "确认新密码", keywords: "confirm password" },
  // 同步
  { section: "sync", title: "协议", keywords: "protocol webdav s3 oss" },
  { section: "sync", title: "同步账本", keywords: "ledger 账本" },
  { section: "sync", title: "上次同步", keywords: "last sync 同步" },
  { section: "sync", title: "推送水位线", keywords: "push watermark" },
  { section: "sync", title: "拉取水位线", keywords: "pull watermark" },
  { section: "sync", title: "远端清单", keywords: "manifest 清单" },
  { section: "sync", title: "本机设备", keywords: "device 设备" },
  { section: "sync", title: "同步密码", keywords: "sync password 密码" },
  { section: "sync", title: "修改同步密码", keywords: "change sync password" },
  { section: "sync", title: "密钥方案", keywords: "crypto scheme 密钥" },
  { section: "sync", title: "密钥包", keywords: "crypto bundle 密钥包" },
  { section: "sync", title: "云端重加密", keywords: "rekey 重加密" },
  { section: "sync", title: "服务器", keywords: "server endpoint 地址" },
  { section: "sync", title: "存储桶", keywords: "bucket 存储桶" },
  { section: "sync", title: "区域", keywords: "region 区域" },
  { section: "sync", title: "用户名", keywords: "username 用户名" },
  { section: "sync", title: "密码", keywords: "password 密码" },
  { section: "sync", title: "根路径", keywords: "root path 路径" },
  { section: "sync", title: "间隔(分钟)", keywords: "interval 间隔" },
  { section: "sync", title: "自动同步", keywords: "auto sync 自动" },
  { section: "sync", title: "随改同步", keywords: "sync on change 随改" },
  { section: "sync", title: "退出时同步", keywords: "sync on exit 退出" },
  { section: "sync", title: "超时(秒)", keywords: "timeout 超时" },
  { section: "sync", title: "跳过 TLS 校验", keywords: "tls ssl 校验" },
  { section: "sync", title: "会话令牌", keywords: "session token 令牌" },
  { section: "sync", title: "确认断开", keywords: "disconnect 断开" },
  // 备份
  { section: "backup", title: "自动备份", keywords: "auto backup 备份" },
  { section: "backup", title: "备份时刻", keywords: "backup time 时刻" },
  { section: "backup", title: "每小时分钟", keywords: "minute 分钟" },
  { section: "backup", title: "星期几", keywords: "weekday 星期" },
  { section: "backup", title: "月份", keywords: "month 月份" },
  { section: "backup", title: "每月日期", keywords: "day 日期" },
  { section: "backup", title: "保留策略", keywords: "retention 保留" },
  { section: "backup", title: "副本", keywords: "copies 副本" },
  { section: "backup", title: "下次备份", keywords: "next backup 下次" },
  { section: "backup", title: "设备", keywords: "device 设备" },
  { section: "backup", title: "立即备份", keywords: "backup now 立即" },
  { section: "backup", title: "备份文件", keywords: "backup file 文件" },
  { section: "backup", title: "云端文件", keywords: "cloud file 云端" },
  // 快捷键
  { section: "shortcuts", title: "命令面板", keywords: "command palette 快捷键" },
  { section: "shortcuts", title: "新建任务", keywords: "new task 快捷键" },
  { section: "shortcuts", title: "全局搜索", keywords: "search 搜索" },
  { section: "shortcuts", title: "撤销删除", keywords: "undo 撤销" },
  { section: "shortcuts", title: "帮助面板", keywords: "help 帮助" },
  { section: "shortcuts", title: "列表导航", keywords: "navigation 导航" },
  { section: "shortcuts", title: "任务详情", keywords: "detail 详情" },
  // 模板
  { section: "templates", title: "模板", keywords: "template 模板" },
  { section: "templates", title: "新建模板", keywords: "new template 新建" },
  { section: "templates", title: "名称", keywords: "name 名称" },
  { section: "templates", title: "标题", keywords: "title 标题" },
  { section: "templates", title: "备注", keywords: "note 备注" },
  { section: "templates", title: "优先级", keywords: "priority 优先级" },
  { section: "templates", title: "截止偏移", keywords: "due offset 截止" },
  { section: "templates", title: "子任务", keywords: "subtask 子任务" },
  // 冲突记录
  { section: "conflicts", title: "冲突记录", keywords: "conflict 冲突" },
  { section: "conflicts", title: "清空记录", keywords: "clear 清空" },
  // 通知
  { section: "notifications", title: "通知历史", keywords: "notification 通知" },
  { section: "notifications", title: "记录数", keywords: "count 记录" },
  { section: "notifications", title: "提醒", keywords: "reminder 提醒" },
  // 诊断
  { section: "diagnostics", title: "数据库体积", keywords: "db size 体积" },
  { section: "diagnostics", title: "墓碑行数", keywords: "tombstone 墓碑" },
  { section: "diagnostics", title: "本地未使用附件", keywords: "unused attachment 附件" },
  { section: "diagnostics", title: "数据库维护", keywords: "maintenance 维护" },
  { section: "diagnostics", title: "孤儿数据桶", keywords: "orphan 孤儿" },
  { section: "diagnostics", title: "单向同步", keywords: "push only 单向" },
  { section: "diagnostics", title: "采集结果", keywords: "runtime 采集" },
  { section: "diagnostics", title: "日志目录", keywords: "log dir 日志" },
  { section: "diagnostics", title: "最新日志", keywords: "log 日志" },
  { section: "diagnostics", title: "日志清单", keywords: "log list 日志" },
  { section: "diagnostics", title: "平台", keywords: "platform 平台" },
  { section: "diagnostics", title: "系统", keywords: "system 系统" },
  { section: "diagnostics", title: "Mica 支持", keywords: "mica 材质" },
  { section: "diagnostics", title: "系统透明效果", keywords: "transparency 透明" },
  { section: "diagnostics", title: "请求材质", keywords: "material 材质" },
  { section: "diagnostics", title: "设置文件", keywords: "settings file 设置文件" },
  // 测试数据
  { section: "testData", title: "测试数据", keywords: "test data 示例数据" },
  { section: "testData", title: "播种", keywords: "seed 生成" },
  { section: "testData", title: "清除示例数据", keywords: "clear 清除" },
];

function fold(text: string): string {
  return text.toLowerCase();
}

export function searchSettings(query: string): SettingsSearchEntry[] {
  const needle = fold(query.trim());
  if (!needle) return [];
  const tokens = needle.split(/\s+/).filter(Boolean);
  return SETTINGS_SEARCH_CATALOG.filter((entry) => {
    const haystack = fold(`${entry.title} ${entry.keywords ?? ""}`);
    return tokens.every((token) => haystack.includes(token));
  });
}
