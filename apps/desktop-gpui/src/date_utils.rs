//! 日期 / 时间展示纯函数：React 桌面端日期工具的 Rust 移植。
//!
//! 真值来源（逐函数对齐，不按记忆重写）：
//! - `apps/desktop-tauri/src/lib/date-utils.ts`：`startOfDay` / `addDays` / `startOfWeek` /
//!   `formatYmd` / `dayKey` / `relativeLabel` / `dayLabel` / `hasTimePart` /
//!   `weekRangeLabel`
//! - `apps/desktop-tauri/src/features/todo/shared/time.ts`：`formatRelativeTime` /
//!   `formatDateTime`
//! - `apps/desktop-tauri/src/features/todo/desktop/task-list-view.tsx` 的 `dueText`（与
//!   `task-table-view.tsx` 的 `dateTextOf` 同口径）：`|due - now| <= 15 天` 走
//!   date-fns `formatDistanceToNow`（zhCN + addSuffix），否则 `MM-dd`
//!
//! 时区口径与 React 一致：年月日与时分全部取**本地时区**（chrono::Local），
//! 不做 UTC 换算；「日」的边界是本地零点，跨月 / 跨年 / 闰日一律按本地日历推进。
//! date-fns 的时区修正（`getTimezoneOffsetInMilliseconds`）一并移植，跨夏令时的
//! 说法与 TS 相同。
//!
//! `format_due_label` 的 zhCN 词表（date-fns）：不到 1 分钟 / N 分钟 / 大约 1 小时 /
//! 大约 N 小时 / 1 天 / N 天；未来加「内」、过去加「前」——**不存在「大约 N 天后」**
//! （zhCN 的 future 后缀就是「内」）。行文案也不存在「今天 HH:mm」：那是移动端
//! `formatDueShort` 的写法，桌面任务行在 ±15 天内一律是 date-fns 相对文案，
//! 详情编辑器则用 `format_date_time`（`yyyy-MM-dd HH:mm`）。
//!
//! TS 对无效时间戳会抛 `RangeError` 或产出 `NaN`；Rust 侧展示函数统一回落到
//! [`UNKNOWN`]（"—"，与 `app.rs` 既有兜底一致），`start_of_day` / `add_days`
//! 这类几何函数则原样返回入参。

#![allow(dead_code)] // 接入列表行 / 详情前 bin 里暂无调用点（quick_add.rs 同口径）

use chrono::{DateTime, Datelike, Days, Duration, Local, LocalResult, NaiveDate, TimeZone};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;
/// `dueText` 的相对时间窗口：±15 天（TS 为 `15 * 24 * 3600 * 1000`，含端点）。
const DUE_WINDOW_MS: u64 = 15 * (DAY_MS as u64);
/// date-fns `minutesInDay` / `minutesInAlmostTwoDays`（zhCN 词表的分档边界）。
const MINUTES_IN_DAY: i64 = 1_440;
const MINUTES_IN_ALMOST_TWO_DAYS: i64 = 2_520;

/// 无效时间戳的展示兜底（TS 侧无此路径，属 Rust-only 安全回落）。
const UNKNOWN: &str = "—";

/// 本地时区下的 `DateTime`；超出 chrono 可表示范围时为 `None`。
fn local_datetime(ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(ms).single()
}

fn local_date(ms: i64) -> Option<NaiveDate> {
    local_datetime(ms).map(|value| value.date_naive())
}

/// 某个本地日历日的零点毫秒。夏令时把零点跳过时回落 `None`（与 `logic::day_start`
/// 的 `.single()` 同口径），展示层再退回入参。
fn local_midnight_of(date: NaiveDate) -> Option<i64> {
    let naive = date.and_hms_opt(0, 0, 0)?;
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(value) => Some(value.timestamp_millis()),
        LocalResult::Ambiguous(earliest, _) => Some(earliest.timestamp_millis()),
        LocalResult::None => None,
    }
}

fn start_of_day_opt(ms: i64) -> Option<i64> {
    local_midnight_of(local_date(ms)?)
}

fn now_millis() -> i64 {
    Local::now().timestamp_millis()
}

/// 当日零点（本地时区）毫秒，等价 TS `startOfDay(new Date(ms))`；无效时间戳原样返回。
pub fn start_of_day(ms: i64) -> i64 {
    start_of_day_opt(ms).unwrap_or(ms)
}

/// 下一个本地日历日零点（处理夏令时 23/25 小时日）；无效时间戳回落 +24h。
pub fn next_day_start(ms: i64) -> i64 {
    local_date(ms)
        .and_then(|date| date.succ_opt())
        .and_then(local_midnight_of)
        .unwrap_or_else(|| ms.saturating_add(DAY_MS))
}

/// 以上述 `today_zero` 为今天零点，返回连续 7 个本地日历日的 8 个边界：
/// `[今天-6 零点, 今天-5 零点, …, 今天零点, 明天零点]`。
///
/// 只做 8 次本地区间换算；供 7 日分桶（统计活动量）按边界比较定位日期，
/// 避免对每条任务各做一次 `start_of_day`（20k 近 7 日任务从 1.4 万次降为 8 次）。
/// 夏令时 23/25 小时日由逐日 `local_midnight_of` 自然处理。
pub fn day_bounds_ending(today_zero: i64) -> [i64; 8] {
    let today_zero = start_of_day(today_zero);
    let mut out = [today_zero; 8];
    let Some(date) = local_date(today_zero) else {
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = today_zero + (index as i64 - 6) * DAY_MS;
        }
        return out;
    };
    for (index, slot) in out.iter_mut().enumerate() {
        let delta = index as i64 - 6;
        let target = if delta >= 0 {
            date.checked_add_days(Days::new(delta as u64))
        } else {
            date.checked_sub_days(Days::new((-delta) as u64))
        };
        *slot = target
            .and_then(local_midnight_of)
            .unwrap_or(today_zero + delta * DAY_MS);
    }
    out
}

/// 某本地日历日的 23:59:59 毫秒（重复规则「结束=日期」落库口径，Tauri 同款）。
pub fn end_of_day(ms: i64) -> i64 {
    let Some(date) = local_date(ms) else {
        return ms;
    };
    let Some(naive) = date.and_hms_opt(23, 59, 59) else {
        return ms;
    };
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(value) => value.timestamp_millis(),
        LocalResult::Ambiguous(_, latest) => latest.timestamp_millis(),
        LocalResult::None => ms,
    }
}

/// 日期选择器可选年份范围（Tauri `YEAR_MIN..=YEAR_MAX`）。
pub const PICKER_YEAR_MIN: i32 = 1900;
pub const PICKER_YEAR_MAX: i32 = 2100;

/// 年份分页起始年：12 年一页，尽量居中当前年并夹在可选范围内。
pub fn picker_year_page_start(year: i32) -> i32 {
    (year - 5).clamp(PICKER_YEAR_MIN, PICKER_YEAR_MAX - 11)
}

/// 按本地日历增减天数，返回目标日零点毫秒，等价 TS
/// `addDays(new Date(ms), days)`（内部先 `startOfDay`）。无效时间戳原样返回。
pub fn add_days(ms: i64, days: i64) -> i64 {
    let Some(date) = local_date(ms) else {
        return ms;
    };
    // 展示层只做日历推进；极端入参夹到 ±1000 年，避免 chrono 时长构造 panic。
    let clamped = days.clamp(-366_000, 366_000);
    let Some(shifted) = date.checked_add_signed(Duration::days(clamped)) else {
        return ms;
    };
    local_midnight_of(shifted).unwrap_or(ms)
}

/// 所在周的周一零点毫秒，等价 TS `startOfWeek`（周一首日；周日不前滚到下一周）。
pub fn start_of_week(ms: i64) -> i64 {
    match local_date(ms) {
        Some(date) => add_days(ms, -(date.weekday().num_days_from_monday() as i64)),
        None => ms,
    }
}

/// `YYYY-MM-DD`，等价 TS `formatYmd`。
pub fn format_ymd(ms: i64) -> String {
    local_datetime(ms)
        .map(|value| {
            format!(
                "{:04}-{:02}-{:02}",
                value.year(),
                value.month(),
                value.day()
            )
        })
        .unwrap_or_else(|| UNKNOWN.to_string())
}

/// 本地日键 `YYYY-MM-DD`，等价 TS `dayKey`（跨天判断 / 日历分组的比较单位）。
pub fn day_key(ms: i64) -> String {
    format_ymd(ms)
}

/// `M月D日`，等价 TS `dayLabel`（周范围、日历等场景）。
pub fn day_label(ms: i64) -> String {
    local_datetime(ms)
        .map(|value| format!("{}月{}日", value.month(), value.day()))
        .unwrap_or_else(|| UNKNOWN.to_string())
}

/// 日级相对文案：今天 / N天后 / N天前，等价 TS `relativeLabel(date)`（`now` 可注入）。
pub fn relative_label(ms: i64, now_ms: i64) -> String {
    match day_offset(ms, now_ms) {
        Some(0) => "今天".to_string(),
        Some(days) if days > 0 => format!("{days}天后"),
        Some(days) => format!("{}天前", -days),
        None => UNKNOWN.to_string(),
    }
}

/// 与「今天」的本地日差（TS 用 `Math.round((startOfDay(a) - startOfDay(now)) / DAY_MS)`）。
fn day_offset(ms: i64, now_ms: i64) -> Option<i64> {
    let target = start_of_day_opt(ms)?;
    let today = start_of_day_opt(now_ms)?;
    Some(((target as f64 - today as f64) / DAY_MS as f64).round() as i64)
}

/// 是否带时分（本地时钟任一字段非零），等价 TS `hasTimePart`。
/// TS 的 `null | undefined` 对应 `None`，两者都返回 `false`。
pub fn has_time_part(ms: Option<i64>) -> bool {
    let Some(ms) = ms else {
        return false;
    };
    let Some(value) = local_datetime(ms) else {
        return false;
    };
    let time = value.time();
    use chrono::Timelike;
    time.hour() != 0 || time.minute() != 0 || time.second() != 0 || time.nanosecond() != 0
}

/// 周范围文案，等价 TS `weekRangeLabel`：同年 `9月1日 – 9月7日`，
/// 跨年 `2026年12月28日 – 1月3日`（连接符是 en dash 前后各一空格）。
pub fn week_range_label(start_ms: i64, end_ms: i64) -> String {
    match (local_datetime(start_ms), local_datetime(end_ms)) {
        (Some(start), Some(end)) => {
            let head = if start.year() == end.year() {
                day_label(start_ms)
            } else {
                format!("{}年{}", start.year(), day_label(start_ms))
            };
            format!("{head} – {}", day_label(end_ms))
        }
        _ => UNKNOWN.to_string(),
    }
}

/// 小时级相对时间，等价 TS `formatRelativeTime`（`now` 可注入）：
/// 刚刚 / N分钟前 / N小时前 / N天前 / 七天以上回落 `YYYY-MM-DD`。
/// TS 用 `floor`，未来时间（diff 为负）同样落到「刚刚」。
pub fn format_relative_time(ms: i64, now_ms: i64) -> String {
    let diff = now_ms.saturating_sub(ms);
    if diff < MINUTE_MS {
        "刚刚".to_string()
    } else if diff < HOUR_MS {
        format!("{}分钟前", diff / MINUTE_MS)
    } else if diff < DAY_MS {
        format!("{}小时前", diff / HOUR_MS)
    } else if diff < 7 * DAY_MS {
        format!("{}天前", diff / DAY_MS)
    } else {
        format_ymd(ms)
    }
}

/// `yyyy-MM-dd HH:mm`，等价 TS `formatDateTime`（详情 / 编辑器里的日期展示）。
pub fn format_date_time(ms: i64) -> String {
    local_datetime(ms)
        .map(|value| value.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| UNKNOWN.to_string())
}

/// 任务行 / 详情里的截止文案，等价 TS `dueText(dueDate)`：
/// `|due - now| <= 15 天` 时是 date-fns `formatDistanceToNow(zhCN, addSuffix)`
/// 的结果（如「大约 9 小时内」「3 天内」「2 天前」），否则 `MM-dd`。
///
/// `now_ms` 是 TS 里 `Date.now()` 的注入点，便于固定时间做单测。
/// 日历右栏日分组头：今天 / `M月d日 周X`（Tauri `dayHeadLabel` 同口径）。
pub fn calendar_group_label(day_ms: i64, now_ms: i64) -> String {
    let Some(date) = local_date(day_ms) else {
        return String::new();
    };
    if start_of_day(day_ms) == start_of_day(now_ms) {
        return "今天".to_string();
    }
    const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
    let weekday = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
    format!("{} 月 {} 日 {}", date.month(), date.day(), weekday)
}

/// 中文星期全称（`星期一`…`星期日`），日历右栏日期头 / 议程日头用。
pub fn weekday_cn(day_ms: i64) -> &'static str {
    const WEEKDAYS: [&str; 7] = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ];
    local_date(day_ms)
        .map(|date| WEEKDAYS[date.weekday().num_days_from_monday() as usize])
        .unwrap_or("")
}

/// `MM-dd` 绝对日期（看板卡片截止胶囊等只放得下月日的位置）。
pub fn format_mm_dd(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%m-%d").to_string())
        .unwrap_or_default()
}

pub fn format_due_label(due_ms: i64, now_ms: i64) -> String {
    if due_ms.abs_diff(now_ms) > DUE_WINDOW_MS {
        return month_day(due_ms);
    }
    let (Some(due_dt), Some(now_dt)) = (local_datetime(due_ms), local_datetime(now_ms)) else {
        return UNKNOWN.to_string();
    };

    // date-fns 的 minutes：先按 UTC 秒差算，再用两端时区偏移修正成墙面时间差。
    // 复用上面已取到的本地 DateTime，避免对两端再做两次时区换算。
    let (earlier_ms, later_ms, earlier_offset, later_offset) = if due_ms <= now_ms {
        (
            due_ms,
            now_ms,
            due_dt.offset().local_minus_utc() as i64,
            now_dt.offset().local_minus_utc() as i64,
        )
    } else {
        (
            now_ms,
            due_ms,
            now_dt.offset().local_minus_utc() as i64,
            due_dt.offset().local_minus_utc() as i64,
        )
    };
    let seconds = (later_ms - earlier_ms) / 1000;
    let offset_seconds = earlier_offset - later_offset;
    let minutes = ((seconds - offset_seconds) as f64 / 60.0).round() as i64;

    let mut text = if minutes < 2 {
        if minutes == 0 {
            "不到 1 分钟".to_string()
        } else {
            format!("{minutes} 分钟")
        }
    } else if minutes < 45 {
        format!("{minutes} 分钟")
    } else if minutes < 90 {
        "大约 1 小时".to_string()
    } else if minutes < MINUTES_IN_DAY {
        format!("大约 {} 小时", (minutes as f64 / 60.0).round() as i64)
    } else if minutes < MINUTES_IN_ALMOST_TWO_DAYS {
        "1 天".to_string()
    } else {
        format!("{} 天", (minutes as f64 / 1440.0).round() as i64)
    };
    text.push_str(if due_ms > now_ms { "内" } else { "前" });
    text
}

/// 日级标签：今天 / 明天 / 昨天，同年 `MM-DD`，跨年 `YYYY-MM-DD`。
/// （TS 桌面端无此函数，语义对齐 `app.rs` 既有的 `format_due`；`now` 取系统时钟。）
pub fn format_day_label(ms: i64) -> String {
    format_day_label_at(ms, now_millis())
}

/// [`format_day_label`] 的 `now` 注入版，便于固定时间做单测。
pub fn format_day_label_at(ms: i64, now_ms: i64) -> String {
    match day_offset(ms, now_ms) {
        Some(0) => "今天".to_string(),
        Some(1) => "明天".to_string(),
        Some(-1) => "昨天".to_string(),
        Some(_) => match (local_date(ms), local_date(now_ms)) {
            (Some(target), Some(today)) if target.year() == today.year() => month_day(ms),
            (Some(_), Some(_)) => format_ymd(ms),
            _ => UNKNOWN.to_string(),
        },
        None => UNKNOWN.to_string(),
    }
}

/// `MM-dd`（零填充），等价 `dueText` / `dateTextOf` 的绝对日期分支。
fn month_day(ms: i64) -> String {
    local_datetime(ms)
        .map(|value| value.format("%m-%d").to_string())
        .unwrap_or_else(|| UNKNOWN.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造本地时区墙上时间（不硬编码 UTC 偏移，跟着运行机器的时区走）。
    /// 测试用日期均避开了常见时区的夏令时空档。
    fn local_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .expect("测试时刻应存在于本地时区")
            .timestamp_millis()
    }

    // ---------- date-utils.ts：startOfDay / addDays / startOfWeek ----------

    #[test]
    fn start_of_day_zeroes_local_clock() {
        let night = local_ms(2026, 9, 6, 23, 59);
        let midnight = local_ms(2026, 9, 6, 0, 0);
        assert_eq!(start_of_day(night), midnight);
        assert_eq!(start_of_day(midnight), midnight);
        // 同一天内不同时刻的起点一致
        assert_eq!(start_of_day(local_ms(2026, 9, 6, 0, 1)), midnight);
    }

    #[test]
    fn add_days_crosses_month_year_and_leap_day() {
        assert_eq!(
            add_days(local_ms(2026, 9, 30, 10, 0), 1),
            local_ms(2026, 10, 1, 0, 0)
        );
        assert_eq!(
            add_days(local_ms(2026, 12, 31, 10, 0), 1),
            local_ms(2027, 1, 1, 0, 0)
        );
        assert_eq!(
            add_days(local_ms(2027, 1, 1, 10, 0), -1),
            local_ms(2026, 12, 31, 0, 0)
        );
        assert_eq!(
            add_days(local_ms(2028, 2, 28, 10, 0), 1),
            local_ms(2028, 2, 29, 0, 0)
        );
    }

    #[test]
    fn start_of_week_returns_monday_including_sunday_and_year_boundary() {
        let monday = local_ms(2026, 8, 24, 0, 0);
        // 2026-08-24 是周一
        assert_eq!(start_of_week(local_ms(2026, 8, 24, 13, 0)), monday);
        // 周六、周日都回退到同一个周一（周日不前滚到下一周）
        assert_eq!(start_of_week(local_ms(2026, 8, 29, 9, 0)), monday);
        assert_eq!(start_of_week(local_ms(2026, 8, 30, 9, 0)), monday);
        // 跨月
        assert_eq!(
            start_of_week(local_ms(2026, 9, 1, 9, 0)),
            local_ms(2026, 8, 31, 0, 0)
        );
        // 跨年（2027-01-01 是周五）
        assert_eq!(
            start_of_week(local_ms(2027, 1, 1, 9, 0)),
            local_ms(2026, 12, 28, 0, 0)
        );
    }

    // ---------- date-utils.ts：formatYmd / dayKey / dayLabel / weekRangeLabel ----------

    #[test]
    fn format_ymd_pads_month_and_day() {
        assert_eq!(format_ymd(local_ms(2026, 1, 5, 10, 0)), "2026-01-05");
        assert_eq!(format_ymd(local_ms(2026, 12, 25, 23, 59)), "2026-12-25");
    }

    #[test]
    fn day_key_uses_local_day_boundary() {
        assert_eq!(day_key(local_ms(2026, 9, 6, 0, 0)), "2026-09-06");
        assert_eq!(day_key(local_ms(2026, 9, 6, 23, 59)), "2026-09-06");
        assert_eq!(day_key(local_ms(2026, 9, 7, 0, 0)), "2026-09-07");
        // 字典序即时间序（月度视图断点判断依赖它）
        assert!(day_key(local_ms(2026, 9, 9, 8, 0)) < day_key(local_ms(2026, 10, 1, 8, 0)));
    }

    #[test]
    fn day_label_and_week_range_label() {
        assert_eq!(day_label(local_ms(2026, 9, 6, 10, 0)), "9月6日");
        assert_eq!(
            week_range_label(local_ms(2026, 9, 1, 0, 0), local_ms(2026, 9, 7, 0, 0)),
            "9月1日 – 9月7日"
        );
        assert_eq!(
            week_range_label(local_ms(2026, 8, 31, 0, 0), local_ms(2026, 9, 6, 0, 0)),
            "8月31日 – 9月6日"
        );
        assert_eq!(
            week_range_label(local_ms(2026, 12, 28, 0, 0), local_ms(2027, 1, 3, 0, 0)),
            "2026年12月28日 – 1月3日"
        );
    }

    #[test]
    fn relative_label_rounds_local_day_gap() {
        let now = local_ms(2026, 9, 6, 0, 30);
        assert_eq!(relative_label(local_ms(2026, 9, 6, 8, 0), now), "今天");
        assert_eq!(relative_label(local_ms(2026, 9, 9, 8, 0), now), "3天后");
        assert_eq!(relative_label(local_ms(2026, 9, 4, 8, 0), now), "2天前");
    }

    #[test]
    fn has_time_part_checks_local_clock() {
        assert!(!has_time_part(None));
        assert!(!has_time_part(Some(local_ms(2026, 9, 6, 0, 0))));
        assert!(has_time_part(Some(local_ms(2026, 9, 6, 10, 30))));
        assert!(has_time_part(Some(local_ms(2026, 9, 6, 0, 0) + 1)));
    }

    // ---------- time.ts：formatRelativeTime / formatDateTime ----------

    #[test]
    fn format_relative_time_port() {
        let now = local_ms(2026, 9, 6, 12, 0);
        assert_eq!(format_relative_time(now - 30_000, now), "刚刚");
        assert_eq!(format_relative_time(now - 5 * MINUTE_MS, now), "5分钟前");
        assert_eq!(format_relative_time(now - 3 * HOUR_MS, now), "3小时前");
        assert_eq!(format_relative_time(now - 2 * DAY_MS, now), "2天前");
        // 七天以上回落 YYYY-MM-DD
        assert_eq!(
            format_relative_time(local_ms(2026, 8, 1, 9, 0), now),
            "2026-08-01"
        );
        // TS 用 floor(diff)，未来时间 diff 为负同样落到「刚刚」
        assert_eq!(format_relative_time(now + HOUR_MS, now), "刚刚");
    }

    #[test]
    fn format_date_time_matches_ts_shape() {
        assert_eq!(
            format_date_time(local_ms(2026, 9, 6, 9, 5)),
            "2026-09-06 09:05"
        );
        assert_eq!(
            format_date_time(local_ms(2026, 12, 31, 23, 59)),
            "2026-12-31 23:59"
        );
    }

    // ---------- dueText / dateTextOf：date-fns formatDistanceToNow(zhCN) ----------

    #[test]
    fn format_due_label_matches_date_fns_zh_cn() {
        let now = local_ms(2026, 9, 6, 10, 0);
        // 任务行「大约 9 小时内」的来源
        assert_eq!(format_due_label(now + 9 * HOUR_MS, now), "大约 9 小时内");
        assert_eq!(format_due_label(now - 9 * HOUR_MS, now), "大约 9 小时前");
        assert_eq!(format_due_label(now + 44 * MINUTE_MS, now), "44 分钟内");
        assert_eq!(format_due_label(now - 44 * MINUTE_MS, now), "44 分钟前");
        assert_eq!(format_due_label(now + 50 * MINUTE_MS, now), "大约 1 小时内");
        assert_eq!(format_due_label(now + 3 * DAY_MS, now), "3 天内");
        assert_eq!(format_due_label(now - 2 * DAY_MS, now), "2 天前");
        // 1.75 天以内是「1 天」，超出才是「2 天」
        assert_eq!(format_due_label(now + 25 * HOUR_MS, now), "1 天内");
        assert_eq!(format_due_label(now + 2 * DAY_MS, now), "2 天内");
    }

    #[test]
    fn format_due_label_sub_minute_and_now() {
        let now = local_ms(2026, 9, 6, 10, 0);
        // 20 秒 → round(20/60) = 0 →「不到 1 分钟」
        assert_eq!(format_due_label(now + 20_000, now), "不到 1 分钟内");
        assert_eq!(format_due_label(now, now), "不到 1 分钟前");
    }

    #[test]
    fn format_due_label_falls_back_to_month_day_outside_window() {
        let now = local_ms(2026, 9, 6, 10, 0);
        // 14 天仍在窗口内（相对文案），16 天回落 MM-dd
        assert_eq!(
            format_due_label(local_ms(2026, 9, 20, 10, 0), now),
            "14 天内"
        );
        assert_eq!(format_due_label(local_ms(2026, 9, 22, 10, 0), now), "09-22");
        assert_eq!(format_due_label(local_ms(2026, 8, 20, 10, 0), now), "08-20");
        // 跨年窗口内仍是相对文案
        assert_eq!(
            format_due_label(local_ms(2027, 1, 5, 10, 0), local_ms(2026, 12, 28, 10, 0)),
            "8 天内"
        );
        // 跨年窗口外为 MM-dd（不是 YYYY-MM-DD，与 TS dueText 一致）
        assert_eq!(
            format_due_label(local_ms(2027, 1, 5, 10, 0), local_ms(2026, 12, 1, 10, 0)),
            "01-05"
        );
    }

    // ---------- 日级标签（format_day_label_at，now 可注入） ----------

    #[test]
    fn format_day_label_relative_days() {
        let now = local_ms(2026, 9, 6, 10, 0);
        assert_eq!(
            format_day_label_at(local_ms(2026, 9, 6, 23, 50), now),
            "今天"
        );
        assert_eq!(format_day_label_at(local_ms(2026, 9, 7, 0, 0), now), "明天");
        assert_eq!(
            format_day_label_at(local_ms(2026, 9, 5, 23, 59), now),
            "昨天"
        );
        // 同年更远 → MM-DD，跨年 → YYYY-MM-DD
        assert_eq!(
            format_day_label_at(local_ms(2026, 12, 25, 10, 0), now),
            "12-25"
        );
        assert_eq!(
            format_day_label_at(local_ms(2025, 12, 25, 10, 0), now),
            "2025-12-25"
        );
    }

    // ---------- 无效时间戳回落 ----------

    #[test]
    fn invalid_timestamps_fall_back_safely() {
        assert_eq!(format_due_label(i64::MAX, 0), "—");
        assert_eq!(format_day_label_at(i64::MIN, 0), "—");
        assert_eq!(format_ymd(i64::MAX), "—");
        assert_eq!(format_date_time(i64::MAX), "—");
        // TS 对「未来」时间 diff 为负，同样落到「刚刚」
        assert_eq!(format_relative_time(i64::MAX, 0), "刚刚");
        assert_eq!(start_of_day(i64::MAX), i64::MAX);
        assert_eq!(add_days(i64::MAX, 1), i64::MAX);
    }
}

/// 当前本地墙钟毫秒（UI 侧统一取时入口，便于测试注入）。
///
/// 直读 `SystemTime`（unix epoch 毫秒与时区无关）：`chrono::Local::now()` 在
/// Windows 每次要走本地时区换算，投影/行渲染热路径每帧多次调用会拖慢候选投影。
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
