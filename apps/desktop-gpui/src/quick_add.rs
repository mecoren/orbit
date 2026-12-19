// apps/desktop-gpui/src/quick_add.rs
//! 快速输入自然语言解析器（TS `parse-quick-input.ts` v2 的 Rust 移植）。
//!
//! 纯函数、零框架依赖：GPUI 壳的快速添加栏与任务详情共用同一份解析规则。
//! 语义与 `apps/desktop-tauri/src/features/todo/shared/parse-quick-input.ts` 逐条对齐，
//! 双端共享金标向量见 `parse-quick-input-vectors.json`（本文件单测全量断言）。
//!
//! 语法（中文优先；大小写敏感仅限拉丁 token）：
//!   日期：今天/明天/后天/大后天 | 今晚/明晚（=当天/次日零点，无显式时刻不猜）|
//!         周X·星期X·礼拜X（未来最近，含今天）|
//!         下周X·下星期X·下礼拜X（下周一为首周的对应日）|
//!         M月d日·M月d号（今年已过则顺延一年）
//!   时刻：HH:mm（含全角冒号）| 时段词+X点(半)（凌晨/清晨/早上/上午/中午/下午/
//!         傍晚/晚上；中午仅认 11/12/1/2 点的口语窗口）| X点半·X点钟（裸数字
//!         无「半/钟」后缀不识别，防「三点原因」枚举误伤）| 今晚/明晚X点
//!   时长：N小时 / N分钟 / Nh·NH / N小时M分钟（组合）/ 半小时；
//!         「一个半小时」「30分钟后」这类歧义/相对语一律不识别保原文
//!   重复：每天 | 每周X | 每周 | 每月X号 | 每月 —— 映射 repeat_mode/after/weekdays
//!   优先级：!1 ~ !5（!6+ 不识别，原样保留）
//!   项目：#名称（精确匹配优先，其次第一个前缀命中）
//!   标签：@名称（同上，可出现多个并去重）
//!
//! 组合规则：显式日期 token 与时刻组合；无日期时取重复锚点，再无则默认今天；
//! 纯时刻已过顺延明天（按天重复同样顺延）。重复不覆盖显式日期 token。
//!
//! 边界规则：长词优先、命中区间互斥、未匹配 token 原样保留（歧义不猜测）；
//! 时刻/时长对前后文做守卫（数字粘连、相对语后缀）；#/@ 名称以空白或中英文
//! 常用标点收尾；剥离后把 2 个以上的空白收敛成一个空格再去首尾空白。
//!
//! JS `Date` 的本地时区语义用 chrono::Local 复刻：本地日历域加减天、月/日越界
//! 按 `new Date(y, m, d)` 静默进位、日界取本地零点、`getDay()` 0=周日。
// 该模块按「纯函数共享逻辑」先落地，接入快速添加栏/详情页前在 bin 编译中暂无调用点；
// 金标向量与 TS 用例由 `cargo test --bin orbit-gpui quick_add` 全量覆盖，故整体放行 dead_code。
#![allow(dead_code)]

use chrono::{
    DateTime, Datelike, Duration, Local, LocalResult, NaiveDate, NaiveDateTime, TimeZone,
};

/// 项目引用（`#名称` 的匹配目标）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRef {
    pub id: i64,
    pub title: String,
}

/// 标签引用（`@名称` 的匹配目标）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelRef {
    pub id: i64,
    pub title: String,
}

/// 解析上下文：候选项目/标签与「现在」的本地时区毫秒时间戳。
#[derive(Debug, Clone, Copy)]
pub struct QuickInputContext<'a> {
    pub projects: &'a [ProjectRef],
    pub labels: &'a [LabelRef],
    pub now_ms: i64,
}

/// 重复规则解析结果（todo_tasks.repeat_* 三列的子集；结束条件不参与 NLP）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedRepeat {
    /// 1 按天 / 2 按周 / 3 按月（与 repeat_mode 列同口径）。
    pub mode: i32,
    /// 间隔数（NLP 恒 1）。
    pub after: i32,
    /// 星期几位掩码 bit0=周一…bit6=周日（仅周档；0 = 按 due 的星期）。
    pub weekdays: i32,
}

/// 解析结果（剥离命中 token 后的标题 + 各字段；字段口径与 TS 版本一一对应）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuickInput {
    /// 剥离全部命中 token 并收敛空白后的标题。
    pub title: String,
    /// 到期时间（本地时区毫秒时间戳）；None = 未命中任何日期/时刻/重复锚点。
    pub due_date: Option<i64>,
    /// true = due_date 的时刻位来自显式时刻 token（消费端勿再归一零点 / 视图 18 点）。
    pub due_has_time: bool,
    /// 1-5；0 = 输入中未指定。
    pub priority: i32,
    pub project_id: Option<i64>,
    pub label_ids: Vec<i64>,
    /// 预计时长（分钟）；None = 未命中。
    pub duration_minutes: Option<i64>,
    /// 命中即非 None；due_date 同时给出锚点日（无显式日期时）。
    pub repeat: Option<ParsedRepeat>,
}

// ---------------------------------------------------------------------------
// 本地时区日期工具（复刻 JS Date 的本地日历语义）
// ---------------------------------------------------------------------------

/// 毫秒时间戳 → 本地时区时刻。
fn to_local(ms: i64) -> DateTime<Local> {
    Local
        .timestamp_millis_opt(ms)
        .earliest()
        .expect("毫秒时间戳必然可转本地时间")
}

/// 本地 NaiveDateTime → 毫秒时间戳。
///
/// 夏令时空档（本地时刻不存在）按 JS `new Date(...)` 的口径向前顺延到第一个可表示时刻。
fn local_from_naive(naive: NaiveDateTime) -> i64 {
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.timestamp_millis(),
        LocalResult::Ambiguous(dt, _) => dt.timestamp_millis(),
        LocalResult::None => {
            for minutes in 1..=180 {
                if let Some(dt) = Local
                    .from_local_datetime(&(naive + Duration::minutes(minutes)))
                    .earliest()
                {
                    return dt.timestamp_millis();
                }
            }
            naive.and_utc().timestamp_millis()
        }
    }
}

/// 复刻 `new Date(year, month0, day, hour, minute)`：月/日越界静默进位（如 2月30日 → 3月2日）。
fn js_local_ms(year: i64, month0: i64, day: i64, hour: i64, minute: i64) -> i64 {
    let total_months = year * 12 + month0;
    let y = total_months.div_euclid(12);
    let m0 = total_months.rem_euclid(12);
    let base =
        NaiveDate::from_ymd_opt(y as i32, (m0 + 1) as u32, 1).expect("年份在 chrono 可表示范围内");
    let date = base
        .checked_add_signed(Duration::days(day - 1))
        .expect("日期偏移在 chrono 可表示范围内");
    let naive = date
        .and_hms_opt(hour as u32, minute as u32, 0)
        .expect("时刻已由调用方校验");
    local_from_naive(naive)
}

/// 本地年 / 月（0 起）/ 日。
fn js_ymd(ms: i64) -> (i64, i64, i64) {
    let dt = to_local(ms);
    (dt.year() as i64, dt.month0() as i64, dt.day() as i64)
}

/// JS `Date.prototype.getDay()`：0=周日 … 6=周六。
fn js_weekday(ms: i64) -> i64 {
    to_local(ms).weekday().num_days_from_sunday() as i64
}

/// 当日本地零点（对应 date-utils 的 startOfDay）。
fn start_of_day_ms(ms: i64) -> i64 {
    let (y, m0, d) = js_ymd(ms);
    js_local_ms(y, m0, d, 0, 0)
}

/// 加/减 N 天并归零到当日零点（对应 date-utils 的 addDays）。
fn add_days_ms(ms: i64, days: i64) -> i64 {
    let (y, m0, d) = js_ymd(ms);
    js_local_ms(y, m0, d + days, 0, 0)
}

/// 加 N 天但保留本地墙钟时刻（对应 `Date.prototype.setDate` 的「已过顺延明天」）。
fn add_days_keep_time_ms(ms: i64, days: i64) -> i64 {
    let naive = to_local(ms).naive_local();
    local_from_naive(naive + Duration::days(days))
}

/// 距下一个周一的天数（今天为周一也取下周一），与 TS `nextMondayDelta` 同口径。
fn next_monday_delta(now_ms: i64) -> i64 {
    let delta = (8 - js_weekday(now_ms)) % 7;
    if delta == 0 { 7 } else { delta }
}

/// 下周的周 X（周一为首日；wd 为 JS 星期 0=周日）。
fn next_week_weekday(now_ms: i64, wd: i64) -> i64 {
    let pos_from_monday = (wd + 6) % 7; // 周一=0 … 周日=6
    add_days_ms(now_ms, next_monday_delta(now_ms) + pos_from_monday)
}

/// 未来最近的 X 号（含今天；目标月无该日号则顺延，如 31 号跳过小月）。
///
/// ① 重复锚点规则之一：按本地日界从当月开始逐月找第一个「存在该日号且不早于今天」的月，
/// 因此「每月15号」在 26 号输入会落到下月 15 号，「每月31号」在 8 月会落到 8 月 31 号。
fn next_monthly_anchor(now_ms: i64, day: i64) -> Option<i64> {
    let (year, month0, _) = js_ymd(now_ms);
    let today_start = start_of_day_ms(now_ms);
    for add in 0..12 {
        let cand = js_local_ms(year, month0 + add, day, 0, 0);
        // JS Date 会把「31 号」在小月静默滚到下月 —— getDate 不符即该月无此日号
        if js_ymd(cand).2 != day {
            continue;
        }
        if cand >= today_start {
            return Some(cand);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 文本扫描工具（JS 正则语义的最小实现：按字符边界推进 + 逐候选起点回溯）
// ---------------------------------------------------------------------------

/// 单个命中区间（字节偏移，半开区间）。
#[derive(Debug, Clone, Copy)]
struct Strip {
    start: usize,
    end: usize,
}

/// 一次模式命中的捕获数据：绝大多数规则只用到其中几个字段。
#[derive(Debug, Clone, Copy)]
struct Cap {
    start: usize,
    end: usize,
    /// 第一个数字捕获（日号 / JS 星期值 / 小时 …）。
    a: i64,
    /// 第二个数字捕获（月内日号 / 分钟 …）。
    b: i64,
    /// 小数捕获（时长模式用）。
    f: f64,
    /// 是否带「半」后缀。
    half: bool,
    /// 词形变体编号（时段词 / 每晚组合词 / 每天·每周·每月 等）。
    variant: usize,
}

impl Cap {
    fn at(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            a: 0,
            b: 0,
            f: 0.0,
            half: false,
            variant: 0,
        }
    }
}

fn char_at(s: &str, i: usize) -> Option<char> {
    s.get(i..)?.chars().next()
}

fn next_boundary(s: &str, i: usize) -> usize {
    i + s[i..].chars().next().map_or(1, char::len_utf8)
}

fn prev_char(s: &str, i: usize) -> Option<char> {
    s.get(..i)?.chars().next_back()
}

fn starts(s: &str, i: usize, lit: &str) -> bool {
    s.get(i..).is_some_and(|rest| rest.starts_with(lit))
}

/// 跳过 JS `\s`（空白），返回跳过后的字节偏移。
fn skip_ws(s: &str, mut i: usize) -> usize {
    while let Some(c) = char_at(s, i) {
        if c.is_whitespace() {
            i += c.len_utf8();
        } else {
            break;
        }
    }
    i
}

/// 从 i 起最多读 max 个 ASCII 数字，返回个数。
fn ascii_digits(s: &str, i: usize, max: usize) -> usize {
    let mut n = 0usize;
    let mut j = i;
    while n < max {
        match s.as_bytes().get(j) {
            Some(b) if b.is_ascii_digit() => {
                j += 1;
                n += 1;
            }
            _ => break,
        }
    }
    n
}

/// 从 i 起读全部连续 ASCII 数字，返回个数。
fn ascii_digits_unbounded(s: &str, i: usize) -> usize {
    let mut j = i;
    while s.as_bytes().get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    j - i
}

fn num_at(s: &str, i: usize, n: usize) -> i64 {
    s[i..i + n].parse().unwrap_or(0)
}

/// `<名称>` 收尾字符集：空白、#@!、中英文常用标点与引号/括号都不算名称字符。
fn is_name_char(c: char) -> bool {
    if c.is_whitespace() {
        return false;
    }
    !matches!(
        c,
        '#' | '!'
            | '@'
            | '，'
            | '。'
            | '；'
            | '、'
            | '！'
            | '？'
            | ','
            | '.'
            | ';'
            | '?'
            | '('
            | ')'
            | '（'
            | '）'
            | '['
            | ']'
            | '\\'
            | '【'
            | '】'
            | '"'
            | '\''
    )
}

/// 星期字 → JS `getDay()` 值（0=周日）。
fn weekday_cn(c: char) -> Option<i64> {
    Some(match c {
        '一' => 1,
        '二' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '日' | '天' => 0,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// 规则引擎：命中区间互斥 + 未命中 token 原样保留
// ---------------------------------------------------------------------------

/// 解析中间态（与 TS 同名变量一一对应）。
struct Acc {
    due: Option<i64>,
    /// 多个日期 token 时靠文本位置后者覆盖（初始 -1 = 任何位置都覆盖）。
    due_start: i64,
    time: Option<(i64, i64)>,
    time_start: i64,
    priority: i32,
    project_id: Option<i64>,
    label_ids: Vec<i64>,
    duration_minutes: Option<i64>,
    repeat: Option<ParsedRepeat>,
    /// 重复 token 给出的锚点日（无显式日期 token 时的 due 起点）。
    repeat_anchor: Option<i64>,
}

impl Acc {
    fn new() -> Self {
        Self {
            due: None,
            due_start: -1,
            time: None,
            time_start: -1,
            priority: 0,
            project_id: None,
            label_ids: Vec::new(),
            duration_minutes: None,
            repeat: None,
            repeat_anchor: None,
        }
    }
}

fn set_due(acc: &mut Acc, start: usize, date: i64) {
    let start = start as i64;
    if start >= acc.due_start {
        acc.due = Some(date);
        acc.due_start = start;
    }
}

fn set_time(acc: &mut Acc, start: usize, hour: i64, minute: i64) {
    let start = start as i64;
    if start >= acc.time_start {
        acc.time = Some((hour, minute));
        acc.time_start = start;
    }
}

/// 依次消费 finder 的每个命中：与已剥离区间重叠则跳过；consume 返回 true 才剥离。
///
/// 与 JS `take()` 的 `lastIndex` 语义一致：无论跳过/消费失败，下一次扫描都从本次命中末尾继续。
fn take<F, C>(raw: &str, acc: &mut Acc, strips: &mut Vec<Strip>, mut find: F, mut consume: C)
where
    F: FnMut(&str, usize) -> Option<Cap>,
    C: FnMut(&mut Acc, &Cap) -> bool,
{
    let mut from = 0usize;
    while let Some(cap) = find(raw, from) {
        from = cap.end;
        let overlaps = strips
            .iter()
            .any(|s| cap.start < s.end && s.start < cap.end);
        if overlaps {
            continue;
        }
        if !consume(acc, &cap) {
            continue;
        }
        strips.push(Strip {
            start: cap.start,
            end: cap.end,
        });
    }
}

// ---------------------------------------------------------------------------
// 各 token 的扫描器（等价于 TS 里的正则）
// ---------------------------------------------------------------------------

/// `每月(\d{1,2})[日号]`
fn find_monthly_day(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        if starts(s, i, "每月") {
            let digits_from = i + "每月".len();
            let count = ascii_digits(s, digits_from, 2);
            for n in (1..=count).rev() {
                let day_end = digits_from + n;
                if let Some(c) = char_at(s, day_end)
                    && (c == '日' || c == '号')
                {
                    let mut cap = Cap::at(i, day_end + c.len_utf8());
                    cap.a = num_at(s, digits_from, n);
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `每周([一二三四五六日天])`
fn find_weekly_day(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        if starts(s, i, "每周") {
            let p = i + "每周".len();
            if let Some(c) = char_at(s, p)
                && let Some(wd) = weekday_cn(c)
            {
                let mut cap = Cap::at(i, p + c.len_utf8());
                cap.a = wd;
                return Some(cap);
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(每天|每周|每月)`（变体 0/1/2）。
fn find_every(s: &str, from: usize) -> Option<Cap> {
    const EVERY: [(&str, usize); 3] = [("每天", 0), ("每周", 1), ("每月", 2)];
    let mut i = from;
    while i < s.len() {
        for (lit, variant) in EVERY {
            if starts(s, i, lit) {
                let mut cap = Cap::at(i, i + lit.len());
                cap.variant = variant;
                return Some(cap);
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(今晚|明晚)\s*(\d{1,2})\s*点(?:钟)?(半)?`（变体 0=今晚 / 1=明晚）。
fn find_evening_clock(s: &str, from: usize) -> Option<Cap> {
    const EVENING: [(&str, usize); 2] = [("今晚", 0), ("明晚", 1)];
    let mut i = from;
    while i < s.len() {
        for (lit, variant) in EVENING {
            if starts(s, i, lit) {
                let digits_from = skip_ws(s, i + lit.len());
                let count = ascii_digits(s, digits_from, 2);
                for n in (1..=count).rev() {
                    let mut p = skip_ws(s, digits_from + n);
                    if char_at(s, p) != Some('点') {
                        continue;
                    }
                    p += '点'.len_utf8();
                    let mut half = false;
                    if char_at(s, p) == Some('钟') {
                        p += '钟'.len_utf8();
                    }
                    if char_at(s, p) == Some('半') {
                        half = true;
                        p += '半'.len_utf8();
                    }
                    let mut cap = Cap::at(i, p);
                    cap.a = num_at(s, digits_from, n);
                    cap.half = half;
                    cap.variant = variant;
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(今晚|明晚)`（仅日期；无显式时刻不猜）。
fn find_evening_bare(s: &str, from: usize) -> Option<Cap> {
    const EVENING: [(&str, usize); 2] = [("今晚", 0), ("明晚", 1)];
    let mut i = from;
    while i < s.len() {
        for (lit, variant) in EVENING {
            if starts(s, i, lit) {
                let mut cap = Cap::at(i, i + lit.len());
                cap.variant = variant;
                return Some(cap);
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(大后天|后天|明天|今天)`（a = 相对天数 3/2/1/0；长词优先）。
fn find_relative_day(s: &str, from: usize) -> Option<Cap> {
    const RELATIVE: [(&str, i64); 4] = [("大后天", 3), ("后天", 2), ("明天", 1), ("今天", 0)];
    let mut i = from;
    while i < s.len() {
        for (lit, delta) in RELATIVE {
            if starts(s, i, lit) {
                let mut cap = Cap::at(i, i + lit.len());
                cap.a = delta;
                return Some(cap);
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(?:下周|下星期|下礼拜)([一二三四五六日天])`
fn find_next_week_day(s: &str, from: usize) -> Option<Cap> {
    const PREFIXES: [&str; 3] = ["下周", "下星期", "下礼拜"];
    let mut i = from;
    while i < s.len() {
        for prefix in PREFIXES {
            if starts(s, i, prefix) {
                let p = i + prefix.len();
                if let Some(c) = char_at(s, p)
                    && let Some(wd) = weekday_cn(c)
                {
                    let mut cap = Cap::at(i, p + c.len_utf8());
                    cap.a = wd;
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(?:周|星期|礼拜)([一二三四五六日天])`
fn find_week_day(s: &str, from: usize) -> Option<Cap> {
    const PREFIXES: [&str; 3] = ["周", "星期", "礼拜"];
    let mut i = from;
    while i < s.len() {
        for prefix in PREFIXES {
            if starts(s, i, prefix) {
                let p = i + prefix.len();
                if let Some(c) = char_at(s, p)
                    && let Some(wd) = weekday_cn(c)
                {
                    let mut cap = Cap::at(i, p + c.len_utf8());
                    cap.a = wd;
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(\d{1,2})月(\d{1,2})[日号]`（a = 月份 1 起，b = 日号）。
fn find_month_day(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        let month_digits = ascii_digits(s, i, 2);
        for n1 in (1..=month_digits).rev() {
            let p = i + n1;
            if char_at(s, p) != Some('月') {
                continue;
            }
            let q = p + '月'.len_utf8();
            let day_digits = ascii_digits(s, q, 2);
            for n2 in (1..=day_digits).rev() {
                let r = q + n2;
                if let Some(c) = char_at(s, r)
                    && (c == '日' || c == '号')
                {
                    let mut cap = Cap::at(i, r + c.len_utf8());
                    cap.a = num_at(s, i, n1);
                    cap.b = num_at(s, q, n2);
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\s*(\d{1,2})\s*点(?:钟)?(半)?`
fn find_time_period(s: &str, from: usize) -> Option<Cap> {
    const PERIODS: [(&str, usize); 8] = [
        ("凌晨", 0),
        ("清晨", 1),
        ("早上", 2),
        ("上午", 3),
        ("中午", 4),
        ("下午", 5),
        ("傍晚", 6),
        ("晚上", 7),
    ];
    let mut i = from;
    while i < s.len() {
        for (lit, variant) in PERIODS {
            if starts(s, i, lit) {
                let digits_from = skip_ws(s, i + lit.len());
                let count = ascii_digits(s, digits_from, 2);
                for n in (1..=count).rev() {
                    let mut p = skip_ws(s, digits_from + n);
                    if char_at(s, p) != Some('点') {
                        continue;
                    }
                    p += '点'.len_utf8();
                    let mut half = false;
                    if char_at(s, p) == Some('钟') {
                        p += '钟'.len_utf8();
                    }
                    if char_at(s, p) == Some('半') {
                        half = true;
                        p += '半'.len_utf8();
                    }
                    let mut cap = Cap::at(i, p);
                    cap.a = num_at(s, digits_from, n);
                    cap.half = half;
                    cap.variant = variant;
                    return Some(cap);
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(\d{1,2})\s*点(?:钟|半)`（裸数字必须带「半/钟」后缀，防枚举误伤）。
fn find_clock_suffix(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        let count = ascii_digits(s, i, 2);
        for n in (1..=count).rev() {
            let p = skip_ws(s, i + n);
            if char_at(s, p) != Some('点') {
                continue;
            }
            let q = p + '点'.len_utf8();
            let (end, half) = match char_at(s, q) {
                Some('钟') => (q + '钟'.len_utf8(), false),
                Some('半') => (q + '半'.len_utf8(), true),
                _ => continue,
            };
            let mut cap = Cap::at(i, end);
            cap.a = num_at(s, i, n);
            cap.half = half;
            return Some(cap);
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(\d{1,2})[:：](\d{2})`（前后粘连数字的守卫在 consume 里做）。
fn find_hhmm(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        let count = ascii_digits(s, i, 2);
        for n in (1..=count).rev() {
            let p = i + n;
            let Some(colon) = char_at(s, p) else {
                continue;
            };
            if colon != ':' && colon != '：' {
                continue;
            }
            let q = p + colon.len_utf8();
            if ascii_digits(s, q, 2) != 2 {
                continue;
            }
            let mut cap = Cap::at(i, q + 2);
            cap.a = num_at(s, i, n);
            cap.b = num_at(s, q, 2);
            return Some(cap);
        }
        i = next_boundary(s, i);
    }
    None
}

/// `!([1-5])(?!\d)`（负向先行排除 !12 这类多位数的前缀误命中）。
fn find_priority(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        if let Some(cap) = priority_at(s, i) {
            return Some(cap);
        }
        i = next_boundary(s, i);
    }
    None
}

/// 试读位置 i 处的 `!([1-5])(?!\d)`；不成立返回 `None`。
fn priority_at(s: &str, i: usize) -> Option<Cap> {
    if char_at(s, i) != Some('!') {
        return None;
    }
    let c = char_at(s, i + 1)?;
    let d = c.to_digit(10)?;
    if !(1..=5).contains(&d) {
        return None;
    }
    let end = i + 1 + c.len_utf8();
    // 负向先行：后面紧跟数字说明是 !12 这类多位数，不识别
    if char_at(s, end).is_some_and(|next| next.is_ascii_digit()) {
        return None;
    }
    let mut cap = Cap::at(i, end);
    cap.a = i64::from(d);
    Some(cap)
}

/// `#([^...]+)` / `@([^...]+)`：名称以空白或中英文常用标点收尾。
fn find_name_after(s: &str, from: usize, marker: char) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        if char_at(s, i) == Some(marker) {
            let mut p = i + marker.len_utf8();
            while let Some(c) = char_at(s, p) {
                if is_name_char(c) {
                    p += c.len_utf8();
                } else {
                    break;
                }
            }
            if p > i + marker.len_utf8() {
                return Some(Cap::at(i, p));
            }
        }
        i = next_boundary(s, i);
    }
    None
}

fn find_hash_name(s: &str, from: usize) -> Option<Cap> {
    find_name_after(s, from, '#')
}

fn find_at_name(s: &str, from: usize) -> Option<Cap> {
    find_name_after(s, from, '@')
}

/// `(\d+)\s*个?小时\s*(\d{1,2})\s*分钟`
fn find_duration_combo(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        let hour_digits = ascii_digits_unbounded(s, i);
        if hour_digits >= 1 {
            let mut p = skip_ws(s, i + hour_digits);
            if char_at(s, p) == Some('个') {
                p += '个'.len_utf8();
            }
            if starts(s, p, "小时") {
                let after_hours = p + "小时".len();
                let q = skip_ws(s, after_hours);
                let minute_digits = ascii_digits(s, q, 2);
                for n in (1..=minute_digits).rev() {
                    let r = skip_ws(s, q + n);
                    if starts(s, r, "分钟") {
                        let mut cap = Cap::at(i, r + "分钟".len());
                        cap.a = num_at(s, i, hour_digits);
                        cap.b = num_at(s, q, n);
                        return Some(cap);
                    }
                }
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `半\s*个?小时`
fn find_half_hour(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        if char_at(s, i) == Some('半') {
            let mut p = skip_ws(s, i + '半'.len_utf8());
            if char_at(s, p) == Some('个') {
                p += '个'.len_utf8();
            }
            if starts(s, p, "小时") {
                return Some(Cap::at(i, p + "小时".len()));
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `(\d+(?:\.\d+)?)\s*(?:个?小时|分钟|[hH])`（a = 小数数值，变体 0=小时 / 1=分钟 / 2=h·H）。
fn find_duration_generic(s: &str, from: usize) -> Option<Cap> {
    let mut i = from;
    while i < s.len() {
        let int_digits = ascii_digits_unbounded(s, i);
        if int_digits >= 1 {
            let mut num_end = i + int_digits;
            if s.as_bytes().get(num_end) == Some(&b'.') {
                let frac_digits = ascii_digits_unbounded(s, num_end + 1);
                if frac_digits >= 1 {
                    num_end += 1 + frac_digits;
                }
            }
            let p = skip_ws(s, num_end);
            let mut unit_end = None;
            let mut variant = 0usize;
            if char_at(s, p) == Some('个') {
                let q = p + '个'.len_utf8();
                if starts(s, q, "小时") {
                    unit_end = Some(q + "小时".len());
                }
            } else if starts(s, p, "小时") {
                unit_end = Some(p + "小时".len());
            } else if starts(s, p, "分钟") {
                unit_end = Some(p + "分钟".len());
                variant = 1;
            } else if char_at(s, p).is_some_and(|c| c == 'h' || c == 'H') {
                unit_end = Some(p + 1);
                variant = 2;
            }
            if let Some(end) = unit_end {
                let mut cap = Cap::at(i, end);
                cap.f = s[i..num_end].parse().unwrap_or(0.0);
                cap.variant = variant;
                return Some(cap);
            }
        }
        i = next_boundary(s, i);
    }
    None
}

/// `^\s*\d{1,2}\s*[日号]`：裸「每月」后是否还跟一个日号（用于拒绝「每月32号」的前缀误吃）。
fn monthly_day_ahead(rest: &str) -> bool {
    let after_ws = skip_ws(rest, 0);
    let count = ascii_digits(rest, after_ws, 2);
    if count == 0 {
        return false;
    }
    let after_digits = skip_ws(rest, after_ws + count);
    matches!(char_at(rest, after_digits), Some('日') | Some('号'))
}

fn match_project(projects: &[ProjectRef], name: &str) -> Option<i64> {
    projects
        .iter()
        .find(|p| p.title == name)
        .map(|p| p.id)
        .or_else(|| {
            projects
                .iter()
                .find(|p| p.title.starts_with(name))
                .map(|p| p.id)
        })
}

fn match_label(labels: &[LabelRef], name: &str) -> Option<i64> {
    labels
        .iter()
        .find(|l| l.title == name)
        .map(|l| l.id)
        .or_else(|| {
            labels
                .iter()
                .find(|l| l.title.starts_with(name))
                .map(|l| l.id)
        })
}

/// 剥离命中区间并收敛空白（对应 TS 末尾的 `replace(/\s{2,}/g, " ").trim()`）。
fn assemble_title(raw: &str, strips: &mut [Strip]) -> String {
    strips.sort_by_key(|s| s.start);
    let mut title = String::with_capacity(raw.len());
    let mut cursor = 0usize;
    for strip in strips.iter() {
        if strip.start > cursor {
            title.push_str(&raw[cursor..strip.start]);
        }
        cursor = strip.end;
    }
    title.push_str(&raw[cursor..]);

    // 连续 2 个以上空白收敛成一个空格；单个空白字符保持原样（再由 trim 去首尾）。
    let mut out = String::with_capacity(title.len());
    let mut pending_ws: Option<char> = None;
    for c in title.chars() {
        if c.is_whitespace() {
            pending_ws = Some(if pending_ws.is_some() { ' ' } else { c });
        } else {
            if let Some(ws) = pending_ws.take() {
                out.push(ws);
            }
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// 解析快速输入的自然语言，剥离命中 token 并给出结构化字段。
///
/// `ctx.now_ms` 必须是本地时区毫秒时间戳（与 TS 侧 `new Date()` 同口径）。
pub fn parse_quick_input(raw: &str, ctx: &QuickInputContext<'_>) -> ParsedQuickInput {
    let now_ms = ctx.now_ms;
    let now_day = js_weekday(now_ms);
    let mut acc = Acc::new();
    let mut strips: Vec<Strip> = Vec::new();

    // ---- 重复（先于 周X/M月d日：每周X 内含 周X，先到先得防拆词）----
    take(
        raw,
        &mut acc,
        &mut strips,
        find_monthly_day,
        |acc, cap| match next_monthly_anchor(now_ms, cap.a) {
            Some(anchor) => {
                acc.repeat = Some(ParsedRepeat {
                    mode: 3,
                    after: 1,
                    weekdays: 0,
                });
                acc.repeat_anchor = Some(anchor);
                true
            }
            None => false, // 每月0号/32号 —— 无效保留原文
        },
    );
    take(raw, &mut acc, &mut strips, find_weekly_day, |acc, cap| {
        let wd = cap.a; // JS getDay：0=周日
        // ② 重复锚点规则之二：每周X 取「未来最近该日」（含今天），与实际序列起点对齐。
        acc.repeat = Some(ParsedRepeat {
            mode: 2,
            after: 1,
            weekdays: 1i32 << ((wd + 6) % 7) as u32,
        });
        acc.repeat_anchor = Some(add_days_ms(now_ms, (wd - now_day + 7) % 7));
        true
    });
    take(raw, &mut acc, &mut strips, find_every, |acc, cap| {
        // 「每月32号」整词已被上一条规则拒绝时，裸词不得再吃掉 每月 前缀。
        if cap.variant == 2 && monthly_day_ahead(&raw[cap.end..]) {
            return false;
        }
        let mode = match cap.variant {
            0 => 1,
            1 => 2,
            _ => 3,
        };
        acc.repeat = Some(ParsedRepeat {
            mode,
            after: 1,
            weekdays: 0,
        });
        acc.repeat_anchor = Some(add_days_ms(now_ms, 0));
        true
    });

    // ---- 今晚/明晚X点（组合词：日期 + 晚间 12 小时制时刻），先于裸 今晚/明晚 ----
    take(
        raw,
        &mut acc,
        &mut strips,
        find_evening_clock,
        |acc, cap| {
            let h = cap.a;
            if !(1..=12).contains(&h) {
                return false;
            }
            let day_offset = if cap.variant == 1 { 1 } else { 0 };
            set_due(acc, cap.start, add_days_ms(now_ms, day_offset));
            set_time(
                acc,
                cap.start,
                if h < 12 { h + 12 } else { 12 },
                if cap.half { 30 } else { 0 },
            );
            true
        },
    );
    take(raw, &mut acc, &mut strips, find_evening_bare, |acc, cap| {
        let day_offset = if cap.variant == 1 { 1 } else { 0 };
        set_due(acc, cap.start, add_days_ms(now_ms, day_offset));
        true
    });

    // ---- 相对日词（大后天 必须列在 后天 前，保证长词优先）----
    take(raw, &mut acc, &mut strips, find_relative_day, |acc, cap| {
        set_due(acc, cap.start, add_days_ms(now_ms, cap.a));
        true
    });
    // ---- 下周X：以周一为首日，今天恰为周一也取下周一 ----
    take(
        raw,
        &mut acc,
        &mut strips,
        find_next_week_day,
        |acc, cap| {
            set_due(acc, cap.start, next_week_weekday(now_ms, cap.a));
            true
        },
    );
    // ---- 周X：未来最近（含今天）----
    take(raw, &mut acc, &mut strips, find_week_day, |acc, cap| {
        // ③ 周X 不顺延：delta=(目标-今天+7)%7，今天恰为目标日则取今天（含今天语义）。
        let delta = (cap.a - now_day + 7) % 7;
        set_due(acc, cap.start, add_days_ms(now_ms, delta));
        true
    });
    // ---- M月d日 / M月d号（今年已过则顺延一年；小月不存在的日号视为无效保原文）----
    take(raw, &mut acc, &mut strips, find_month_day, |acc, cap| {
        let month0 = cap.a - 1;
        let day = cap.b;
        if !(0..=11).contains(&month0) || !(1..=31).contains(&day) {
            return false;
        }
        let (now_year, _, _) = js_ymd(now_ms);
        let cand = js_local_ms(now_year, month0, day, 0, 0);
        // JS Date 会把 2月29日(平年)/2月30日 静默滚动到 3 月 —— 视为无效日期保留原文
        if js_ymd(cand).2 != day {
            return false;
        }
        let due = if cand < start_of_day_ms(now_ms) {
            js_local_ms(now_year + 1, month0, day, 0, 0)
        } else {
            cand
        };
        set_due(acc, cap.start, due);
        true
    });

    // ---- 时刻：时段词 + X点(半)（上午13点 / 中午3点 这类越界词不识别保原文）----
    take(raw, &mut acc, &mut strips, find_time_period, |acc, cap| {
        let h = cap.a;
        let minutes = if cap.half { 30 } else { 0 };
        let hour = match cap.variant {
            // 中午 口语窗口约 11:00–14:00：11 点按上午、12 点恒正午、1/2 点按午后
            4 => match h {
                11 | 12 => h,
                1 | 2 => h + 12,
                _ => return false,
            },
            variant => {
                if h > 12 {
                    return false;
                }
                if matches!(variant, 5..=7) {
                    // 下午/傍晚/晚上：过午词，12 点恒 12 点口径
                    if h < 12 { h + 12 } else { 12 }
                } else {
                    h
                }
            }
        };
        set_time(acc, cap.start, hour, minutes);
        true
    });
    // ---- 时刻：X点半 / X点钟（裸数字必须带 半/钟 后缀，防「三点原因」枚举误伤）----
    take(raw, &mut acc, &mut strips, find_clock_suffix, |acc, cap| {
        let h = cap.a;
        if h > 23 {
            return false;
        }
        set_time(acc, cap.start, h, if cap.half { 30 } else { 0 });
        true
    });
    // ---- 时刻：HH:mm（前后不得粘连数字，防「比分2:10」「13:45:22」误伤）----
    take(raw, &mut acc, &mut strips, find_hhmm, |acc, cap| {
        let prev_is_digit =
            cap.start > 0 && prev_char(raw, cap.start).is_some_and(|p| p.is_ascii_digit());
        if prev_is_digit {
            return false;
        }
        if char_at(raw, cap.end).is_some_and(|n| n.is_ascii_digit() || n == ':' || n == '：') {
            return false;
        }
        let (h, m) = (cap.a, cap.b);
        if h > 23 || m > 59 {
            return false;
        }
        set_time(acc, cap.start, h, m);
        true
    });

    // ---- 优先级 !1-!5（负向先行排除 !12 这类多位数的前缀误命中）----
    take(raw, &mut acc, &mut strips, find_priority, |acc, cap| {
        acc.priority = cap.a as i32;
        true
    });
    // ---- 项目 #名称（名称不含空白、#@! 与常用标点）----
    take(raw, &mut acc, &mut strips, find_hash_name, |acc, cap| {
        let name = &raw[cap.start + 1..cap.end];
        match match_project(ctx.projects, name) {
            Some(id) => {
                acc.project_id = Some(id);
                true
            }
            None => false, // 未匹配：保留原文
        }
    });
    // ---- 标签 @名称（可多个，去重）----
    take(raw, &mut acc, &mut strips, find_at_name, |acc, cap| {
        let name = &raw[cap.start + 1..cap.end];
        match match_label(ctx.labels, name) {
            Some(id) => {
                if !acc.label_ids.contains(&id) {
                    acc.label_ids.push(id);
                }
                true
            }
            None => false,
        }
    });

    // ---- 时长（多 token 后者覆盖，与日期同口径）----
    take(
        raw,
        &mut acc,
        &mut strips,
        find_duration_combo,
        |acc, cap| {
            acc.duration_minutes = Some(cap.a * 60 + cap.b);
            true
        },
    );
    take(raw, &mut acc, &mut strips, find_half_hour, |acc, cap| {
        // 「一个半小时」：半前面是一/两/几/个/数字时属于歧义，不识别
        let prev_bad = cap.start > 0
            && prev_char(raw, cap.start)
                .is_some_and(|p| p.is_ascii_digit() || matches!(p, '一' | '两' | '几' | '个'));
        if prev_bad {
            return false;
        }
        // 「半小时后 / 半小时以内」：相对语后缀不识别
        if char_at(raw, cap.end).is_some_and(|n| matches!(n, '后' | '之' | '以' | '内')) {
            return false;
        }
        acc.duration_minutes = Some(30);
        true
    });
    take(
        raw,
        &mut acc,
        &mut strips,
        find_duration_generic,
        |acc, cap| {
            if char_at(raw, cap.end).is_some_and(|n| {
                n.is_ascii_alphanumeric() || matches!(n, '后' | '之' | '以' | '内')
            }) {
                return false;
            }
            // 小时 / h·H 换算成分钟并四舍五入；分钟按原数值（TS 为 number，此处取整）
            let minutes = if cap.variant == 1 {
                cap.f.round() as i64
            } else {
                (cap.f * 60.0).round() as i64
            };
            acc.duration_minutes = Some(minutes);
            true
        },
    );

    // ---- 时刻与日期/重复锚点组合 ----
    let date_token = acc.due;
    let rep_rule = acc.repeat;
    let mut final_due = date_token.or(acc.repeat_anchor);
    let mut due_has_time = false;
    if let Some((h, m)) = acc.time {
        let base = final_due.unwrap_or_else(|| start_of_day_ms(now_ms));
        let (y, m0, d) = js_ymd(base);
        let mut combined = js_local_ms(y, m0, d, h, m);
        // ④ 顺延规则：仅「无显式日期」的纯时刻已过才顺延明天；按天重复（mode=1）同样顺延，
        // 周/月锚点保序列对齐不顺延（当天实例落为逾期，完成引擎仍正确推进）。
        if date_token.is_none() && combined < now_ms && rep_rule.is_none_or(|r| r.mode == 1) {
            combined = add_days_keep_time_ms(combined, 1);
        }
        final_due = Some(combined);
        due_has_time = true;
    }

    let title = assemble_title(raw, &mut strips);

    ParsedQuickInput {
        title,
        due_date: final_due,
        due_has_time,
        priority: acc.priority,
        project_id: acc.project_id,
        label_ids: acc.label_ids,
        duration_minutes: acc.duration_minutes,
        repeat: rep_rule,
    }
}

// ---------------------------------------------------------------------------
// 单测：双端共享金标向量 + TS 规则表边界用例
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn local_ms(y: i32, mo1: u32, d: u32, h: u32, mi: u32) -> i64 {
        Local
            .with_ymd_and_hms(y, mo1, d, h, mi, 0)
            .single()
            .expect("测试用本地时刻合法")
            .timestamp_millis()
    }

    /// TS 测试基准：2026-08-26 15:30（周三）。
    fn ts_now() -> i64 {
        local_ms(2026, 8, 26, 15, 30)
    }

    /// TS 测试的 `day(month1based, d)`：2026 年本地零点。
    fn day(month1based: u32, d: u32) -> i64 {
        local_ms(2026, month1based, d, 0, 0)
    }

    fn default_projects() -> Vec<ProjectRef> {
        vec![
            ProjectRef {
                id: 1,
                title: "工作".to_string(),
            },
            ProjectRef {
                id: 2,
                title: "工作汇报".to_string(),
            },
            ProjectRef {
                id: 7,
                title: "生活".to_string(),
            },
        ]
    }

    fn default_labels() -> Vec<LabelRef> {
        vec![
            LabelRef {
                id: 10,
                title: "家人".to_string(),
            },
            LabelRef {
                id: 11,
                title: "紧急跟进".to_string(),
            },
        ]
    }

    /// "2026-08-27T15:00" → 本地时区毫秒时间戳（不写绝对时间戳，任意时区可复算）。
    fn local_from_iso(s: &str) -> i64 {
        let (date_part, time_part) = s.split_once('T').unwrap_or((s, "00:00"));
        let mut dp = date_part.split('-').map(|x| x.parse::<i32>().unwrap());
        let (y, mo, d) = (dp.next().unwrap(), dp.next().unwrap(), dp.next().unwrap());
        let mut tp = time_part.split(':').map(|x| x.parse::<u32>().unwrap());
        let (h, mi) = (tp.next().unwrap(), tp.next().unwrap());
        local_ms(y, mo as u32, d as u32, h, mi)
    }

    #[derive(serde::Deserialize)]
    struct VectorFile {
        now: String,
        projects: Vec<RawRef>,
        labels: Vec<RawRef>,
        vectors: Vec<VectorCase>,
    }

    #[derive(serde::Deserialize)]
    struct RawRef {
        id: i64,
        title: String,
    }

    #[derive(serde::Deserialize)]
    struct VectorCase {
        name: String,
        input: String,
        expect: VectorExpect,
    }

    #[derive(serde::Deserialize)]
    struct VectorExpect {
        title: String,
        due: Option<String>,
        #[serde(rename = "dueHasTime")]
        due_has_time: Option<bool>,
        priority: Option<i32>,
        #[serde(rename = "projectId")]
        project_id: Option<i64>,
        #[serde(rename = "labelIds")]
        label_ids: Option<Vec<i64>>,
        #[serde(rename = "durationMinutes")]
        duration_minutes: Option<i64>,
        repeat: Option<VectorRepeat>,
    }

    #[derive(serde::Deserialize)]
    struct VectorRepeat {
        mode: i32,
        after: i32,
        weekdays: i32,
    }

    /// ① 双端共享金标向量：54 条全量断言（TS parse-quick-input.test.ts 同源）。
    #[test]
    fn gold_vectors_all_pass() {
        let file: VectorFile = serde_json::from_str(include_str!(
            "../../desktop-tauri/src/features/todo/shared/parse-quick-input-vectors.json"
        ))
        .expect("金标向量 JSON 可解析");

        let projects: Vec<ProjectRef> = file
            .projects
            .iter()
            .map(|p| ProjectRef {
                id: p.id,
                title: p.title.clone(),
            })
            .collect();
        let labels: Vec<LabelRef> = file
            .labels
            .iter()
            .map(|l| LabelRef {
                id: l.id,
                title: l.title.clone(),
            })
            .collect();
        let now_ms = local_from_iso(&file.now);
        let ctx = QuickInputContext {
            projects: &projects,
            labels: &labels,
            now_ms,
        };

        let mut passed = 0usize;
        for case in &file.vectors {
            let name = &case.name;
            let input = &case.input;
            let r = parse_quick_input(input, &ctx);

            assert_eq!(
                r.title, case.expect.title,
                "向量《{name}》标题（input={input}）"
            );
            match &case.expect.due {
                Some(due) => assert_eq!(
                    r.due_date,
                    Some(local_from_iso(due)),
                    "向量《{name}》due（input={input}）"
                ),
                None => assert!(
                    r.due_date.is_none(),
                    "向量《{name}》due 应为空（input={input}）"
                ),
            }
            assert_eq!(
                r.due_has_time,
                case.expect.due_has_time.unwrap_or(false),
                "向量《{name}》dueHasTime（input={input}）"
            );
            assert_eq!(
                r.priority,
                case.expect.priority.unwrap_or(0),
                "向量《{name}》priority（input={input}）"
            );
            assert_eq!(
                r.project_id, case.expect.project_id,
                "向量《{name}》projectId（input={input}）"
            );
            assert_eq!(
                r.label_ids,
                case.expect.label_ids.clone().unwrap_or_default(),
                "向量《{name}》labelIds（input={input}）"
            );
            assert_eq!(
                r.duration_minutes, case.expect.duration_minutes,
                "向量《{name}》durationMinutes（input={input}）"
            );
            let expect_repeat = case.expect.repeat.as_ref().map(|rep| ParsedRepeat {
                mode: rep.mode,
                after: rep.after,
                weekdays: rep.weekdays,
            });
            assert_eq!(
                r.repeat, expect_repeat,
                "向量《{name}》repeat（input={input}）"
            );

            passed += 1;
        }

        let total = file.vectors.len();
        assert_eq!(passed, total, "金标向量条数统计");
        println!("parse-quick-input 金标向量 {passed}/{total} 全部通过");
    }

    /// ② TS `parse-quick-input.test.ts` 日期规则用例。
    #[test]
    fn ts_date_rules() {
        let projects = default_projects();
        let labels = default_labels();
        let ctx = QuickInputContext {
            projects: &projects,
            labels: &labels,
            now_ms: ts_now(),
        };

        let r = parse_quick_input("明天开会", &ctx);
        assert_eq!(r.title, "开会");
        assert_eq!(r.due_date, Some(day(8, 27)));

        let r = parse_quick_input("交周报 大后天", &ctx);
        assert_eq!(r.due_date, Some(day(8, 29)));
        assert_eq!(r.title, "交周报");

        let r = parse_quick_input("周五聚餐", &ctx); // 周三→周五 = +2
        assert_eq!(r.due_date, Some(day(8, 28)));

        let r = parse_quick_input("周三站会", &ctx); // 今天恰逢周X → 取今天
        assert_eq!(r.due_date, Some(day(8, 26)));

        let r = parse_quick_input("下周三复查", &ctx); // 下周一=08-31，+2 → 09-02
        assert_eq!(r.due_date, Some(day(9, 2)));

        assert_eq!(
            parse_quick_input("9月10日体检", &ctx).due_date,
            Some(day(9, 10))
        );
        assert_eq!(
            parse_quick_input("1月5日续费", &ctx).due_date,
            Some(local_ms(2027, 1, 5, 0, 0))
        );

        // 多个日期 token：靠后者覆盖；下周X 不被内层 周X 二次命中
        let r = parse_quick_input("下周三复查 改明天", &ctx);
        assert_eq!(r.due_date, Some(day(8, 27)));
        assert_eq!(r.title, "复查 改");
    }

    /// ② TS `parse-quick-input.test.ts` 优先级/项目/标签用例。
    #[test]
    fn ts_priority_project_label_rules() {
        let projects = default_projects();
        let labels = default_labels();
        let ctx = QuickInputContext {
            projects: &projects,
            labels: &labels,
            now_ms: ts_now(),
        };

        assert_eq!(parse_quick_input("买菜 !3", &ctx).priority, 3);
        assert_eq!(parse_quick_input("买菜", &ctx).priority, 0);

        // #项目 精确优先于前缀；前缀唯一命中可用
        assert_eq!(parse_quick_input("#工作 计划", &ctx).project_id, Some(1));
        assert_eq!(parse_quick_input("#工作汇 计划", &ctx).project_id, Some(2));

        // @标签 可多个且去重
        let r = parse_quick_input("买礼物 @家人 @家人 @紧急跟进", &ctx);
        assert_eq!(r.label_ids, vec![10, 11]);

        // 项目名以标点收尾也能截断（中文无空格场景）
        let r = parse_quick_input("#生活，明天交电费", &ctx);
        assert_eq!(r.project_id, Some(7));
        assert_eq!(r.title, "，交电费");
        assert_eq!(r.due_date, Some(day(8, 27)));
    }

    /// ② TS `parse-quick-input.test.ts` 兜底语义与词形变体用例。
    #[test]
    fn ts_fallback_rules() {
        let projects = default_projects();
        let labels = default_labels();
        let ctx = QuickInputContext {
            projects: &projects,
            labels: &labels,
            now_ms: ts_now(),
        };

        // 未匹配的 #token 原样保留在标题
        let r = parse_quick_input("事项 #不存在", &ctx);
        assert_eq!(r.project_id, None);
        assert_eq!(r.title, "事项 #不存在");

        // 无 token 时原样返回
        let r = parse_quick_input("纯文本任务", &ctx);
        assert_eq!(r.title, "纯文本任务");
        assert_eq!(r.due_date, None);
        assert_eq!(r.priority, 0);
        assert!(r.label_ids.is_empty());

        // 剥离后收敛多余空白
        assert_eq!(parse_quick_input("买 牛奶  明天", &ctx).title, "买 牛奶");

        // !10 以上不识别且不损坏标题
        let r = parse_quick_input("买菜 !12", &ctx);
        assert_eq!(r.title, "买菜 !12");
        assert_eq!(r.priority, 0);

        // 无效日期（平年 2月29日）不静默滚动，保留原文
        let r = parse_quick_input("2月29日聚会", &ctx);
        assert_eq!(r.due_date, None);
        assert_eq!(r.title, "2月29日聚会");

        // 词形变体：今天/后天/星期X/礼拜X/M月d号
        assert_eq!(parse_quick_input("今天交", &ctx).due_date, Some(day(8, 26)));
        assert_eq!(parse_quick_input("后天搬", &ctx).due_date, Some(day(8, 28)));
        assert_eq!(
            parse_quick_input("星期四复诊", &ctx).due_date,
            Some(day(8, 27))
        );
        assert_eq!(
            parse_quick_input("礼拜六加班", &ctx).due_date,
            Some(day(8, 29))
        );
        assert_eq!(
            parse_quick_input("9月10号体检", &ctx).due_date,
            Some(day(9, 10))
        );
    }
}
