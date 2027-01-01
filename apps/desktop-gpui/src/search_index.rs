//! 内存关键词倒排索引（R67 运行时 B；R68 槽位化压缩；R72 拼音通道；R87 单字符一元组）。
//!
//! 口径：
//! - 对每条任务的 title + description 做小写化后建**字符二元组**倒排
//!   （`u64` 二元组键 → 槽位 `u32` 列表），两个字段各自成对，不跨字段拼接；
//! - 标题额外建**拼音二元组**（全拼 + 首字母，ASCII 小写，与 core
//!   `pinyin_index_text` 同源）；中文二元组键 ≥0x80、拼音/ASCII 键 <0x80，
//!   两者共用同一 posting 表且键空间天然不重叠；
//! - 同一批文本另建**单字符一元组**倒排（键 = [`UNIGRAM_TAG`] | char，与二元组
//!   键空间互不重叠），1 字符查询不再回落全表扫描——旧实现走 `keyword_matches`
//!   对 ASCII 单字查询会逐任务重算 `pinyin_index_text`，10 万条时是一次可见卡顿；
//! - 槽位是索引内部的稳定稠密编号：`slot_for_index`（快照下标 → 槽位）与
//!   `index_for_slot`（槽位 → 快照下标）双向映射；删除释放的槽位进入
//!   `free_slots` 复用。快照 `swap_remove` 搬移末行时只改映射，不重写 posting；
//! - 查询取所有查询 gram 里 posting 最短的一路作为候选集（≥2 字符取二元组、
//!   1 字符取一元组），再逐个用 [`crate::logic::keyword_matches`] 精确校验
//!   （标题/描述子串 + 纯 ASCII 字母查询的标题拼音全拼/首字母），结果按快照
//!   下标升序返回，与全量扫描逐字等价；空查询返回 `None`；
//! - 本地写路径按快照下标增量维护（标题/描述未变时 `replace_task` 直接跳过）；
//!   索引是派生结构，不持久化、不进同步。

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use orbit_core::models::business::TodoTaskListItem;

use crate::logic::keyword_matches;

/// 已释放槽位在 `index_for_slot` 中的占位值（posting 永不引用）。
const NO_INDEX: u32 = u32::MAX;

/// 内部 u64 二元组键专用 Fx 风格哈希：100k 构建需 2.4M 次哈希查找，
/// 标准 SipHash 的密码学混合占构建耗时约三分之一；键是受控内部 u64
/// （非对抗输入），用单次 rotate-multiply 即可，不引第三方依赖。
///
/// R80：同一轻量哈希复用到快照 `task_by_id` 下标表（i64 键走 `write_i64` 快路径），
/// 热路径按 id 取任务不再承受 SipHash；两类键均为受控内部 id，非对抗输入。
#[derive(Default)]
pub struct GramHasher(u64);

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

    fn write_i64(&mut self, value: i64) {
        self.write_u64(value as u64);
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }
}

type GramMap<V> = HashMap<u64, V, BuildHasherDefault<GramHasher>>;

/// 单字符一元组键标签位（R87）：二元组键 `(c1 << 32) | c2` 的两个 char 都 < 0x110000，
/// 最高位恒为 0；一元组键打上该位即可与二元组共用同一 `grams` 缓冲而键空间不重叠。
const UNIGRAM_TAG: u64 = 1 << 63;

#[derive(Debug, Default, Clone)]
pub struct TaskSearchIndex {
    /// 二元组键 → 槽位列表（槽位宽度 4B，较 task id 的 8B 减半）。
    postings: GramMap<Vec<u32>>,
    /// 单字符键（`UNIGRAM_TAG | char`）→ 槽位列表（R87：1 字符查询不再回落全表扫描）。
    unigrams: GramMap<Vec<u32>>,
    /// 快照下标 → 槽位（长度与快照任务数一致）。
    slot_for_index: Vec<u32>,
    /// 槽位 → 快照下标（已释放槽位为 [`NO_INDEX`]）。
    index_for_slot: Vec<u32>,
    /// 已释放可复用的槽位。
    free_slots: Vec<u32>,
}

/// 小写化后把字符一元组（`UNIGRAM_TAG | char`）与相邻二元组一并压入 `out`。
fn lower_grams_into(text: &str, lower: &mut Vec<char>, out: &mut Vec<u64>) {
    lower.clear();
    lower.extend(text.chars().flat_map(char::to_lowercase));
    for &ch in lower.iter() {
        out.push(UNIGRAM_TAG | u64::from(ch));
    }
    for pair in lower.windows(2) {
        out.push((u64::from(pair[0]) << 32) | u64::from(pair[1]));
    }
}

/// 标题拼音 gram（全拼 + 首字母，ASCII 小写；非汉字原样保留）。
/// 与字符 gram 共用 posting 表：中文二元组键 ≥0x80、拼音键 <0x80 互不重叠。
fn pinyin_grams_into(title: &str, lower: &mut Vec<char>, out: &mut Vec<u64>) {
    let (full, initials) = orbit_core::db::search_pinyin::pinyin_index_text(title);
    for text in [full, initials] {
        lower_grams_into(&text, lower, out);
    }
}

/// 单条任务的全部去重 gram（标题/描述分别成元组 + 标题拼音通道；含单字符一元组）。
/// 临时缓冲由调用方复用，构建 10 万条任务时不再逐条分配。
fn task_grams_into(task: &TodoTaskListItem, lower: &mut Vec<char>, grams: &mut Vec<u64>) {
    grams.clear();
    lower_grams_into(&task.title, lower, grams);
    if let Some(description) = task.description.as_deref() {
        lower_grams_into(description, lower, grams);
    }
    pinyin_grams_into(&task.title, lower, grams);
    grams.sort_unstable();
    grams.dedup();
}

impl TaskSearchIndex {
    /// 由任务切片全量构建索引（装载快照时在后台预热阶段调用）。
    pub fn build(tasks: &[TodoTaskListItem]) -> Self {
        let mut postings: GramMap<Vec<u32>> = GramMap::default();
        let mut unigrams: GramMap<Vec<u32>> = GramMap::default();
        postings.reserve(tasks.len().min(1024));
        unigrams.reserve(tasks.len().min(256));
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
                if gram & UNIGRAM_TAG != 0 {
                    unigrams.entry(gram).or_default().push(slot);
                } else {
                    postings.entry(gram).or_default().push(slot);
                }
            }
        }
        // 精确容量口径（与 approx_bytes 同口径），去掉倍增预留的尾空。
        for posting in postings.values_mut() {
            posting.shrink_to_fit();
        }
        for posting in unigrams.values_mut() {
            posting.shrink_to_fit();
        }
        Self {
            postings,
            unigrams,
            slot_for_index,
            index_for_slot,
            free_slots: Vec::new(),
        }
    }

    fn add(&mut self, task: &TodoTaskListItem, slot: u32) {
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        task_grams_into(task, &mut lower, &mut grams);
        for gram in grams {
            let map = if gram & UNIGRAM_TAG != 0 {
                &mut self.unigrams
            } else {
                &mut self.postings
            };
            map.entry(gram).or_default().push(slot);
        }
    }

    fn strip(&mut self, task: &TodoTaskListItem, slot: u32) {
        let mut lower = Vec::new();
        let mut grams = Vec::new();
        task_grams_into(task, &mut lower, &mut grams);
        for gram in grams {
            let map = if gram & UNIGRAM_TAG != 0 {
                &mut self.unigrams
            } else {
                &mut self.postings
            };
            if let Some(posting) = map.get_mut(&gram) {
                posting.retain(|candidate| *candidate != slot);
                if posting.is_empty() {
                    map.remove(&gram);
                }
            }
        }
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
        self.add(task, slot);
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
        self.strip(task, slot);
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
        self.strip(old, slot);
        self.add(new, slot);
    }

    /// 候选槽位切片：查询 ≥2 字符时返回最稀有二元组的 posting、1 字符时返回
    /// 该字符的一元组 posting；任一路不存在时返回空切片；空查询返回 `None`。
    pub fn candidates(&self, query: &str) -> Option<&[u32]> {
        let chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        if chars.is_empty() {
            return None;
        }
        if chars.len() == 1 {
            // R87：单字符走一元组 posting，不再回落全表扫描（旧路径对 ASCII 单字
            // 查询会逐任务 `pinyin_index_text`，10 万条规模是一次可见卡顿）。
            let key = UNIGRAM_TAG | u64::from(chars[0]);
            return Some(self.unigrams.get(&key).map_or(&[][..], Vec::as_slice));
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
    /// 最终用 [`keyword_matches`] 在原文上逐条校验（含标题拼音全拼/首字母），
    /// 保证 Unicode 大小写/多字符映射/中文边界/拼音语义与全量扫描完全一致。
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
            if keyword_matches(task, &needle) {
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
        let postings_bytes = self.postings.len() * map_entry
            + self
                .postings
                .values()
                .map(|posting| posting.capacity() * std::mem::size_of::<u32>())
                .sum::<usize>();
        let unigram_bytes = self.unigrams.len() * map_entry
            + self
                .unigrams
                .values()
                .map(|posting| posting.capacity() * std::mem::size_of::<u32>())
                .sum::<usize>();
        postings_bytes
            + unigram_bytes
            + self.slot_for_index.capacity() * std::mem::size_of::<u32>()
            + self.index_for_slot.capacity() * std::mem::size_of::<u32>()
            + self.free_slots.capacity() * std::mem::size_of::<u32>()
    }

    pub fn gram_count(&self) -> usize {
        self.postings.len()
    }

    /// 单字符一元组键数（R87 索引覆盖观测用）。
    pub fn unigram_count(&self) -> usize {
        self.unigrams.len()
    }
}
