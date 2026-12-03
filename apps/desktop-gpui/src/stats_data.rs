//! 统计页纯函数：完成热力图铺格 / 色阶 / 月份标签（React `heatmap.ts` 的 Rust 移植）。
//!
//! 布局口径与 wait-home 活动热力图一致：
//! - 网格从窗口首日按其实际星期几起铺（不做周一对齐补格）；
//! - 行 = 周一(1)..周日(7)，列 = 周，首列前置行自然留空；
//! - 月份标签取该月第一个日期所在列，最小 4 列距防重叠；
//! - 色阶锚定 `max >= 4`：1→1 档、2→2 档、3→3 档、≥4 按 25/50/75% 比例分档
//!   （GitHub 语义：少量记录映射浅色档，避免「仅 1~2 条却最深色」）。

#![allow(dead_code)]
use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};

/// 热力图窗口（本地日期）：当前年 = 滚动 365 天；历史年 = 完整年。
pub fn heatmap_date_range(year: i64, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    if year == i64::from(today.year()) {
        (today - Duration::days(364), today)
    } else {
        (
            NaiveDate::from_ymd_opt(year as i32, 1, 1).expect("valid year"),
            NaiveDate::from_ymd_opt(year as i32, 12, 31).expect("valid year"),
        )
    }
}

/// count → 色阶档（0 = 空；1-4 = 强调色 alpha 22/45/68/90%）。
pub fn heat_level(value: i64, max_value: i64) -> u8 {
    if value <= 0 || max_value <= 0 {
        return 0;
    }
    let effective_max = max_value.max(4) as f64;
    let ratio = value as f64 / effective_max;
    if ratio <= 0.25 {
        1
    } else if ratio <= 0.5 {
        2
    } else if ratio <= 0.75 {
        3
    } else {
        4
    }
}

/// 单格布局。
#[derive(Debug, Clone, PartialEq)]
pub struct HeatmapCellLayout {
    /// 本地日期 `YYYY-MM-DD`
    pub day: String,
    /// 当日完成数
    pub value: i64,
    /// 色阶档（0 = 空，1-4 = 填充）
    pub level: u8,
    /// 列索引（自 1 开始）
    pub col: usize,
    /// 行索引（自 1 开始；周一=1，周日=7）
    pub row: usize,
}

/// 月份标签。
#[derive(Debug, Clone, PartialEq)]
pub struct HeatmapMonthLabel {
    pub col: usize,
    pub text: String,
}

/// 铺格结果。
#[derive(Debug, Clone, PartialEq)]
pub struct HeatmapLayout {
    pub cells: Vec<HeatmapCellLayout>,
    pub month_labels: Vec<HeatmapMonthLabel>,
    pub total_columns: usize,
    pub total: i64,
}

/// 月份标签最小列间距（防 10 月/11 月文字重叠）。
pub const MIN_MONTH_LABEL_GAP_COLS: usize = 4;

/// 铺格：窗口首日 → 末日逐日推进，行到周日换新列。
pub fn layout_heatmap(
    start: NaiveDate,
    end: NaiveDate,
    counts: &HashMap<String, i64>,
) -> HeatmapLayout {
    let from_row = start.weekday().number_from_monday() as usize;
    let mut cells: Vec<HeatmapCellLayout> = Vec::new();
    let mut raw_labels: Vec<HeatmapMonthLabel> = Vec::new();
    let mut last_month: Option<u32> = None;
    let mut col = 1usize;
    let mut row = from_row;
    let mut total = 0i64;

    let mut cursor = start;
    while cursor <= end {
        let key = format_day_key(cursor);
        let value = counts.get(&key).copied().unwrap_or(0);
        total += value;

        if last_month != Some(cursor.month()) {
            raw_labels.push(HeatmapMonthLabel {
                col,
                text: format!("{}月", cursor.month()),
            });
            last_month = Some(cursor.month());
        }

        cells.push(HeatmapCellLayout {
            day: key,
            value,
            level: 0,
            col,
            row,
        });

        if row == 7 {
            row = 1;
            col += 1;
        } else {
            row += 1;
        }
        cursor += Duration::days(1);

        // 安全边界：一年最多 371 格。
        if cells.len() > 400 {
            break;
        }
    }

    let mut month_labels: Vec<HeatmapMonthLabel> = Vec::new();
    let mut last_kept_col = 0usize;
    for label in raw_labels {
        if month_labels.is_empty()
            || label.col.saturating_sub(last_kept_col) >= MIN_MONTH_LABEL_GAP_COLS
        {
            month_labels.push(label.clone());
            last_kept_col = label.col;
        }
    }

    let max_value = counts.values().copied().max().unwrap_or(0);
    for cell in &mut cells {
        cell.level = heat_level(cell.value, max_value);
    }

    // 用末日实际所在列，而不是循环结束后的游标：末日恰为周日时会先 ++col
    // 再退出，多算一列（2023 全年会报 54 列），年份间格宽随之差 1px。
    let total_columns = cells.last().map(|cell| cell.col).unwrap_or(1);

    HeatmapLayout {
        cells,
        month_labels,
        total_columns,
        total,
    }
}

/// 本地日期键 `YYYY-MM-DD`。
pub fn format_day_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// 条形分布的双段宽度比例（完成段 / 未完成段），按同卡最大值归一；总数为 0 时两段皆 0。
pub fn dist_bar_segments(done: i64, pending: i64, max: i64) -> (f64, f64) {
    if max <= 0 {
        return (0.0, 0.0);
    }
    let done_pct = (done as f64 / max as f64 * 100.0).clamp(0.0, 100.0);
    let pending_pct = (pending as f64 / max as f64 * 100.0).clamp(0.0, 100.0);
    (done_pct, pending_pct)
}

/// 完成率（0-100），总数为 0 时返回 0。
pub fn done_percent(done: i64, total: i64) -> f64 {
    if total <= 0 {
        return 0.0;
    }
    (done as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// 固定「今天」= 2026-09-10（周四）。
    fn now() -> NaiveDate {
        date(2026, 9, 10)
    }

    #[test]
    fn current_year_is_rolling_365_days() {
        let (from, to) = heatmap_date_range(2026, now());
        assert_eq!(from, date(2025, 9, 11));
        assert_eq!(to, now());
    }

    #[test]
    fn historical_year_is_full_calendar_year() {
        let (from, to) = heatmap_date_range(2025, now());
        assert_eq!(from, date(2025, 1, 1));
        assert_eq!(to, date(2025, 12, 31));
    }

    #[test]
    fn heat_level_anchors_at_four() {
        assert_eq!(heat_level(0, 10), 0);
        assert_eq!(heat_level(1, 2), 1);
        assert_eq!(heat_level(2, 2), 2);
        assert_eq!(heat_level(1, 4), 1);
        assert_eq!(heat_level(2, 4), 2);
        assert_eq!(heat_level(3, 4), 3);
        assert_eq!(heat_level(4, 4), 4);
        assert_eq!(heat_level(2, 8), 1);
        assert_eq!(heat_level(3, 8), 2);
        assert_eq!(heat_level(5, 8), 3);
        assert_eq!(heat_level(7, 8), 4);
    }

    #[test]
    fn lays_out_current_year_starting_on_its_weekday() {
        let counts = HashMap::new();
        let layout = layout_heatmap(date(2025, 9, 11), now(), &counts);
        assert_eq!(layout.cells.len(), 365);
        assert_eq!(layout.cells[0].day, "2025-09-11");
        assert_eq!(layout.cells[0].row, 4); // 周四
        assert_eq!(layout.cells[0].col, 1);
        assert_eq!(layout.cells[3].row, 7);
        assert_eq!(layout.cells[3].col, 1);
        assert_eq!(layout.cells[4].row, 1);
        assert_eq!(layout.cells[4].col, 2);
        assert_eq!(layout.cells[364].col, layout.total_columns);
    }

    #[test]
    fn historical_year_layout() {
        let counts = HashMap::new();
        let layout = layout_heatmap(date(2025, 1, 1), date(2025, 12, 31), &counts);
        assert_eq!(layout.cells.len(), 365);
        assert_eq!(layout.cells[0].day, "2025-01-01");
        assert_eq!(layout.cells[0].row, 3); // 周三
    }

    #[test]
    fn sunday_last_day_does_not_overcount_columns() {
        let counts = HashMap::new();
        let layout = layout_heatmap(date(2023, 1, 1), date(2023, 12, 31), &counts);
        assert_eq!(layout.cells.len(), 365);
        assert_eq!(layout.cells[0].day, "2023-01-01");
        assert_eq!(layout.cells[0].row, 7);
        assert_eq!(layout.cells[0].col, 1);
        assert_eq!(layout.cells[364].day, "2023-12-31");
        assert_eq!(layout.cells[364].col, 53);
        assert_eq!(layout.total_columns, 53);
    }

    #[test]
    fn leap_year_sunday_start_uses_54_columns() {
        let counts = HashMap::new();
        let layout = layout_heatmap(date(2012, 1, 1), date(2012, 12, 31), &counts);
        assert_eq!(layout.cells.len(), 366);
        assert_eq!(layout.total_columns, 54);
    }

    #[test]
    fn month_labels_respect_min_gap_and_total_counts() {
        let mut counts = HashMap::new();
        counts.insert("2025-09-11".to_owned(), 3i64);
        counts.insert("2026-09-10".to_owned(), 1i64);
        let layout = layout_heatmap(date(2025, 9, 11), now(), &counts);
        assert_eq!(layout.total, 4);
        assert!(!layout.month_labels.is_empty());
        for pair in layout.month_labels.windows(2) {
            assert!(pair[1].col - pair[0].col >= MIN_MONTH_LABEL_GAP_COLS);
        }
        assert_eq!(layout.cells[0].level, 3); // 3/4 → 3 档
        assert_eq!(layout.cells[364].level, 1); // 1/4 → 1 档
    }

    #[test]
    fn dist_and_percent_helpers() {
        assert_eq!(dist_bar_segments(2, 6, 10), (20.0, 60.0));
        assert_eq!(dist_bar_segments(0, 0, 0), (0.0, 0.0));
        assert_eq!(done_percent(1, 4), 25.0);
        assert_eq!(done_percent(0, 0), 0.0);
    }
}
