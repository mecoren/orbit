//! 农历 / 节气 / 节日副标签（桌面日历底座）。
//!
//! 移植自 `apps/mobile-flutter/lib/core/lunar/{lunar_calendar,chinese_almanac}.dart`，
//! 与桌面 TS 版 `features/todo/shared/{lunar,almanac}.ts` 同一份压缩表与算法；
//! 修改任一侧必须同步其它两端（三端换算结果必须一致）。
//!
//! 只提供日历所需方向：公历 → 农历、农历 → 公历、当日副标签。
//! `lunarInfo` 覆盖 1900–2100，`sTermInfo` 覆盖 1900–2096；越界返回 `None`，
//! 由调用方降级为不显示副标签（不得 panic）。

use std::sync::LazyLock;

use chrono::{Datelike, NaiveDate, TimeDelta};

include!("lunar_terms.rs");

/// 农历日期值对象（月/日均为农历数字；闰月由 `is_leap_month` 标记）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub is_leap_month: bool,
}

// bounded-by-data: 农历压缩表为固定常量串，解析结果恒为 201 项（1900..=2100）。
static LUNAR_INFO: LazyLock<Vec<u32>> = LazyLock::new(|| {
    LUNAR_INFO_RAW
        .split(',')
        .map(|item| {
            let item = item.trim();
            u32::from_str_radix(item.trim_start_matches("0x"), 16)
                .expect("lunarInfo 压缩表含非法十六进制项")
        })
        .collect()
});

/// 各农历年「正月初一」距基准日的天数（202 项：1900..=2100 起点 + 2101 起点）。
// bounded-by-data: 与 LUNAR_INFO 同长（202 项：起年 + 每年起点），随常量表固定。
static YEAR_START: LazyLock<Vec<i64>> = LazyLock::new(|| {
    let mut starts = Vec::with_capacity(LUNAR_INFO.len() + 1);
    let mut acc = 0i64;
    for year in 1900..1900 + LUNAR_INFO.len() as i32 {
        starts.push(acc);
        acc += year_days_raw(year);
    }
    starts.push(acc);
    starts
});

static BASE_DATE: LazyLock<NaiveDate> =
    LazyLock::new(|| NaiveDate::from_ymd_opt(1900, 1, 31).expect("农历基准日非法"));

fn info(year: i32) -> u32 {
    LUNAR_INFO[(year - 1900) as usize]
}

/// 某农历年的闰月月份（0 = 无闰月）。
fn leap_month(year: i32) -> u32 {
    info(year) & 0xf
}

/// 某农历年闰月的天数（无闰月为 0）。
fn leap_days(year: i32) -> u32 {
    if leap_month(year) == 0 {
        0
    } else if info(year) & 0x10000 != 0 {
        30
    } else {
        29
    }
}

/// 某农历年平月 `month` 的天数。
fn month_days(year: i32, month: u32) -> u32 {
    if info(year) & (0x10000 >> month) != 0 {
        30
    } else {
        29
    }
}

/// 位循环原实现——只用于构建 `YEAR_START`（直接调用 `year_days` 会递归初始化）。
fn year_days_raw(year: i32) -> i64 {
    let mut sum = 348;
    let mut mask = 0x8000;
    while mask > 0x8 {
        if info(year) & mask != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    i64::from(sum + leap_days(year))
}

/// 公历 → 农历。早于基准日或超出 1900–2100 返回 `None`。
pub fn solar_to_lunar(date: NaiveDate) -> Option<LunarDate> {
    if date.year() < 1900 || date.year() > 2100 {
        return None;
    }
    let mut offset = (date - *BASE_DATE).num_days();
    if offset < 0 {
        return None;
    }

    // 二分定位农历年：找最大的 i 使 YEAR_START[i] <= offset。
    let mut lo = 0usize;
    let mut hi = LUNAR_INFO.len() - 1;
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if YEAR_START[mid] <= offset {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let year = 1900 + lo as i32;
    offset -= YEAR_START[lo];

    let leap = leap_month(year);
    let mut is_leap = false;
    let mut month = 1u32;
    let mut month_days_temp = 0i64;
    while month < 13 && offset > 0 {
        if leap > 0 && month == leap + 1 && !is_leap {
            month -= 1;
            is_leap = true;
            month_days_temp = i64::from(leap_days(year));
        } else {
            month_days_temp = i64::from(month_days(year, month));
        }
        if is_leap && month == leap + 1 {
            is_leap = false;
        }
        offset -= month_days_temp;
        month += 1;
    }

    // 闰月导致下标重叠时的取反修正。
    if offset == 0 && leap > 0 && month == leap + 1 {
        if is_leap {
            is_leap = false;
        } else {
            is_leap = true;
            month -= 1;
        }
    }
    if offset < 0 {
        offset += month_days_temp;
        month -= 1;
    }

    Some(LunarDate {
        year,
        month,
        day: (offset + 1) as u32,
        is_leap_month: is_leap,
    })
}

/// 农历 → 公历。无效日期（越界 / 该年无此闰月 / 日超当月天数）返回 `None`。
pub fn lunar_to_solar(year: i32, month: u32, day: u32, is_leap_month: bool) -> Option<NaiveDate> {
    if !(1901..=2100).contains(&year) || !(1..=12).contains(&month) || !(1..=30).contains(&day) {
        return None;
    }
    let leap = leap_month(year);
    if is_leap_month && leap != month {
        return None;
    }
    let max_day = if is_leap_month {
        leap_days(year)
    } else {
        month_days(year, month)
    };
    if day > max_day {
        return None;
    }

    let mut offset = YEAR_START[(year - 1900) as usize];
    let mut seq: Vec<(u32, bool)> = Vec::with_capacity(13);
    for m in 1..=12 {
        seq.push((m, false));
        if leap == m {
            seq.push((m, true));
        }
    }
    let idx = seq
        .iter()
        .position(|(m, l)| *m == month && *l == is_leap_month)?;
    for (m, l) in &seq[..idx] {
        offset += if *l {
            i64::from(leap_days(year))
        } else {
            i64::from(month_days(year, *m))
        };
    }
    offset += i64::from(day) - 1;
    Some(*BASE_DATE + TimeDelta::days(offset))
}

// ==================== 中文标签 ====================

const MONTH_NAMES: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月",
];
const DAY_NAMES: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二",
    "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];

/// 农历月份中文标签（如「六月」/「闰六月」）。
pub fn month_label(month: u32, leap: bool) -> String {
    if !(1..=12).contains(&month) {
        return String::new();
    }
    format!(
        "{}{}",
        if leap { "闰" } else { "" },
        MONTH_NAMES[(month - 1) as usize]
    )
}

/// 农历日中文标签（如「初五」/「三十」）。
pub fn day_label(day: u32) -> &'static str {
    if !(1..=30).contains(&day) {
        return "";
    }
    DAY_NAMES[(day - 1) as usize]
}

/// 完整标签（如「八月初五」；闰月为「闰六月初五」），不含年份。
pub fn full_label(date: &LunarDate) -> String {
    format!(
        "{}{}",
        month_label(date.month, date.is_leap_month),
        day_label(date.day)
    )
}

// ==================== 节气 / 节日 ====================

/// 24 节气名（n=1 小寒 … n=24 冬至；n 对应月份 = ceil(n/2)）。
const SOLAR_TERM_NAMES: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨", "立夏", "小满", "芒种", "夏至",
    "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至",
];

/// 计算 `year` 年第 `n` 个节气（1..=24）落在当月几号；越界返回 `None`。
///
/// 压缩表每项 30 位 hex，按 6 段 5 位解析成十进制再切片，与 TS/Dart 逐字符一致。
fn term_day(year: i32, n: u32) -> Option<u32> {
    if !(1..=24).contains(&n) {
        return None;
    }
    let index = year - 1900;
    if index < 0 || index as usize >= S_TERM_INFO.len() {
        return None;
    }
    let table = S_TERM_INFO[index as usize];
    let mut parts = [0u32; 6];
    for (i, part) in parts.iter_mut().enumerate() {
        *part = u32::from_str_radix(&table[i * 5..i * 5 + 5], 16).ok()?;
    }
    // 每段十进制 6 位以内，切成 1/2/1/2 四片，拼出 24 个「日」。
    let mut days: Vec<u32> = Vec::with_capacity(24);
    for part in parts {
        let text = part.to_string();
        let padded = format!("{text:0>6}");
        days.push(padded[0..1].parse().ok()?);
        days.push(padded[1..3].parse().ok()?);
        days.push(padded[3..4].parse().ok()?);
        days.push(padded[4..6].parse().ok()?);
    }
    days.get((n - 1) as usize).copied()
}

/// 若 `date` 恰为节气日，返回节气名。
pub fn solar_term_label(date: NaiveDate) -> Option<&'static str> {
    let month = date.month();
    for n in [month * 2 - 1, month * 2] {
        if term_day(date.year(), n) == Some(date.day()) {
            return Some(SOLAR_TERM_NAMES[(n - 1) as usize]);
        }
    }
    None
}

/// 公历节日名；非节日返回 `None`。
pub fn solar_festival_label(date: NaiveDate) -> Option<&'static str> {
    Some(match (date.month(), date.day()) {
        (1, 1) => "元旦",
        (2, 14) => "情人节",
        (3, 8) => "妇女节",
        (3, 12) => "植树节",
        (4, 1) => "愚人节",
        (5, 1) => "劳动节",
        (5, 4) => "青年节",
        (6, 1) => "儿童节",
        (7, 1) => "建党节",
        (8, 1) => "建军节",
        (9, 3) => "抗战胜利",
        (9, 10) => "教师节",
        (9, 18) => "九一八",
        (9, 30) => "烈士纪念日",
        (10, 1) => "国庆节",
        (12, 13) => "国家公祭日",
        (12, 24) => "平安夜",
        (12, 25) => "圣诞节",
        _ => return None,
    })
}

/// 农历节日名；非节日返回 `None`（除夕 = 腊月最后一天）。
pub fn lunar_festival_label(lunar: &LunarDate) -> Option<&'static str> {
    let festival = match (lunar.month, lunar.day) {
        (1, 1) => Some("春节"),
        (1, 15) => Some("元宵节"),
        (2, 2) => Some("龙抬头"),
        (5, 5) => Some("端午节"),
        (7, 7) => Some("七夕节"),
        (7, 15) => Some("中元节"),
        (8, 15) => Some("中秋节"),
        (9, 9) => Some("重阳节"),
        (12, 8) => Some("腊八节"),
        _ => None,
    };
    if festival.is_some() {
        return festival;
    }
    // 除夕：腊月（非闰月）最后一天。
    if !lunar.is_leap_month && lunar.month == 12 {
        let max_day = if lunar_to_solar(lunar.year, 12, 30, false).is_some() {
            30
        } else {
            29
        };
        if lunar.day == max_day {
            return Some("除夕");
        }
    }
    None
}

/// 每日副标签（日历格下方小字）。
///
/// 优先级：公历节日 > 农历节日 > 节气 > 农历日（初一显示月名）。
pub fn day_sub_label(date: NaiveDate) -> Option<String> {
    if let Some(label) = solar_festival_label(date) {
        return Some(label.to_string());
    }
    let lunar = solar_to_lunar(date);
    if let Some(lunar) = &lunar
        && let Some(label) = lunar_festival_label(lunar)
    {
        return Some(label.to_string());
    }
    if let Some(term) = solar_term_label(date) {
        return Some(term.to_string());
    }
    let lunar = lunar?;
    if lunar.day == 1 {
        Some(month_label(lunar.month, lunar.is_leap_month))
    } else {
        Some(day_label(lunar.day).to_string())
    }
}

const GAN: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const ZHI: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];
const ZODIAC: [&str; 12] = [
    "鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪",
];

/// 公历年的农历干支生肖标签（如 2026 → 丙午马年）。
pub fn lunar_year_label(year: i32) -> String {
    let idx = year - 4;
    format!(
        "{}{}{}年",
        GAN[idx.rem_euclid(10) as usize],
        ZHI[idx.rem_euclid(12) as usize],
        ZODIAC[idx.rem_euclid(12) as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn lunar_to_solar_vectors() {
        assert_eq!(lunar_to_solar(2026, 1, 1, false), Some(date(2026, 2, 17)));
        assert_eq!(lunar_to_solar(2025, 12, 30, false), None);
        assert_eq!(lunar_to_solar(2025, 12, 29, false), Some(date(2026, 2, 16)));
        assert_eq!(lunar_to_solar(2023, 2, 15, false), Some(date(2023, 3, 6)));
        assert_eq!(lunar_to_solar(1900, 1, 1, false), None);
        assert_eq!(lunar_to_solar(2101, 1, 1, false), None);
        assert_eq!(lunar_to_solar(2026, 13, 1, false), None);
        assert_eq!(lunar_to_solar(2026, 1, 31, false), None);
    }

    #[test]
    fn solar_to_lunar_vectors() {
        assert_eq!(
            solar_to_lunar(date(2026, 2, 17)),
            Some(LunarDate {
                year: 2026,
                month: 1,
                day: 1,
                is_leap_month: false
            })
        );
        assert_eq!(
            solar_to_lunar(date(2023, 3, 22)),
            Some(LunarDate {
                year: 2023,
                month: 2,
                day: 1,
                is_leap_month: true
            })
        );
        assert_eq!(
            solar_to_lunar(date(1933, 7, 22)),
            Some(LunarDate {
                year: 1933,
                month: 5,
                day: 30,
                is_leap_month: true
            })
        );
        assert_eq!(
            solar_to_lunar(date(1933, 7, 23)),
            Some(LunarDate {
                year: 1933,
                month: 6,
                day: 1,
                is_leap_month: false
            })
        );
        assert_eq!(
            solar_to_lunar(date(1900, 1, 31)),
            Some(LunarDate {
                year: 1900,
                month: 1,
                day: 1,
                is_leap_month: false
            })
        );
    }

    #[test]
    fn lunar_solar_round_trip() {
        for i in 0..30 {
            let solar = date(2026, 1, 1) + TimeDelta::days(i * 12);
            let lunar = solar_to_lunar(solar).expect("2026 年都可换算");
            let back = lunar_to_solar(lunar.year, lunar.month, lunar.day, lunar.is_leap_month)
                .expect("农历可回推");
            assert_eq!(back, solar, "round-trip failed for {solar}");
        }
    }

    #[test]
    fn solar_term_vectors() {
        assert_eq!(solar_term_label(date(2026, 2, 4)), Some("立春"));
        assert_eq!(solar_term_label(date(2026, 2, 5)), None);
        assert_eq!(solar_term_label(date(1975, 7, 8)), Some("小暑"));
        assert_eq!(solar_term_label(date(1975, 7, 7)), None);
        assert_eq!(solar_term_label(date(2013, 2, 4)), Some("立春"));
        assert_eq!(solar_term_label(date(2100, 1, 5)), None);
        let hits = [21, 22, 23]
            .iter()
            .filter(|d| solar_term_label(date(2096, 12, **d)) == Some("冬至"))
            .count();
        assert_eq!(hits, 1);
    }

    #[test]
    fn day_sub_label_priority() {
        assert_eq!(day_sub_label(date(2026, 10, 1)).as_deref(), Some("国庆节"));
        assert_eq!(day_sub_label(date(2026, 1, 1)).as_deref(), Some("元旦"));
        assert_eq!(day_sub_label(date(2026, 2, 17)).as_deref(), Some("春节"));
        assert_eq!(day_sub_label(date(2026, 2, 4)).as_deref(), Some("立春"));
        assert_eq!(day_sub_label(date(2026, 2, 19)).as_deref(), Some("初三"));
    }

    #[test]
    fn lunar_year_labels() {
        assert_eq!(lunar_year_label(2026), "丙午马年");
        assert_eq!(lunar_year_label(2025), "乙巳蛇年");
    }
}
