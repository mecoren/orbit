// 关于页 / 诊断页的运行时信息格式化（纯函数；壳版本随 nsh nightly 升级单点更新）。

/** 本轮锁定并在“关于”页展示的 nsh 运行时版本（与 nsh --version / nsh-core 同版）。 */
export const NSH_SHELL_VERSION = "0.11.1 (152dd30 nightly 2026-12-29)";
export const NSH_SHELL_LABEL = `Native Shell ${NSH_SHELL_VERSION}`;
export const ORBIT_LICENSE = "MIT";
export const ORBIT_STACK_LABEL = "Rust orbit-core · nsh 原生原语 · nsh/base";

export function platformArchLabel(platform?: string | null, arch?: string | null): string {
  const os = (platform ?? "").trim();
  const cpu = (arch ?? "").trim();
  if (!os && !cpu) return "未知";
  if (!cpu) return os;
  if (!os) return cpu;
  return `${os} ${cpu}`;
}

export function databaseModeLabel(encrypted?: boolean | null): string {
  if (encrypted == null) return "加载中…";
  return encrypted ? "SQLCipher 加密" : "明文";
}

export function databaseModeDetail(encrypted?: boolean | null): string {
  if (encrypted == null) return "读取数据库状态…";
  return encrypted
    ? "数据库以 SQLCipher 加密存储，启动需主密码解锁"
    : "未设置主密码，数据库以明文存储；可在「安全」中启用加密";
}

export interface PerfStatsLike {
  fps: number;
  dropped: number;
  memory: number | null;
}

/** 诊断页运行时采样读数（NSH 无 DOM/JS 堆等价 API，以 FPS/掉帧/进程内存替代）。 */
export function perfStatsSummary(stats: PerfStatsLike | null, enabled: boolean): string {
  if (!enabled) return "按需采样帧率 / 掉帧 / 进程内存（无头或平台不支持时显示暂不可用）";
  if (stats == null) return "采样中，约 1 秒后出读数…";
  const memory =
    stats.memory == null ? "内存未知" : `内存 ${(stats.memory / 1024 / 1024).toFixed(1)} MB`;
  const dropped = `${(Math.max(0, Math.min(1, stats.dropped)) * 100).toFixed(1)}%`;
  return `${stats.fps.toFixed(1)} FPS · 掉帧 ${dropped} · ${memory}`;
}

export function logPathSummary(logFile?: string | null): string {
  const path = (logFile ?? "").trim();
  return path || "当前平台无独立日志文件（日志走系统统一输出）";
}

/** 更新日志分类计数（Arke 版本行口径）：「新增 N · 修复 N · 优化 N · 其他 N」。 */
export function changelogCountsText(changes: Array<{ category: string }>): string {
  const labels: Array<[string, string]> = [
    ["feature", "新增"],
    ["fix", "修复"],
    ["refactor", "优化"],
    ["chore", "其他"],
  ];
  const counts: string[] = [];
  for (const [key, label] of labels) {
    const count = changes.filter((change) => change.category === key).length;
    if (count > 0) counts.push(`${label} ${count}`);
  }
  return counts.join(" · ");
}
