//! 快速输入 NLP 解析器 v2：逐条移植 Tauri
//! `apps/desktop-tauri/src/features/todo/shared/parse-quick-input.ts`（docs/13 §五 F4）。
//!
//! 语法：日期（今天/明天/后天/大后天/今晚/明晚/周X/下周X/M月D日）、时刻
//! （HH:mm 含全角冒号 / 时段词+X点(半) / X点半·X点钟 / 今晚明晚X点）、时长
//! （N小时 / N分钟 / Nh / N小时M分钟 / 半小时）、重复（每天/每周X/每周/每月X号/
//! 每月）、优先级 `!1..!5`、项目 `#名称`、标签 `@名称`。
//!
//! 边界口径与 TS 版一致：长词优先、命中区间互斥、多个日期/时刻 token 按文本
//! 位置后者覆盖、未命中 token 原样保留（标题不损字）。双端共享向量
//! `parse-quick-input-vectors.json` 由本模块测试直接消费。
//!
//! 与 TS 版唯一差异是壳层扩展：`QuickContext::resolve_unknown` 为真时，未命中
//! 项目/标签 token 也剥离并回传名称——保留 Rune/GPUI 的 `#新项目` 内联创建入口；
//! 向量测试固定传 `false`，与 Tauri 口径逐字一致。

use std::sync::LazyLock;

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use regex::{Captures, Regex};

/// 重复规则（`todo_tasks.repeat_*` 三列子集；NLP 不产出结束条件/月高级语义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedRepeat {
    /// 1=按天 2=按周 3=按月。
    pub mode: i32,
    /// 间隔数（NLP 恒 1）。
    pub after: i64,
    /// 星期几位掩码 bit0=周一 … bit6=周日（仅周档；0 = 按 due 的星期）。
    pub weekdays: i32,
}

/// 解析结果（due 为本地毫秒；`due_has_time=false` 时由调用方套视图默认时刻）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedQuick {
    pub title: String,
    pub due: Option<i64>,
    pub due_has_time: bool,
    pub priority: i32,
    pub project_id: Option<i64>,
    /// 命中的项目标题（前缀命中取完整标题）；未命中且 `resolve_unknown` 时为原词。
    pub project_name: Option<String>,
    pub label_ids: Vec<i64>,
    /// 命中的标签标题；未命中且 `resolve_unknown` 时为原词。
    pub label_names: Vec<String>,
    pub duration_minutes: Option<i64>,
    pub repeat: Option<ParsedRepeat>,
}

/// 解析上下文：项目/标签候选表 + 本地「现在」。
pub struct QuickContext<'a> {
    pub projects: &'a [(i64, String)],
    pub labels: &'a [(i64, String)],
    pub now: NaiveDateTime,
    /// 未命中 `#项目` / `@标签` 是否剥离并回传（Rune 内联创建扩展；Tauri 口径为 false）。
    pub resolve_unknown: bool,
}

static MONTHLY_X: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"每月([0-9]{1,2})[日号]").unwrap());
static WEEKLY_X: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"每周([一二三四五六日天])").unwrap());
static BARE_REPEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(每天|每周|每月)").unwrap());
static MONTHLY_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*[0-9]{1,2}\s*[日号]").unwrap());
static EVENING_X: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(今晚|明晚)\s*([0-9]{1,2})\s*点(?:钟)?(半)?").unwrap());
static EVENING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(今晚|明晚)").unwrap());
static RELATIVE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(大后天|后天|明天|今天)").unwrap());
static NEXT_WEEK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:下周|下星期|下礼拜)([一二三四五六日天])").unwrap());
static WEEK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:周|星期|礼拜)([一二三四五六日天])").unwrap());
static MONTH_DAY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]{1,2})月([0-9]{1,2})[日号]").unwrap());
static PART_TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\s*([0-9]{1,2})\s*点(?:钟)?(半)?")
        .unwrap()
});
static BARE_TIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]{1,2})\s*点(?:钟|半)").unwrap());
static CLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]{1,2})[:：]([0-9]{2})").unwrap());
static PRIORITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!([1-5])").unwrap());
static PROJECT_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"#([^\s#!@，。；、！？,.;!?()（）\[\]【】"']+)"#).unwrap());
static LABEL_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"@([^\s#!@，。；、！？,.;!?()（）\[\]【】"']+)"#).unwrap());
static DURATION_HM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]+)\s*个?小时\s*([0-9]{1,2})\s*分钟").unwrap());
static HALF_HOUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"半\s*个?小时").unwrap());
static DURATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([0-9]+(?:\.[0-9]+)?)\s*(?:个?小时|分钟|[hH])").unwrap());
static BLANK_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").unwrap());

/// 中文星期 → JS 星期（0=周日 … 6=周六）。
fn weekday_js(label: &str) -> i64 {
    match label {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        _ => 0,
    }
}

/// 距下一个周一的天数（今天为周一也取下周一，与 Tauri `nextMondayDelta` 同口径）。
fn next_monday_delta(today: NaiveDate) -> i64 {
    let js = today.weekday().num_days_from_sunday() as i64;
    let delta = (8 - js) % 7;
    if delta == 0 { 7 } else { delta }
}

/// 未来最近的 X 号（含今天；目标月无该日号则顺延，如 31 号跳过小月）。
fn next_monthly_anchor(today: NaiveDate, day_of_month: u32) -> Option<NaiveDate> {
    for add in 0..12i32 {
        let total = today.year() * 12 + today.month0() as i32 + add;
        let year = total.div_euclid(12);
        let month0 = total.rem_euclid(12) as u32;
        let Some(cand) = NaiveDate::from_ymd_opt(year, month0 + 1, day_of_month) else {
            continue;
        };
        if cand >= today {
            return Some(cand);
        }
    }
    None
}

/// 本地 NaiveDateTime → 本地毫秒（DST 空洞/重叠取最近一次，JS 同语义）。
fn to_local_ms(naive: NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| naive.and_utc().timestamp_millis())
}

/// 取第 `index` 个捕获组文本（缺组按空串）。
fn group<'t>(caps: &Captures<'t>, index: usize) -> &'t str {
    caps.get(index).map(|m| m.as_str()).unwrap_or("")
}

/// `#` / `@` 是否在词首（行首或前一个字符为空白）。
///
/// Rune 的未命中内联创建扩展用它防「C#开发」「a@b」这类词内符号被吃掉；
/// 命中已有项目/标签时仍按 Tauri 原口径剥离（不额外收窄）。
fn at_token_start(raw: &str, start: usize) -> bool {
    start == 0
        || raw[..start]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace)
}

/// 项目/标签命中：标题精确优先，其次第一个前缀命中（Tauri 同口径）。
fn find_hit(list: &[(i64, String)], name: &str) -> Option<(i64, String)> {
    list.iter()
        .find(|(_, title)| title == name)
        .or_else(|| list.iter().find(|(_, title)| title.starts_with(name)))
        .cloned()
}

/// 解析快速输入（纯函数；`ctx.now` 由调用方注入，测试可复算）。
// 消费体必须是闭包才能让 `return` 只退出本次匹配（宏无法给 block 片段加标签）。
#[allow(clippy::redundant_closure_call)]
pub fn parse(raw: &str, ctx: &QuickContext<'_>) -> ParsedQuick {
    let today = ctx.now.date();
    let mut strips: Vec<(usize, usize)> = Vec::new();
    let mut due_date: Option<NaiveDate> = None;
    let mut due_date_start: Option<usize> = None;
    let mut time_token: Option<(u32, u32)> = None;
    let mut time_start: Option<usize> = None;
    let mut priority = 0;
    let mut project: Option<(Option<i64>, String)> = None;
    let mut labels: Vec<(Option<i64>, String)> = Vec::new();
    let mut duration_minutes: Option<i64> = None;
    let mut repeat: Option<ParsedRepeat> = None;
    let mut repeat_anchor: Option<NaiveDate> = None;

    fn set_due(
        due: &mut Option<NaiveDate>,
        start_at: &mut Option<usize>,
        start: usize,
        date: NaiveDate,
    ) {
        if start_at.is_none_or(|prev| start >= prev) {
            *due = Some(date);
            *start_at = Some(start);
        }
    }

    fn set_time(
        token: &mut Option<(u32, u32)>,
        start_at: &mut Option<usize>,
        start: usize,
        h: u32,
        m: u32,
    ) {
        if start_at.is_none_or(|prev| start >= prev) {
            *token = Some((h, m));
            *start_at = Some(start);
        }
    }

    macro_rules! take {
        ($re:expr, |$c:ident| $body:block) => {{
            for caps in $re.captures_iter(raw) {
                let whole = caps.get(0).expect("group 0");
                let (start, end) = (whole.start(), whole.end());
                if strips.iter().any(|&(s, e)| start < e && s < end) {
                    continue;
                }
                let $c = &caps;
                // 包成闭包：$body 里的 `return false` 只退出本次消费，不退出 parse。
                let consume: bool = (|| $body)();
                if consume {
                    strips.push((start, end));
                }
            }
        }};
    }

    let number =
        |c: &Captures<'_>, index: usize| -> i64 { group(c, index).parse::<i64>().unwrap_or(-1) };
    let half = |c: &Captures<'_>, index: usize| -> bool { c.get(index).is_some() };

    // ---- 重复（先于 周X/M月d日：每周X 内含 周X，先到先得防拆词）----
    take!(MONTHLY_X, |c| {
        let day = number(c, 1);
        let Some(anchor) = (1..=31)
            .contains(&day)
            .then(|| next_monthly_anchor(today, day as u32))
            .flatten()
        else {
            return false;
        };
        repeat = Some(ParsedRepeat {
            mode: 3,
            after: 1,
            weekdays: 0,
        });
        repeat_anchor = Some(anchor);
        true
    });
    take!(WEEKLY_X, |c| {
        let wd = weekday_js(group(c, 1));
        repeat = Some(ParsedRepeat {
            mode: 2,
            after: 1,
            weekdays: 1 << ((wd + 6) % 7),
        });
        let js_today = today.weekday().num_days_from_sunday() as i64;
        repeat_anchor = Some(today + Duration::days((wd - js_today + 7) % 7));
        true
    });
    take!(BARE_REPEAT, |c| {
        let word = group(c, 1);
        // 「每月32号」整词已被上方 X号 形态拒绝时，裸词不得再吃掉 每月 前缀。
        if word == "每月" {
            let rest = &raw[c.get(0).expect("group 0").end()..];
            if MONTHLY_SUFFIX.is_match(rest) {
                return false;
            }
        }
        repeat = Some(ParsedRepeat {
            mode: if word == "每天" {
                1
            } else if word == "每周" {
                2
            } else {
                3
            },
            after: 1,
            weekdays: 0,
        });
        repeat_anchor = Some(today);
        true
    });

    // ---- 今晚/明晚X点（组合词：日期 + 晚间 12 小时制时刻），先于裸 今晚/明晚 ----
    take!(EVENING_X, |c| {
        let h = number(c, 2);
        if !(1..=12).contains(&h) {
            return false;
        }
        let date = today + Duration::days(if group(c, 1) == "明晚" { 1 } else { 0 });
        let start = c.get(0).expect("group 0").start();
        set_due(&mut due_date, &mut due_date_start, start, date);
        set_time(
            &mut time_token,
            &mut time_start,
            start,
            if h < 12 { h as u32 + 12 } else { 12 },
            if half(c, 3) { 30 } else { 0 },
        );
        true
    });
    take!(EVENING, |c| {
        let date = today + Duration::days(if group(c, 1) == "明晚" { 1 } else { 0 });
        set_due(
            &mut due_date,
            &mut due_date_start,
            c.get(0).expect("group 0").start(),
            date,
        );
        true
    });

    // ---- 相对日词（大后天 必须列在 后天 前，保证长词优先）----
    take!(RELATIVE, |c| {
        let offset = match group(c, 1) {
            "明天" => 1,
            "后天" => 2,
            "大后天" => 3,
            _ => 0,
        };
        set_due(
            &mut due_date,
            &mut due_date_start,
            c.get(0).expect("group 0").start(),
            today + Duration::days(offset),
        );
        true
    });
    // ---- 下周X ----
    take!(NEXT_WEEK, |c| {
        let wd = weekday_js(group(c, 1));
        let pos_from_monday = (wd + 6) % 7;
        let date = today + Duration::days(next_monday_delta(today) + pos_from_monday);
        set_due(
            &mut due_date,
            &mut due_date_start,
            c.get(0).expect("group 0").start(),
            date,
        );
        true
    });
    // ---- 周X（未来最近，含今天）----
    take!(WEEK, |c| {
        let wd = weekday_js(group(c, 1));
        let js_today = today.weekday().num_days_from_sunday() as i64;
        let date = today + Duration::days((wd - js_today + 7) % 7);
        set_due(
            &mut due_date,
            &mut due_date_start,
            c.get(0).expect("group 0").start(),
            date,
        );
        true
    });
    // ---- M月d日 / M月d号 ----
    take!(MONTH_DAY, |c| {
        let month = number(c, 1);
        let day = number(c, 2);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return false;
        }
        // 平年 2/29、2/30 这类无效日期保留原文（JS Date 会把它们滚到 3 月）。
        let Some(mut cand) = NaiveDate::from_ymd_opt(today.year(), month as u32, day as u32) else {
            return false;
        };
        if cand < today {
            match NaiveDate::from_ymd_opt(today.year() + 1, month as u32, day as u32) {
                Some(next) => cand = next,
                None => return false,
            }
        }
        set_due(
            &mut due_date,
            &mut due_date_start,
            c.get(0).expect("group 0").start(),
            cand,
        );
        true
    });

    // ---- 时刻：时段词 + X点(半)（上午13点 / 中午3点 这类越界词不识别保原文）----
    take!(PART_TIME, |c| {
        let part = group(c, 1);
        let h = number(c, 2);
        let minute = if half(c, 3) { 30 } else { 0 };
        let start = c.get(0).expect("group 0").start();
        if part == "中午" {
            // 口语窗口约 11:00–14:00：11 点按上午、12 点恒正午、1/2 点按午后。
            match h {
                12 => set_time(&mut time_token, &mut time_start, start, 12, minute),
                1 | 2 => set_time(
                    &mut time_token,
                    &mut time_start,
                    start,
                    h as u32 + 12,
                    minute,
                ),
                11 => set_time(&mut time_token, &mut time_start, start, 11, minute),
                _ => return false,
            }
            return true;
        }
        if h > 12 {
            return false;
        }
        let hour = if matches!(part, "下午" | "傍晚" | "晚上") && h < 12 {
            h as u32 + 12
        } else if matches!(part, "下午" | "傍晚" | "晚上") {
            12
        } else {
            h as u32
        };
        set_time(&mut time_token, &mut time_start, start, hour, minute);
        true
    });
    // ---- 时刻：X点半 / X点钟（裸数字必须带 半/钟 后缀，防「三点原因」枚举误伤）----
    take!(BARE_TIME, |c| {
        let h = number(c, 1);
        if h > 23 {
            return false;
        }
        let minute = if group(c, 0).ends_with('半') { 30 } else { 0 };
        set_time(
            &mut time_token,
            &mut time_start,
            c.get(0).expect("group 0").start(),
            h as u32,
            minute,
        );
        true
    });
    // ---- 时刻：HH:mm（前后不得粘连数字，防「比分2:10」「13:45:22」误伤）----
    take!(CLOCK, |c| {
        let whole = c.get(0).expect("group 0");
        let (start, end) = (whole.start(), whole.end());
        if start > 0 && raw.as_bytes()[start - 1].is_ascii_digit() {
            return false;
        }
        let next = raw[end..].chars().next();
        if next.is_some_and(|ch| ch.is_ascii_digit() || ch == ':' || ch == '：') {
            return false;
        }
        let h = number(c, 1);
        let min = number(c, 2);
        if h > 23 || min > 59 {
            return false;
        }
        set_time(
            &mut time_token,
            &mut time_start,
            start,
            h as u32,
            min as u32,
        );
        true
    });

    // ---- 优先级 !1-!5（跳过 !12 这类多位数前缀误命中）----
    for m in PRIORITY.find_iter(raw) {
        let (start, end) = (m.start(), m.end());
        if strips.iter().any(|&(s, e)| start < e && s < end) {
            continue;
        }
        if raw[end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_digit())
        {
            continue;
        }
        priority = m.as_str()[1..].parse::<i32>().unwrap_or(0);
        strips.push((start, end));
    }
    // ---- 项目 #名称 / 标签 @名称（命中剥离；未命中按 resolve_unknown 决定）----
    take!(PROJECT_TOKEN, |c| {
        let name = group(c, 1);
        match find_hit(ctx.projects, name) {
            Some((id, title)) => {
                project = Some((Some(id), title));
                true
            }
            None if ctx.resolve_unknown
                && at_token_start(raw, c.get(0).expect("group 0").start()) =>
            {
                project = Some((None, name.to_string()));
                true
            }
            None => false,
        }
    });
    take!(LABEL_TOKEN, |c| {
        let name = group(c, 1);
        let hit = match find_hit(ctx.labels, name) {
            Some((id, title)) => Some((Some(id), title)),
            None if ctx.resolve_unknown
                && at_token_start(raw, c.get(0).expect("group 0").start()) =>
            {
                Some((None, name.to_string()))
            }
            None => None,
        };
        let Some(hit) = hit else { return false };
        let duplicate = labels.iter().any(|(id, title)| match (id, &hit.0) {
            (Some(a), Some(b)) => a == b,
            _ => title == &hit.1,
        });
        if !duplicate {
            labels.push(hit);
        }
        true
    });

    // ---- 时长（多 token 后者覆盖，与日期同口径）----
    take!(DURATION_HM, |c| {
        duration_minutes = Some(number(c, 1) * 60 + number(c, 2));
        true
    });
    take!(HALF_HOUR, |c| {
        let start = c.get(0).expect("group 0").start();
        if start > 0 && raw.as_bytes()[start - 1].is_ascii_digit() {
            return false;
        }
        // 前一个字是「一/两/几/个」时是「一个半小时」类歧义。
        if start > 0
            && raw[..start]
                .chars()
                .next_back()
                .is_some_and(|ch| "一两几个".contains(ch))
        {
            return false;
        }
        let end = c.get(0).expect("group 0").end();
        if raw[end..]
            .chars()
            .next()
            .is_some_and(|ch| "后之以内".contains(ch))
        {
            return false;
        }
        duration_minutes = Some(30);
        true
    });
    take!(DURATION, |c| {
        let whole = c.get(0).expect("group 0");
        let (start, end) = (whole.start(), whole.end());
        if start > 0 && raw.as_bytes()[start - 1].is_ascii_digit() {
            return false;
        }
        if raw[end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_digit() || ch.is_ascii_alphabetic())
        {
            return false;
        }
        if raw[end..]
            .chars()
            .next()
            .is_some_and(|ch| "后之以内".contains(ch))
        {
            return false;
        }
        let text = whole.as_str();
        let number = group(c, 1).parse::<f64>().unwrap_or(0.0);
        duration_minutes = Some(
            if text.contains('h') || text.contains('H') || text.contains("小时") {
                (number * 60.0).round() as i64
            } else {
                number.round() as i64
            },
        );
        true
    });

    // ---- 时刻与日期/重复锚点组合 ----
    let date_token = due_date;
    let rep_rule = repeat;
    let mut final_due = date_token.map(|date| date.and_time(NaiveTime::MIN));
    if final_due.is_none()
        && let Some(anchor) = repeat_anchor
    {
        final_due = Some(anchor.and_time(NaiveTime::MIN));
    }
    let mut due_has_time = false;
    if let Some((hour, minute)) = time_token {
        let base = final_due.unwrap_or_else(|| today.and_time(NaiveTime::MIN));
        let Some(mut combined) = base.date().and_hms_opt(hour, minute, 0) else {
            return ParsedQuick::default();
        };
        // 已过顺延明天：仅无显式日期时；重复按天档同样顺延，周/月锚点保序列对齐。
        if date_token.is_none() && combined < ctx.now && rep_rule.is_none_or(|rule| rule.mode == 1)
        {
            combined += Duration::days(1);
        }
        final_due = Some(combined);
        due_has_time = true;
    }

    // ---- 剥离命中区间并收敛空白 ----
    let mut title = String::with_capacity(raw.len());
    let mut cursor = 0;
    let mut sorted = strips.clone();
    sorted.sort_by_key(|&(start, _)| start);
    for (start, end) in sorted {
        title.push_str(&raw[cursor..start]);
        cursor = end;
    }
    title.push_str(&raw[cursor..]);
    let title = BLANK_RUN.replace_all(&title, " ").trim().to_string();

    let (project_id, project_name) = match project {
        Some((id, name)) => (id, Some(name)),
        None => (None, None),
    };
    let label_ids = labels.iter().filter_map(|(id, _)| *id).collect();
    let label_names = labels.into_iter().map(|(_, name)| name).collect();

    ParsedQuick {
        title,
        due: final_due.map(to_local_ms),
        due_has_time,
        priority,
        project_id,
        project_name,
        label_ids,
        label_names,
        duration_minutes,
        repeat,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M").expect("naive datetime")
    }

    fn local_text(ms: i64) -> String {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .expect("local")
            .naive_local()
            .format("%Y-%m-%dT%H:%M")
            .to_string()
    }

    /// 双端共享向量（Tauri TS / Dart / Rune 三端同一组输入/期望）。
    #[test]
    fn shared_vectors_parse_identically() {
        let raw = include_str!(
            "../../desktop-tauri/src/features/todo/shared/parse-quick-input-vectors.json"
        );
        let doc: serde_json::Value = serde_json::from_str(raw).expect("vectors json");
        let now = at(doc["now"].as_str().expect("now"));
        let projects: Vec<(i64, String)> = doc["projects"]
            .as_array()
            .expect("projects")
            .iter()
            .map(|p| {
                (
                    p["id"].as_i64().expect("project id"),
                    p["title"].as_str().expect("project title").to_string(),
                )
            })
            .collect();
        let labels: Vec<(i64, String)> = doc["labels"]
            .as_array()
            .expect("labels")
            .iter()
            .map(|l| {
                (
                    l["id"].as_i64().expect("label id"),
                    l["title"].as_str().expect("label title").to_string(),
                )
            })
            .collect();
        let ctx = QuickContext {
            projects: &projects,
            labels: &labels,
            now,
            resolve_unknown: false,
        };
        for vector in doc["vectors"].as_array().expect("vectors") {
            let name = vector["name"].as_str().expect("name");
            let input = vector["input"].as_str().expect("input");
            let parsed = parse(input, &ctx);
            let expect = &vector["expect"];
            assert_eq!(
                parsed.title,
                expect["title"].as_str().expect("title"),
                "{name}: title"
            );
            match expect["due"].as_str() {
                Some(due) => {
                    let actual = parsed.due.unwrap_or_else(|| panic!("{name}: 缺少 due"));
                    assert_eq!(local_text(actual), due, "{name}: due");
                }
                None => assert!(parsed.due.is_none(), "{name}: due 应为空"),
            }
            assert_eq!(
                parsed.due_has_time,
                expect["dueHasTime"].as_bool().unwrap_or(false),
                "{name}: dueHasTime"
            );
            assert_eq!(
                parsed.priority,
                expect["priority"].as_i64().unwrap_or(0) as i32,
                "{name}: priority"
            );
            assert_eq!(
                parsed.project_id,
                expect["projectId"].as_i64(),
                "{name}: projectId"
            );
            let expected_labels: Vec<i64> = expect["labelIds"]
                .as_array()
                .map(|ids| ids.iter().filter_map(|id| id.as_i64()).collect())
                .unwrap_or_default();
            assert_eq!(parsed.label_ids, expected_labels, "{name}: labelIds");
            assert_eq!(
                parsed.duration_minutes,
                expect["durationMinutes"].as_i64(),
                "{name}: durationMinutes"
            );
            let expected_repeat = expect["repeat"].as_object().map(|r| ParsedRepeat {
                mode: r["mode"].as_i64().unwrap_or(0) as i32,
                after: r["after"].as_i64().unwrap_or(1),
                weekdays: r["weekdays"].as_i64().unwrap_or(0) as i32,
            });
            assert_eq!(parsed.repeat, expected_repeat, "{name}: repeat");
        }
    }

    /// Rune 壳层扩展：未命中 `#项目` / `@标签` 也剥离并回传名称（内联创建入口）。
    #[test]
    fn resolve_unknown_keeps_inline_create_entry() {
        let ctx = QuickContext {
            projects: &[],
            labels: &[],
            now: at("2026-08-26T15:30"),
            resolve_unknown: true,
        };
        let parsed = parse("写周报 #新项目 @新标签", &ctx);
        assert_eq!(parsed.title, "写周报");
        assert_eq!(parsed.project_name.as_deref(), Some("新项目"));
        assert_eq!(parsed.label_names, vec!["新标签".to_string()]);
        assert!(parsed.project_id.is_none());
        assert!(parsed.label_ids.is_empty());

        // Tauri 口径（false）：未命中 token 留在标题里，不损字。
        let ctx = QuickContext {
            resolve_unknown: false,
            ..ctx
        };
        let parsed = parse("写周报 #新项目", &ctx);
        assert_eq!(parsed.title, "写周报 #新项目");
        assert!(parsed.project_name.is_none());

        // 词内 `#`（C#开发）不触发内联创建。
        let ctx = QuickContext {
            resolve_unknown: true,
            ..ctx
        };
        let parsed = parse("C#开发 复盘", &ctx);
        assert_eq!(parsed.title, "C#开发 复盘");
        assert!(parsed.project_name.is_none());
    }

    #[test]
    fn month_day_rejects_impossible_dates() {
        let ctx = QuickContext {
            projects: &[],
            labels: &[],
            now: at("2026-08-26T15:30"),
            resolve_unknown: false,
        };
        assert_eq!(parse("2月29日聚会", &ctx).title, "2月29日聚会");
        assert_eq!(parse("4月31日聚会", &ctx).title, "4月31日聚会");
        assert!(parse("12月31日聚会", &ctx).due.is_some());
    }
}
