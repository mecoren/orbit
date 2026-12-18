// NLP 快速输入规则解析器 v2（对齐 Tauri `shared/parse-quick-input.ts`，docs/13 §五 F4）。
//
// 纯函数、零框架依赖。语法（中文优先，大小写敏感仅限拉丁 token）：
//   日期：今天/明天/后天/大后天 | 今晚/明晚 | 周X·星期X·礼拜X |
//         下周X·下星期X·下礼拜X | M月d日·M月d号（今年已过则顺延一年）
//   时刻：HH:mm（含全角冒号）| 时段词+X点(半) | X点半·X点钟 | 今晚/明晚X点
//   时长：N小时 / N分钟 / Nh·NH / N小时M分钟 / 半小时
//   重复：每天 | 每周X | 每周 | 每月X号 | 每月
//   优先级：!1 ~ !5（!6+ 不识别，原样保留）
//   项目：#名称 —— 精确匹配优先，其次前缀命中
//   标签：@名称 —— 同上，可出现多个（去重）
//
// 组合规则：显式日期 token 与时刻组合；无日期时取重复锚点，再无则默认今天；
// 纯时刻已过顺延明天。边界规则：长词优先、命中区间互斥、未匹配 token 原样保留。

export interface QuickInputContext {
  projects: { id: number; title: string }[];
  labels: { id: number; title: string }[];
  now: Date;
}

/** 重复规则解析结果（todo_tasks.repeat_* 三列的子集） */
export interface ParsedRepeat {
  /** 1 按天 2 按周 3 按月 */
  mode: number;
  /** 间隔数（NLP 恒 1） */
  after: number;
  /** 星期几位掩码 bit0=周一…bit6=周日（仅周档；0 = 按 due 的星期） */
  weekdays: number;
}

export interface ParsedQuickInput {
  /** 剥离全部命中 token 并收敛空白后的标题 */
  title: string;
  dueDate: Date | null;
  /** true = dueDate 时刻位来自显式时刻 token，消费端勿再归一零点/视图 18 点 */
  dueHasTime: boolean;
  /** 1-5；0 = 输入中未指定 */
  priority: number;
  projectId: number | null;
  labelIds: number[];
  /** 预计时长（分钟）；null = 未命中 */
  durationMinutes: number | null;
  repeat: ParsedRepeat | null;
}

const WEEKDAY_CN: Record<string, number> = { 一: 1, 二: 2, 三: 3, 四: 4, 五: 5, 六: 6, 日: 0, 天: 0 };
const RELATIVE_DAYS: Record<string, number> = { 今天: 0, 明天: 1, 大后天: 3, 后天: 2 };
// bounded: 固定 3 元素源码字面量集（永不增长，无淘汰需求）
const PM_PARTS = new Set(["下午", "傍晚", "晚上"]);

function addDays(date: Date, days: number): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
}

function startOfDay(date: Date): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

function nextMondayDelta(now: Date): number {
  return ((8 - now.getDay()) % 7) || 7;
}

function nextWeekWeekday(now: Date, wd: number): Date {
  const posFromMonday = (wd + 6) % 7;
  return addDays(now, nextMondayDelta(now) + posFromMonday);
}

function nextMonthlyAnchor(now: Date, dayOfMonth: number): Date | null {
  for (let add = 0; add < 12; add++) {
    const cand = new Date(now.getFullYear(), now.getMonth() + add, dayOfMonth);
    if (cand.getDate() !== dayOfMonth) continue;
    if (cand.getTime() >= startOfDay(now).getTime()) return cand;
  }
  return null;
}

export function parseQuickInput(raw: string, ctx: QuickInputContext): ParsedQuickInput {
  interface Strip { start: number; end: number }
  const strips: Strip[] = [];
  let dueDate: Date | null = null;
  let priority = 0;
  let projectId: number | null = null;
  const labelIds: number[] = [];
  let durationMinutes: number | null = null;
  let repeat: ParsedRepeat | null = null;
  let repeatAnchor: Date | null = null;
  let timeToken: { h: number; m: number } | null = null;

  let dueDateStart = -1;
  let timeStart = -1;

  const setDueDate = (start: number, d: Date): void => {
    if (start >= dueDateStart) {
      dueDate = d;
      dueDateStart = start;
    }
  };

  const setTime = (start: number, h: number, m: number): void => {
    if (start >= timeStart) {
      timeToken = { h, m };
      timeStart = start;
    }
  };

  const overlaps = (start: number, end: number) =>
    strips.some((s) => start < s.end && s.start < end);

  const take = (re: RegExp, consume: (m: RegExpExecArray) => boolean): void => {
    re.lastIndex = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(raw)) !== null) {
      const end = m.index + m[0].length;
      if (overlaps(m.index, end)) continue;
      if (!consume(m)) continue;
      strips.push({ start: m.index, end });
      if (m[0].length === 0) re.lastIndex++;
    }
  };

  // ---- 重复（先于 周X/M月d日：每周X 内含 周X，先到先得防拆词）----
  take(/每月(\d{1,2})[日号]/g, (m) => {
    const anchor = nextMonthlyAnchor(ctx.now, Number(m[1]));
    if (anchor == null) return false;
    repeat = { mode: 3, after: 1, weekdays: 0 };
    repeatAnchor = anchor;
    return true;
  });
  take(/每周([一二三四五六日天])/g, (m) => {
    const wd = WEEKDAY_CN[m[1]];
    repeat = { mode: 2, after: 1, weekdays: 1 << ((wd + 6) % 7) };
    repeatAnchor = addDays(ctx.now, (wd - ctx.now.getDay() + 7) % 7);
    return true;
  });
  take(/(每天|每周|每月)/g, (m) => {
    if (m[1] === "每月" && /^\s*\d{1,2}\s*[日号]/.test(raw.slice(m.index + m[0].length))) {
      return false;
    }
    repeat = {
      mode: m[1] === "每天" ? 1 : m[1] === "每周" ? 2 : 3,
      after: 1,
      weekdays: 0,
    };
    repeatAnchor = addDays(ctx.now, 0);
    return true;
  });

  // ---- 今晚/明晚X点（组合词：日期 + 晚间 12 小时制时刻），先于裸 今晚/明晚 ----
  take(/(今晚|明晚)\s*(\d{1,2})\s*点(?:钟)?(半)?/g, (m) => {
    const h = Number(m[2]);
    if (h < 1 || h > 12) return false;
    setDueDate(m.index, addDays(ctx.now, m[1] === "明晚" ? 1 : 0));
    setTime(m.index, h < 12 ? h + 12 : 12, m[3] != null ? 30 : 0);
    return true;
  });
  take(/(今晚|明晚)/g, (m) => {
    setDueDate(m.index, addDays(ctx.now, m[1] === "明晚" ? 1 : 0));
    return true;
  });

  // ---- 相对日词（大后天 必须列在 后天 前，保证长词优先）----
  take(/(大后天|后天|明天|今天)/g, (m) => {
    setDueDate(m.index, addDays(ctx.now, RELATIVE_DAYS[m[1]]));
    return true;
  });
  // ---- 下周X ----
  take(/(?:下周|下星期|下礼拜)([一二三四五六日天])/g, (m) => {
    setDueDate(m.index, nextWeekWeekday(ctx.now, WEEKDAY_CN[m[1]]));
    return true;
  });
  // ---- 周X（未来最近，含今天）----
  take(/(?:周|星期|礼拜)([一二三四五六日天])/g, (m) => {
    const delta = (WEEKDAY_CN[m[1]] - ctx.now.getDay() + 7) % 7;
    setDueDate(m.index, addDays(ctx.now, delta));
    return true;
  });
  // ---- M月d日 / M月d号 ----
  take(/(\d{1,2})月(\d{1,2})[日号]/g, (m) => {
    const month = Number(m[1]) - 1;
    const dayOfMonth = Number(m[2]);
    if (month < 0 || month > 11 || dayOfMonth < 1 || dayOfMonth > 31) return false;
    const cand = new Date(ctx.now.getFullYear(), month, dayOfMonth);
    if (cand.getDate() !== dayOfMonth) return false;
    if (cand.getTime() < startOfDay(ctx.now).getTime()) {
      cand.setFullYear(cand.getFullYear() + 1);
    }
    setDueDate(m.index, cand);
    return true;
  });

  // ---- 时刻：时段词 + X点(半) ----
  take(/(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\s*(\d{1,2})\s*点(?:钟)?(半)?/g, (m) => {
    const part = m[1];
    const h = Number(m[2]);
    if (part === "中午") {
      if (h === 12) setTime(m.index, 12, m[3] != null ? 30 : 0);
      else if (h === 1 || h === 2) setTime(m.index, h + 12, m[3] != null ? 30 : 0);
      else if (h === 11) setTime(m.index, 11, m[3] != null ? 30 : 0);
      else return false;
      return true;
    }
    if (h > 12) return false;
    if (PM_PARTS.has(part)) setTime(m.index, h < 12 ? h + 12 : 12, m[3] != null ? 30 : 0);
    else setTime(m.index, h, m[3] != null ? 30 : 0);
    return true;
  });
  // ---- 时刻：X点半 / X点钟 ----
  take(/(\d{1,2})\s*点(?:钟|半)/g, (m) => {
    const h = Number(m[1]);
    if (h > 23) return false;
    setTime(m.index, h, m[0].endsWith("半") ? 30 : 0);
    return true;
  });
  // ---- 时刻：HH:mm ----
  take(/(\d{1,2})[:：](\d{2})/g, (m) => {
    const s = m.index;
    const e = s + m[0].length;
    if (s > 0 && /[0-9]/.test(raw[s - 1]!)) return false;
    const next = raw[e];
    if (next != null && /[0-9:：]/.test(next)) return false;
    const h = Number(m[1]);
    const min = Number(m[2]);
    if (h > 23 || min > 59) return false;
    setTime(s, h, min);
    return true;
  });

  // ---- 优先级 !1-!5 ----
  take(/!([1-5])(?!\d)/g, (m) => {
    priority = Number(m[1]);
    return true;
  });
  // ---- 项目 #名称 ----
  take(/#([^\s#!@，。；、！？,.;;!?()（）[\]【】""''"]+)/g, (m) => {
    const name = m[1];
    const hit =
      ctx.projects.find((p) => p.title === name) ??
      ctx.projects.find((p) => p.title.startsWith(name));
    if (!hit) return false;
    projectId = hit.id;
    return true;
  });
  // ---- 标签 @名称 ----
  take(/@([^\s#!@，。；、！？,.;;!?()（）[\]【】""''"]+)/g, (m) => {
    const name = m[1];
    const hit =
      ctx.labels.find((l) => l.title === name) ??
      ctx.labels.find((l) => l.title.startsWith(name));
    if (!hit) return false;
    if (!labelIds.includes(hit.id)) labelIds.push(hit.id);
    return true;
  });

  // ---- 时长 ----
  take(/(\d+)\s*个?小时\s*(\d{1,2})\s*分钟/g, (m) => {
    durationMinutes = Number(m[1]) * 60 + Number(m[2]);
    return true;
  });
  take(/半\s*个?小时/g, (m) => {
    if (m.index > 0 && /[0-9一两几个]/.test(raw[m.index - 1]!)) return false;
    const next = raw[m.index + m[0].length];
    if (next != null && /[后之以内]/.test(next)) return false;
    durationMinutes = 30;
    return true;
  });
  take(/(\d+(?:\.\d+)?)\s*(?:个?小时|分钟|[hH])/g, (m) => {
    const e = m.index + m[0].length;
    const next = raw[e];
    if (next != null && /[0-9a-zA-Z]/.test(next)) return false;
    if (next != null && /[后之以内]/.test(next)) return false;
    const n = Number(m[1]);
    durationMinutes = /[hH]|小时/.test(m[0]) ? Math.round(n * 60) : n;
    return true;
  });

  // ---- 时刻与日期/重复锚点组合 ----
  const dateToken = dueDate as Date | null;
  const repRule = repeat as ParsedRepeat | null;
  const repAnchorDay = repeatAnchor as Date | null;
  const timeTok = timeToken as { h: number; m: number } | null;

  let finalDue = dateToken;
  if (finalDue == null && repAnchorDay != null) finalDue = repAnchorDay;
  let dueHasTime = false;
  if (timeTok != null) {
    if (finalDue == null) finalDue = startOfDay(ctx.now);
    const combined = new Date(
      finalDue.getFullYear(),
      finalDue.getMonth(),
      finalDue.getDate(),
      timeTok.h,
      timeTok.m,
    );
    if (
      dateToken == null &&
      combined.getTime() < ctx.now.getTime() &&
      (repRule == null || repRule.mode === 1)
    ) {
      combined.setDate(combined.getDate() + 1);
    }
    finalDue = combined;
    dueHasTime = true;
  }

  // ---- 剥离命中区间并收敛空白 ----
  let title = "";
  let cursor = 0;
  for (const s of [...strips].sort((a, b) => a.start - b.start)) {
    title += raw.slice(cursor, s.start);
    cursor = s.end;
  }
  title += raw.slice(cursor);

  return {
    title: title.replace(/\s{2,}/g, " ").trim(),
    dueDate: finalDue,
    dueHasTime,
    priority,
    projectId,
    labelIds,
    durationMinutes,
    repeat: repRule,
  };
}
