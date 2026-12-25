//! 内存关键词倒排索引（R67 运行时 B）。
//!
//! 口径：
//! - 对每条任务的 title + description 做小写化后建**字符二元组**倒排
//!   （`u64` 二元组键 → task id 列表），两个字段各自成对，不跨字段拼接；
//! - 查询长度 ≥2 字符时取所有查询二元组里 posting 最短的一路作为候选集，
//!   再逐个用既有 [`crate::logic::contains_ci`] 精确校验，结果与全量扫描逐字等价；
//! - 查询只有 1 个字符时返回 `None`，由调用方回落全量扫描；
//! - 本地写路径按 task id 增量维护（标题/描述未变时 `replace_task` 直接跳过）；
//!   索引是派生结构，不持久化、不进同步。

use std::collections::HashMap;

use orbit_core::models::business::TodoTaskListItem;

use crate::logic::contains_ci;

#[derive(Debug, Default, Clone)]
pub struct TaskSearchIndex {
    postings: HashMap<u64, Vec<i64>>,
}

fn char_bigrams(text: &str, out: &mut Vec<u64>) {
    let lower: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    for pair in lower.windows(2) {
        out.push((u64::from(pair[0]) << 32) | u64::from(pair[1]));
    }
}

/// 单条任务的全部去重二元组（标题与描述分别成对，不跨字段）。
fn task_grams(task: &TodoTaskListItem) -> Vec<u64> {
    let mut grams = Vec::new();
    char_bigrams(&task.title, &mut grams);
    if let Some(description) = task.description.as_deref() {
        char_bigrams(description, &mut grams);
    }
    grams.sort_unstable();
    grams.dedup();
    grams
}

impl TaskSearchIndex {
    /// 由任务切片全量构建索引（装载快照时在后台预热阶段调用）。
    pub fn build(tasks: &[TodoTaskListItem]) -> Self {
        let mut index = Self::default();
        for task in tasks {
            index.add(task);
        }
        for posting in index.postings.values_mut() {
            posting.shrink_to_fit();
        }
        index
    }

    fn add(&mut self, task: &TodoTaskListItem) {
        for gram in task_grams(task) {
            self.postings.entry(gram).or_default().push(task.id);
        }
    }

    /// 本地新增一条任务。
    pub fn insert_task(&mut self, task: &TodoTaskListItem) {
        self.add(task);
    }

    /// 本地删除一条任务（按旧任务文本回摘 posting）。
    pub fn remove_task(&mut self, task: &TodoTaskListItem) {
        for gram in task_grams(task) {
            if let Some(posting) = self.postings.get_mut(&gram) {
                posting.retain(|id| *id != task.id);
                if posting.is_empty() {
                    self.postings.remove(&gram);
                }
            }
        }
    }

    /// 本地替换一条任务；标题与描述都没变时零开销跳过。
    pub fn replace_task(&mut self, old: &TodoTaskListItem, new: &TodoTaskListItem) {
        if old.title == new.title && old.description == new.description {
            return;
        }
        self.remove_task(old);
        self.add(new);
    }

    /// 候选 task id 切片：查询 ≥2 字符时返回最稀有二元组的 posting；
    /// 任一查询二元组不存在时返回空切片；1 字符查询返回 `None`（回落全量扫描）。
    pub fn candidates(&self, query: &str) -> Option<&[i64]> {
        let chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        if chars.len() < 2 {
            return None;
        }
        let mut rarest: Option<&Vec<i64>> = None;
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

    /// 按查询返回精确命中的快照任务下标（`None` = 交由调用方全量扫描）。
    ///
    /// candidates 只做候选裁剪，最终用 `contains_ci` 在原文上逐条校验，
    /// 保证 Unicode 大小写/多字符映射/中文边界语义与全量扫描完全一致。
    pub fn matching_indices(
        &self,
        tasks: &[TodoTaskListItem],
        task_by_id: &HashMap<i64, usize>,
        query: &str,
    ) -> Option<Vec<usize>> {
        let candidates = self.candidates(query)?;
        let needle = query.to_lowercase();
        let mut matches = Vec::new();
        for id in candidates {
            let Some(&index) = task_by_id.get(id) else {
                continue;
            };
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
        Some(matches)
    }

    /// 索引常驻内存的近似字节数（记分板上限观测用）。
    pub fn approx_bytes(&self) -> usize {
        let map_entry = std::mem::size_of::<u64>()
            + std::mem::size_of::<Vec<i64>>()
            + std::mem::size_of::<usize>();
        self.postings.len() * map_entry
            + self
                .postings
                .values()
                .map(|posting| posting.capacity() * std::mem::size_of::<i64>())
                .sum::<usize>()
    }

    pub fn gram_count(&self) -> usize {
        self.postings.len()
    }
}
