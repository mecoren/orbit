//! 内存关键词倒排索引（Rune 步骤二；对齐 GPUI `search_index.rs` 槽位化压缩口径）。
//!
//! 口径：
//! - 对每条任务的 title + description 做小写化后建**字符二元组**倒排
//!   （`u64` 二元组键 → 槽位 `u32` 列表），两个字段各自成对，不跨字段拼接；
//! - 槽位是索引内部的稳定稠密编号：`slot_for_index`（快照下标 → 槽位）与
//!   `index_for_slot`（槽位 → 快照下标）双向映射；删除释放的槽位进入
//!   `free_slots` 复用。快照 `swap_remove` 搬移末行时只改映射，不重写 posting；
//! - 查询长度 ≥2 字符时取所有查询二元组里 posting 最短的一路作为候选集，
//!   再逐个用 [`crate::logic::contains_ci`] 精确校验，结果按快照下标升序
//!   返回，与全量扫描逐字等价；
//! - 查询只有 1 个字符时返回 `None`，由调用方回落全量扫描；
//! - 本地写路径按快照下标增量维护（标题/描述未变时 `replace_task` 直接跳过）；
//!   索引是派生结构，不持久化、不进同步。

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use orbit_core::models::business::TodoTaskListItem;

use crate::logic::contains_ci;

/// 已释放槽位在 `index_for_slot` 中的占位值（posting 永不引用）。
const NO_INDEX: u32 = u32::MAX;

/// 内部 u64 二元组键专用 Fx 风格哈希：10 万构建需数百万次哈希查找，
/// 标准 SipHash 的密码学混合占构建耗时约三分之一；键是受控内部 u64
/// （非对抗输入），用单次 rotate-multiply 即可，不引第三方依赖。
#[derive(Default)]
struct GramHasher(u64);

impl Hasher for GramHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write_u64(&mut self, value: u64) {
        // 二元组键是 (前字 << 32) | 后字：先折叠高低 32 位，避免桶位只依赖后字
        // 造成大量碰撞；再走 Fx 单次 rotate-multiply。
        let folded = value ^ (value >> 32);
        self.0 = (self.0.rotate_left(5) ^ folded).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }
}

type GramMap<V> = HashMap<u64, V, BuildHasherDefault<GramHasher>>;

#[derive(Debug, Default, Clone)]
pub struct TaskSearchIndex {
    /// 二元组键 → 槽位列表（槽位宽度 4B，较 task id 的 8B 减半）。
    postings: GramMap<Vec<u32>>,
    /// 快照下标 → 槽位（长度与快照任务数一致）。
    slot_for_index: Vec<u32>,
    /// 槽位 → 快照下标（已释放槽位为 [`NO_INDEX`]）。
    index_for_slot: Vec<u32>,
    /// 已释放可复用的槽位。
    free_slots: Vec<u32>,
}

fn char_bigrams_into(text: &str, lower: &mut Vec<char>, out: &mut Vec<u64>) {
    lower.clear();
    lower.extend(text.chars().flat_map(char::to_lowercase));
    for pair in lower.windows(2) {
        out.push((u64::from(pair[0]) << 32) | u64::from(pair[1]));
    }
}

/// 单条任务的全部去重二元组（标题与描述分别成对，不跨字段）。
/// 临时缓冲由调用方复用，构建 10 万条任务时不再逐条分配。
fn task_grams_into(task: &TodoTaskListItem, lower: &mut Vec<char>, grams: &mut Vec<u64>) {
    grams.clear();
    char_bigrams_into(&task.title, lower, grams);
    if let Some(description) = task.description.as_deref() {
        char_bigrams_into(description, lower, grams);
    }
    grams.sort_unstable();
    grams.dedup();
}

/// 文本字段（标题 + 可选描述）的去重二元组；供增量替换按旧文本回摘 posting。
fn text_grams_into(
    title: &str,
    description: Option<&str>,
    lower: &mut Vec<char>,
    grams: &mut Vec<u64>,
) {
    grams.clear();
    char_bigrams_into(title, lower, grams);
    if let Some(description) = description {
        char_bigrams_into(description, lower, grams);
    }
    grams.sort_unstable();
    grams.dedup();
}

impl TaskSearchIndex {
    /// 由任务切片全量构建索引（首次关键词搜索时按需懒构建）。
    pub fn build(tasks: &[TodoTaskListItem]) -> Self {
        let mut postings: GramMap<Vec<u32>> = GramMap::default();
        postings.reserve(tasks.len().min(1024));
        let mut slot_for_index = Vec::with_capacity(tasks.len());
        let mut index_for_slot = Vec::with_capacity(tasks.len());
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        for (snapshot_index, task) in tasks.iter().enumerate() {
            let slot = snapshot_index as u32;
            slot_for_index.push(slot);
            index_for_slot.push(slot);
            task_grams_into(task, &mut lower, &mut grams);
            for &gram in &grams {
                postings.entry(gram).or_default().push(slot);
            }
        }
        // 精确容量口径（与 approx_bytes 同口径），去掉倍增预留的尾空。
        for posting in postings.values_mut() {
            posting.shrink_to_fit();
        }
        Self {
            postings,
            slot_for_index,
            index_for_slot,
            free_slots: Vec::new(),
        }
    }

    fn add_grams(&mut self, grams: &[u64], slot: u32) {
        for &gram in grams {
            self.postings.entry(gram).or_default().push(slot);
        }
    }

    fn strip_grams(&mut self, grams: &[u64], slot: u32) {
        for &gram in grams {
            if let Some(posting) = self.postings.get_mut(&gram) {
                posting.retain(|candidate| *candidate != slot);
                if posting.is_empty() {
                    self.postings.remove(&gram);
                }
            }
        }
    }

    fn add_task(&mut self, task: &TodoTaskListItem, slot: u32) {
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        task_grams_into(task, &mut lower, &mut grams);
        self.add_grams(&grams, slot);
    }

    fn strip_task(&mut self, task: &TodoTaskListItem, slot: u32) {
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        task_grams_into(task, &mut lower, &mut grams);
        self.strip_grams(&grams, slot);
    }

    /// 本地新增一条任务（快照尾部追加，快照下标 = 当前任务数）。
    pub fn insert_task(&mut self, task: &TodoTaskListItem) {
        let snapshot_index = self.slot_for_index.len() as u32;
        let slot = if let Some(slot) = self.free_slots.pop() {
            self.index_for_slot[slot as usize] = snapshot_index;
            slot
        } else {
            let slot = self.index_for_slot.len() as u32;
            self.index_for_slot.push(snapshot_index);
            slot
        };
        self.slot_for_index.push(slot);
        self.add_task(task, slot);
    }

    /// 本地删除一条任务（按旧任务文本回摘 posting）。
    ///
    /// `snapshot_index` 处被摘除，原末行按 `swap_remove` 语义搬到该下标：
    /// 末行槽位保持不变，只更新双向映射；被删槽位入空闲表复用。
    pub fn remove_task(&mut self, task: &TodoTaskListItem, snapshot_index: usize) {
        let Some(&slot) = self.slot_for_index.get(snapshot_index) else {
            return;
        };
        let last_index = self.slot_for_index.len() - 1;
        self.strip_task(task, slot);
        self.index_for_slot[slot as usize] = NO_INDEX;
        self.free_slots.push(slot);
        if snapshot_index != last_index {
            let moved_slot = self.slot_for_index[last_index];
            self.slot_for_index[snapshot_index] = moved_slot;
            self.index_for_slot[moved_slot as usize] = snapshot_index as u32;
        }
        self.slot_for_index.pop();
    }

    /// 本地替换一条任务（快照下标不搬移）；标题与描述都没变时零开销跳过。
    pub fn replace_task(
        &mut self,
        old: &TodoTaskListItem,
        new: &TodoTaskListItem,
        snapshot_index: usize,
    ) {
        if old.title == new.title && old.description == new.description {
            return;
        }
        let Some(&slot) = self.slot_for_index.get(snapshot_index) else {
            return;
        };
        self.strip_task(old, slot);
        self.add_task(new, slot);
    }

    /// 以旧文本字段 + 新任务替换（本地 patch 只保留旧行字段切片时使用，免整行 clone）。
    pub fn replace_task_texts(
        &mut self,
        old_title: &str,
        old_description: Option<&str>,
        new: &TodoTaskListItem,
        snapshot_index: usize,
    ) {
        if old_title == new.title && old_description == new.description.as_deref() {
            return;
        }
        let Some(&slot) = self.slot_for_index.get(snapshot_index) else {
            return;
        };
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        text_grams_into(old_title, old_description, &mut lower, &mut grams);
        self.strip_grams(&grams, slot);
        task_grams_into(new, &mut lower, &mut grams);
        self.add_grams(&grams, slot);
    }

    /// 候选槽位切片：查询 ≥2 字符时返回最稀有二元组的 posting；
    /// 任一查询二元组不存在时返回空切片；1 字符查询返回 `None`（回落全量扫描）。
    pub fn candidates(&self, query: &str) -> Option<&[u32]> {
        let chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        if chars.len() < 2 {
            return None;
        }
        let mut rarest: Option<&Vec<u32>> = None;
        for pair in chars.windows(2) {
            let key = (u64::from(pair[0]) << 32) | u64::from(pair[1]);
            let Some(posting) = self.postings.get(&key) else {
                return Some(&[]);
            };
            if rarest.is_none_or(|best| posting.len() < best.len()) {
                rarest = Some(posting);
            }
        }
        rarest.map(Vec::as_slice)
    }

    /// 按查询返回精确命中的快照任务下标（升序；`None` = 交由调用方全量扫描）。
    ///
    /// candidates 只做候选裁剪（槽位），经 `index_for_slot` 直接映射到快照下标，
    /// 最终用 `contains_ci` 在原文上逐条校验，保证 Unicode 大小写/多字符映射/
    /// 中文边界语义与全量扫描完全一致。
    pub fn matching_indices(&self, tasks: &[TodoTaskListItem], query: &str) -> Option<Vec<usize>> {
        let candidates = self.candidates(query)?;
        let needle = query.to_lowercase();
        let mut matches = Vec::new();
        for &slot in candidates {
            let Some(&snapshot_index) = self.index_for_slot.get(slot as usize) else {
                continue;
            };
            if snapshot_index == NO_INDEX {
                continue;
            }
            let index = snapshot_index as usize;
            let Some(task) = tasks.get(index) else {
                continue;
            };
            if contains_ci(&task.title, &needle)
                || task
                    .description
                    .as_deref()
                    .is_some_and(|description| contains_ci(description, &needle))
            {
                matches.push(index);
            }
        }
        matches.sort_unstable();
        Some(matches)
    }

    /// 索引常驻内存的近似字节数（记分板上限观测用）。
    pub fn approx_bytes(&self) -> usize {
        let map_entry = std::mem::size_of::<u64>()
            + std::mem::size_of::<Vec<u32>>()
            + std::mem::size_of::<usize>();
        self.postings.len() * map_entry
            + self
                .postings
                .values()
                .map(|posting| posting.capacity() * std::mem::size_of::<u32>())
                .sum::<usize>()
            + self.slot_for_index.capacity() * std::mem::size_of::<u32>()
            + self.index_for_slot.capacity() * std::mem::size_of::<u32>()
            + self.free_slots.capacity() * std::mem::size_of::<u32>()
    }

    pub fn gram_count(&self) -> usize {
        self.postings.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, title: &str, description: Option<&str>) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: title.to_string(),
            description: description.map(str::to_string),
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    /// 全量语义：索引命中与 title/description 全量扫描逐项等价（含 Unicode/大小写/跨字段）。
    #[test]
    fn matching_indices_match_full_scan_semantics() {
        let tasks = vec![
            task(1, "Write Release Notes", Some("标记 QP000123 说明")),
            task(2, "Review PR", Some("release notes draft")),
            task(3, "中文标题：发布说明", Some("关键词 中文 搜索")),
            task(4, "ÄÖÜ Straße", Some("CAFÉ résumé")),
            task(5, "Short", None),
        ];
        let index = TaskSearchIndex::build(&tasks);
        for query in [
            "release",
            "RELEASE",
            "qp000123",
            "中文",
            "搜索",
            "straße",
            "STRASSE",
            "café",
            "cafe",
            "s",
            "A",
            "不存在的词",
            "PR",
        ] {
            let needle = query.to_lowercase();
            let mut expected: Vec<usize> = tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    crate::logic::contains_ci(&t.title, &needle)
                        || t.description
                            .as_deref()
                            .is_some_and(|d| crate::logic::contains_ci(d, &needle))
                })
                .map(|(i, _)| i)
                .collect();
            expected.sort_unstable();
            match index.matching_indices(&tasks, query) {
                Some(actual) => assert_eq!(actual, expected, "query={query}"),
                None => assert!(query.chars().count() < 2, "query={query} 1 字符才回落"),
            }
        }
    }

    /// 增量维护：替换/删除(swap_remove 搬末行)/新增后查询与重建索引等价。
    #[test]
    fn incremental_maintenance_matches_rebuild() {
        let mut tasks = vec![
            task(1, "Alpha 关键词", None),
            task(2, "Beta release", Some("notes")),
            task(3, "Gamma", Some("关键词 描述")),
            task(4, "Delta", None),
        ];
        let mut index = TaskSearchIndex::build(&tasks);
        // 替换标题/描述
        let old = tasks[1].clone();
        tasks[1].title = "Beta 关键词".to_string();
        tasks[1].description = None;
        index.replace_task(&old, &tasks[1], 1);
        // 删除 index 1（swap_remove 把末行搬到 1）
        let removed = tasks.swap_remove(1);
        index.remove_task(&removed, 1);
        // 尾部新增
        tasks.push(task(5, "Epsilon 关键词", Some("新增描述")));
        index.insert_task(tasks.last().expect("new task"));

        let rebuilt = TaskSearchIndex::build(&tasks);
        for query in ["关键词", "新增", "release", "beta", "gamma", "delta"] {
            assert_eq!(
                index.matching_indices(&tasks, query),
                rebuilt.matching_indices(&tasks, query),
                "query={query}"
            );
        }
    }
}
