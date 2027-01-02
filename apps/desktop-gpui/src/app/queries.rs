//! 只读派生：行投影/统计/侧栏计数/回顾与 FLIP 位置快照。
//!
//! 拆自 `app.rs`（R5）：仅移动实现，不改逻辑。

use super::*;

/// 任务标签展示摘要：固定两槽（最多前 2 枚）+ 已解析总数；零堆分配。
#[derive(Default)]
pub(super) struct TaskLabelSummary {
    labels: [Option<(SharedString, Hsla)>; 2],
    shown: usize,
    pub total: usize,
}

impl TaskLabelSummary {
    pub fn is_empty(&self) -> bool {
        self.shown == 0
    }
    pub fn iter(&self) -> impl Iterator<Item = &(SharedString, Hsla)> {
        self.labels[..self.shown].iter().flatten()
    }
}

impl OrbitApp {
    /// `SystemTime` 直读（与 `date_utils::now_ms` 同源，免本地时区换算）。
    pub(super) fn now_ms(&self) -> i64 {
        crate::date_utils::now_ms()
    }
    /// 项目名用 SharedString 共享：行渲染热路径按 id 取用时只增引用计数，不再每帧克隆字符串。
    pub(super) fn project_map(&self) -> HashMap<i64, (SharedString, Hsla)> {
        let mut map = HashMap::new();
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                map.insert(
                    project.id,
                    (
                        SharedString::from(project.title.clone()),
                        project_color(&project.hex_color),
                    ),
                );
            }
        }
        map
    }
    /// 项目映射的共享副本：按 snapshot_rev 缓存，任务行/日历行按 id O(1) 取。
    pub(super) fn project_map_shared(&self) -> std::rc::Rc<HashMap<i64, (SharedString, Hsla)>> {
        let cached = self
            .project_map_cache
            .borrow()
            .as_ref()
            .filter(|(rev, _)| *rev == self.snapshot_rev)
            .map(|(_, map)| map.clone());
        if let Some(map) = cached {
            return map;
        }
        let map = std::rc::Rc::new(self.project_map());
        *self.project_map_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map
    }
    /// 标签 id →（标题, 染色）共享映射（snapshot_rev 键；行渲染 O(1)）。
    pub(super) fn label_map_shared(&self) -> std::rc::Rc<HashMap<i64, (SharedString, Hsla)>> {
        let cached = self
            .label_map_cache
            .borrow()
            .as_ref()
            .filter(|(rev, _)| *rev == self.snapshot_rev)
            .map(|(_, map)| map.clone());
        if let Some(map) = cached {
            return map;
        }
        let map: std::rc::Rc<HashMap<i64, (SharedString, Hsla)>> = std::rc::Rc::new(
            self.snapshot
                .as_ref()
                .map(|snapshot| {
                    snapshot
                        .labels
                        .iter()
                        .map(|label| {
                            (
                                label.id,
                                (
                                    SharedString::from(label.title.clone()),
                                    project_color(&label.hex_color),
                                ),
                            )
                        })
                        .collect::<HashMap<_, _>>()
                })
                .unwrap_or_default(),
        );
        *self.label_map_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map
    }
    /// 任务标签展示视图：固定两槽收集前 2 枚（`SharedString` 仅增引用计数），
    /// 同时返回已解析标签总数供「+N」使用；行渲染热路径不再每帧分配 Vec。
    pub(super) fn task_labels_shared(&self, task_id: i64) -> TaskLabelSummary {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return TaskLabelSummary::default();
        };
        let Some(ids) = snapshot.task_label_index.get(&task_id) else {
            return TaskLabelSummary::default();
        };
        let label_map = self.label_map_shared();
        let mut summary = TaskLabelSummary::default();
        for label_id in ids {
            if let Some(label) = label_map.get(label_id) {
                if summary.total < 2 {
                    summary.labels[summary.total] = Some(label.clone());
                }
                summary.total += 1;
            }
        }
        summary.shown = summary.total.min(2);
        summary
    }
    pub(super) fn selection_label(&self) -> String {
        if let Some((_, name, _)) = &self.active_filter {
            return name.clone();
        }
        match self.selection {
            Selection::QuickView(view) => view.label().to_string(),
            // R82：项目头名/色走快照项目下标表 O(1)，不再每帧线性扫 projects。
            Selection::Project(id) => self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.project(id))
                .map(|project| project.title.clone())
                .unwrap_or_else(|| "项目".into()),
            Selection::Ungrouped => "未分组".into(),
        }
    }
    pub(super) fn selection_color(&self) -> Hsla {
        if self.active_filter.is_some() {
            return Hsla::from(rgb(crate::theme::todo_accent_hex()));
        }
        match self.selection {
            Selection::QuickView(view) => Hsla::from(rgb(view.color())),
            Selection::Project(id) => self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.project(id))
                .map(|project| project_color(&project.hex_color))
                .unwrap_or_else(|| Hsla::from(rgb(crate::theme::todo_accent_hex()))),
            Selection::Ungrouped => Palette::of(false).muted,
        }
    }
    /// 侧栏八宫格计数。
    ///
    /// 六档直接取 core 的 overview 总数（`COUNT(*)`，与载入行数无关）；
    /// 「我的一天」「计划内」没有对应的 overview 查询，按已载入行数统计
    /// （50k 装载上限内准确，超出时低估——接入窗口化查询时一并下推）。
    pub(super) fn quick_counts(&self) -> [i64; 8] {
        let Some(snapshot) = &self.snapshot else {
            return [0; 8];
        };
        let today_zero = date_utils::start_of_day(self.now_ms());
        if let Some((rev, day, counts)) = *self.quick_counts_cache.borrow()
            && rev == self.snapshot_rev
            && day == today_zero
        {
            return counts;
        }
        let (my_day, planned) = snapshot.quick_view_special_counts(today_zero);
        let mut counts = [0i64; 8];
        for (index, view) in QuickView::ALL.iter().enumerate() {
            counts[index] = match view {
                QuickView::All => snapshot.all,
                QuickView::Undone => snapshot.undone,
                QuickView::Done => snapshot.done,
                QuickView::Today => snapshot.today,
                QuickView::Week => snapshot.week,
                QuickView::Favorite => snapshot.favorite,
                QuickView::MyDay => my_day,
                QuickView::Planned => planned,
            };
        }
        *self.quick_counts_cache.borrow_mut() = Some((self.snapshot_rev, today_zero, counts));
        counts
    }
    /// 项目视图作用域：自身 + 全部后代项目 id（Tauri `projectIdsWithDescendants`）。
    pub(super) fn project_scope_ids(&self, root: i64) -> std::rc::Rc<HashSet<i64>> {
        if let Some((rev, map)) = self.project_scope_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && let Some(scope) = map.get(&root)
        {
            return scope.clone();
        }
        // 全量作用域一次建好（snapshot_rev 键）：children 邻接表 + 每个根一次 DFS，
        // 取代旧实现「每行各建一次 uuid 映射 + 迭代闭包」的 O(P²)。
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(HashSet::from([root]));
        };
        let uuid_by_id: HashMap<&str, i64> = snapshot
            .projects
            .iter()
            .map(|project| (project.uuid.as_str(), project.id))
            .collect();
        let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
        for project in &snapshot.projects {
            if let Some(parent) =
                crate::project_tree::normalize_parent_uuid(project.parent_uuid.as_deref())
                && let Some(parent_id) = uuid_by_id.get(parent.as_str())
            {
                children.entry(*parent_id).or_default().push(project.id);
            }
        }
        let mut map: HashMap<i64, std::rc::Rc<HashSet<i64>>> =
            HashMap::with_capacity(snapshot.projects.len());
        for project in &snapshot.projects {
            let mut ids: HashSet<i64> = HashSet::new();
            let mut stack = vec![project.id];
            while let Some(id) = stack.pop() {
                if !ids.insert(id) {
                    continue;
                }
                if let Some(next) = children.get(&id) {
                    stack.extend(next.iter().copied());
                }
            }
            map.insert(project.id, std::rc::Rc::new(ids));
        }
        let map = std::rc::Rc::new(map);
        *self.project_scope_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map.get(&root)
            .cloned()
            .unwrap_or_else(|| std::rc::Rc::new(HashSet::from([root])))
    }
    /// 项目作用域（自身 + 后代）任务快照下标候选（升序；按 snapshot_rev 按根懒算缓存）。
    ///
    /// 项目视图从项目反查索引直接取候选集，投影不再全表扫 `project_id`；
    /// 作用域口径与 [`Self::project_scope_ids`] 一致（含后代项目）。
    pub(super) fn project_scope_candidates(&self, root: i64) -> std::rc::Rc<Vec<usize>> {
        {
            let cache = self.project_candidates_cache.borrow();
            if let Some((rev, map)) = cache.as_ref()
                && *rev == self.snapshot_rev
                && let Some(indices) = map.get(&root)
            {
                return indices.clone();
            }
        }
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(Vec::new());
        };
        let scope = self.project_scope_ids(root);
        let mut indices: Vec<usize> = Vec::new();
        for project_id in scope.iter() {
            indices.extend_from_slice(snapshot.project_task_indices(*project_id));
        }
        indices.sort_unstable();
        let indices = std::rc::Rc::new(indices);
        let mut slot = self.project_candidates_cache.borrow_mut();
        if slot
            .as_ref()
            .is_none_or(|(rev, _)| *rev != self.snapshot_rev)
        {
            *slot = Some((self.snapshot_rev, std::rc::Rc::new(HashMap::new())));
        }
        if let Some((_, map)) = slot.as_mut() {
            std::rc::Rc::make_mut(map).insert(root, indices.clone());
        }
        indices
    }
    /// 项目行计数：快照期一次算好「根 → 含全部后代 undone」，行内 O(1)。
    pub(super) fn project_undone_total(&self, root: i64) -> i64 {
        let Some(snapshot) = &self.snapshot else {
            return 0;
        };
        let cached = {
            let cache = self.project_undone_totals.borrow();
            cache
                .as_ref()
                .filter(|(rev, _)| *rev == self.snapshot_rev)
                .map(|(_, map)| map.clone())
        };
        if let Some(map) = cached {
            return map.get(&root).copied().unwrap_or(0);
        }
        let mut totals = HashMap::with_capacity(snapshot.projects.len());
        for project in &snapshot.projects {
            let total = self
                .project_scope_ids(project.id)
                .iter()
                .filter_map(|id| snapshot.project_undone.get(id))
                .sum::<i64>();
            totals.insert(project.id, total);
        }
        let totals = std::rc::Rc::new(totals);
        *self.project_undone_totals.borrow_mut() = Some((self.snapshot_rev, totals.clone()));
        totals.get(&root).copied().unwrap_or(0)
    }
    /// 时间轴按天分组（键 = 可见任务 Rc 身份 + 范围首日 + 天数）。
    ///
    /// 分组内已按 `block.start_ms` 排序，渲染期逐日直接借用，不再 clone 整表。
    pub(super) fn timeline_by_day(
        &self,
        indices: &std::rc::Rc<Vec<usize>>,
        range_anchor: i64,
        day_count: i64,
    ) -> std::rc::Rc<HashMap<i64, Vec<(usize, logic::TaskTimeBlock)>>> {
        if let Some((cached_indices, cached_anchor, cached_days, map)) =
            self.timeline_cache.borrow().as_ref()
            && std::rc::Rc::ptr_eq(cached_indices, indices)
            && *cached_anchor == range_anchor
            && *cached_days == day_count
        {
            return map.clone();
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return std::rc::Rc::new(HashMap::new());
        };
        let mut map: HashMap<i64, Vec<(usize, logic::TaskTimeBlock)>> = HashMap::new();
        for &task_index in indices.iter() {
            let Some(task) = snapshot.tasks.get(task_index) else {
                continue;
            };
            let Some(block) = logic::task_time_block(task) else {
                continue;
            };
            let Some(index) = logic::block_day_index(&block, range_anchor, day_count) else {
                continue;
            };
            map.entry(range_anchor + index * DAY_MS)
                .or_default()
                .push((task_index, block));
        }
        for blocks in map.values_mut() {
            blocks.sort_by_key(|(_, block)| block.start_ms);
        }
        let map = std::rc::Rc::new(map);
        *self.timeline_cache.borrow_mut() =
            Some((indices.clone(), range_anchor, day_count, map.clone()));
        map
    }
    /// 行缓存相关偏好子集（见 [`RowsCache::rows_key`]）。
    pub(super) fn rows_cache_key(&self) -> (bool, SortKey, SortDir, ViewMode) {
        (
            self.prefs.hide_done,
            self.prefs.sort_key,
            self.prefs.effective_sort_dir(),
            self.prefs.view_mode,
        )
    }
    pub(super) fn visible_rows(&self) -> std::rc::Rc<Vec<ListRow>> {
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(Vec::new());
        };
        let now_ms = self.now_ms();
        let today_zero = date_utils::start_of_day(now_ms);
        // P15：仅在跨过下一条截止时使派生列表失效，不再按分钟桶每分钟重算。
        if let Some(next) = self.next_overdue_ms.get()
            && now_ms >= next
        {
            self.next_overdue_ms
                .set(snapshot.next_overdue_boundary_after(now_ms));
            self.overdue_gen.set(self.overdue_gen.get().wrapping_add(1));
        }
        let overdue_gen = self.overdue_gen.get();
        let active_key = self
            .active_filter
            .as_ref()
            .map(|(id, _, conditions)| (*id, conditions.clone()));
        let mut cache = self.rows_cache.borrow_mut();
        if let Some(cached) = cache.as_ref()
            && cached.snapshot_rev == self.snapshot_rev
            && cached.selection == self.selection
            && cached.rows_key == self.rows_cache_key()
            && cached.keyword == self.keyword
            && cached.collapsed == self.collapsed
            && cached.today_zero == today_zero
            && cached.overdue_gen == overdue_gen
            && cached.active_filter.as_ref().map(|(id, _)| *id)
                == active_key.as_ref().map(|(id, _)| *id)
            && cached
                .active_filter
                .as_ref()
                .map(|(_, conditions)| std::rc::Rc::as_ptr(conditions))
                == active_key
                    .as_ref()
                    .map(|(_, conditions)| std::rc::Rc::as_ptr(conditions))
            && cached.status_filter == self.status_filter
            && cached.priority_filter == self.priority_filter
            && cached.label_filter == self.label_filter
            && cached.logbook_range == self.logbook_range
            && cached.logbook_project == self.logbook_project
        {
            return cached.rows.clone();
        }
        // 自动 FLIP：排序/筛选/关键词变化导致行集合重排时，用旧行位置与新位置
        // 差启动 220ms 归位（超 2000 行的列表跳过，避免为动画付出 O(N) 快照成本）。
        let flip_before = if self.prefs.view_mode == ViewMode::List
            && self.pending_flip.is_none()
            && !theme::reduced_motion()
        {
            cache.as_ref().and_then(|cached| {
                (cached.snapshot_rev == self.snapshot_rev
                    && cached.selection == self.selection
                    && cached.rows.len() <= 2000)
                    .then(|| (cached.rows.clone(), cached.sizes.clone()))
            })
        } else {
            None
        };
        // P13：保存筛选器 → 工具栏筛选 → 项目作用域合成单次过滤，
        // 最坏情况只克隆一份任务表（旧实现每级各克隆一次，50k 下 4 份）。
        // 工具栏状态/优先级/标签筛选只在快捷视图（含保存筛选器视图）生效；
        // 项目与未分组视图沿用无工具栏语义（Tauri task-filters 等价不变量）。
        let toolbar_applies = matches!(self.selection, Selection::QuickView(_));
        let has_toolbar_filters = toolbar_applies
            && (self.status_filter != 0
                || self.priority_filter.is_some()
                || self.label_filter.is_some());
        let project_scope = match self.selection {
            Selection::Project(root) => Some(self.project_scope_ids(root)),
            _ => None,
        };
        // 项目/未分组视图从项目反查索引取候选集（含后代项目合并升序），
        // 投影只扫本项目任务，不再全表逐任务判 project_id。
        let project_candidates = match self.selection {
            Selection::Project(root) => Some(self.project_scope_candidates(root)),
            _ => None,
        };
        let project_candidate_slice: Option<&[usize]> = match self.selection {
            Selection::Project(_) => project_candidates.as_deref().map(Vec::as_slice),
            Selection::Ungrouped => Some(snapshot.ungrouped_task_indices()),
            Selection::QuickView(_) => None,
        };
        let empty_labels: Vec<i64> = Vec::new();
        let conditions = self
            .active_filter
            .as_ref()
            .map(|(_, _, conditions)| conditions);
        let logbook_active = self.selection.quick_view() == Some(QuickView::Done)
            && (self.logbook_range != logic::LogbookRange::All
                || self.logbook_project != logic::LogbookProject::All);
        let logbook_range = self.logbook_range;
        let logbook_project = self.logbook_project;
        let needs_prefilter = conditions.is_some()
            || has_toolbar_filters
            || project_scope.is_some()
            || logbook_active;
        // N3：保存筛选/工具栏筛选/项目作用域谓词下推，和可见性/关键词合成一趟扫描。
        let prefilter = needs_prefilter.then_some(|task: &TodoTaskListItem| -> bool {
            if let Some(conditions) = conditions
                && !logic::matches_saved_filter(
                    task,
                    conditions,
                    today_zero,
                    snapshot
                        .task_label_index
                        .get(&task.id)
                        .map(Vec::as_slice)
                        .unwrap_or(empty_labels.as_slice()),
                    snapshot.reminder_task_ids.contains(&task.id),
                    snapshot.attachment_task_ids.contains(&task.id),
                    snapshot.open_subtask_task_ids.contains(&task.id),
                )
            {
                return false;
            }
            if has_toolbar_filters {
                let status_ok = logic::status_filter_matches(task, self.status_filter);
                let priority_ok = self
                    .priority_filter
                    .is_none_or(|priority| task.priority == priority);
                let label_ok = self.label_filter.is_none_or(|label_id| {
                    snapshot
                        .task_label_index
                        .get(&task.id)
                        .is_some_and(|ids| ids.contains(&label_id))
                });
                if !(status_ok && priority_ok && label_ok) {
                    return false;
                }
            }
            if let Some(scope) = &project_scope
                && !task
                    .project_id
                    .is_some_and(|project_id| scope.contains(&project_id))
            {
                return false;
            }
            !logbook_active
                || logic::matches_logbook(task, logbook_range, logbook_project, today_zero)
        });
        let rows_selection = match self.selection {
            Selection::Project(_) => Selection::QuickView(QuickView::All),
            selection => selection,
        };
        // Tauri isDoneOnly：工具栏只勾「已完成」时，hide_done 不得把结果全剔空。
        let mut effective_prefs = self.prefs.clone();
        if self.status_filter == status_bit(2) {
            effective_prefs.hide_done = false;
        }
        // R87：关键词非空即走倒排索引（≥2 字符走二元组、1 字符走一元组）；
        // 旧实现要求 ≥2 字符才用索引，单字关键词回落全表扫描，ASCII 单字还会逐任务
        // 重算拼音（`keyword_matches` → `title_pinyin_matches`），10 万条时明显卡顿。
        let search = (!self.keyword.trim().is_empty()).then(|| snapshot.search_index());
        // 标签筛选与项目/未分组视图候选集（互斥场景各自生效；同时存在时取较短一路，
        // 另一维由 prefilter/可见性判定收口，语义与原全量扫描逐项等价）。
        let label_candidates = if has_toolbar_filters {
            self.label_filter
                .map(|label_id| snapshot.label_task_indices(label_id))
        } else {
            None
        };
        // R89：Logbook 过滤下标走单槽缓存（同快照代次/日界/范围/项目 O(1) 复用），
        // 作为候选集交给投影，避免关键词/折叠/工具栏筛选变化时重扫全表。
        let logbook_candidates = if logbook_active {
            Some(self.logbook_filter_cache.borrow_mut().get(
                self.snapshot_rev,
                &snapshot.tasks,
                today_zero,
                logbook_range,
                logbook_project,
            ))
        } else {
            None
        };
        let logbook_slice: Option<&[usize]> = logbook_candidates.as_deref().map(Vec::as_slice);
        let mut extra_candidates: Option<&[usize]> = None;
        for candidates in [label_candidates, project_candidate_slice, logbook_slice]
            .into_iter()
            .flatten()
        {
            if extra_candidates.is_none_or(|current| candidates.len() < current.len()) {
                extra_candidates = Some(candidates);
            }
        }
        let projection = logic::build_list_projection_indexed(
            &snapshot.tasks,
            search.as_deref(),
            extra_candidates,
            rows_selection,
            &effective_prefs,
            &self.keyword,
            &self.collapsed,
            prefilter
                .as_ref()
                .map(|accept| accept as &dyn Fn(&TodoTaskListItem) -> bool),
        );
        let rows = std::rc::Rc::new(projection.rows);
        // P5：行只存快照下标，任务数据只在快照里存一份；全部视图按需借用同一份
        // 可见下标与快照任务切片，不再 clone 整表。
        let logbook_summary = if self.selection.quick_view() == Some(QuickView::Done) {
            logic::summarize_logbook(&snapshot.tasks, &projection.indices)
        } else {
            logic::LogbookSummary::default()
        };
        let indices = std::rc::Rc::new(projection.indices);
        // 普通列表（非 Logbook）的双行留白行用 list_row_height；表格视图与
        // Logbook 账本仍走 row_height（几何探针 row=32 基线不变）。
        let spacious_list = self.prefs.view_mode == ViewMode::List
            && self.selection.quick_view() != Some(QuickView::Done);
        let task_row_height = if spacious_list {
            theme::list_row_height()
        } else {
            theme::row_height()
        };
        // 计数 / 行尺寸 / 内容总高合并为一趟遍历（旧实现 3 趟全量扫行）。
        let mut task_count = 0i64;
        let mut done_count = 0i64;
        let mut sizes: Vec<Size<Pixels>> = Vec::with_capacity(rows.len());
        let mut content_height = 0f32;
        for row in rows.iter() {
            let height = match row {
                ListRow::Header(_) => theme::group_header_height(),
                ListRow::DoneDay(_) => theme::logbook_day_height(),
                ListRow::Task(index) => {
                    task_count += 1;
                    if snapshot
                        .tasks
                        .get(*index)
                        .is_some_and(|task| task.done != 0)
                    {
                        done_count += 1;
                    }
                    task_row_height
                }
            };
            sizes.push(size(px(1280.), px(height)));
            content_height += height;
        }
        let sizes: std::rc::Rc<Vec<Size<Pixels>>> = std::rc::Rc::new(sizes);
        if let Some((old_rows, old_sizes)) = flip_before
            && rows.len() <= 2000
            && let Some(snapshot) = self.snapshot.as_ref()
        {
            let old_positions = row_positions(&old_rows, old_sizes.as_slice(), &snapshot.tasks);
            let new_positions = row_positions(&rows, sizes.as_slice(), &snapshot.tasks);
            let now = std::time::Instant::now();
            let mut moved = false;
            for (id, old_y) in old_positions {
                let Some(new_y) = new_positions.get(&id) else {
                    continue;
                };
                let delta = new_y - old_y;
                if delta.abs() > 0.5 {
                    self.flip.moved(&id.to_string(), delta, now);
                    moved = true;
                }
            }
            if moved {
                self.flip_generation
                    .set(self.flip_generation.get().wrapping_add(1));
            }
        }
        *cache = Some(RowsCache {
            snapshot_rev: self.snapshot_rev,
            selection: self.selection,
            logbook_range: self.logbook_range,
            logbook_project: self.logbook_project,
            rows_key: self.rows_cache_key(),
            keyword: self.keyword.clone(),
            collapsed: self.collapsed.clone(),
            today_zero,
            overdue_gen,
            active_filter: active_key,
            status_filter: self.status_filter,
            priority_filter: self.priority_filter,
            label_filter: self.label_filter,
            sizes,
            content_height,
            indices,
            task_count,
            done_count,
            logbook_summary,
            nav: std::cell::RefCell::new(None),
            rows: rows.clone(),
        });
        rows
    }
    /// 释放所有持有任务 Vec 的派生缓存（快照重载 / 行 patch 前调用）。
    pub(super) fn release_task_view_caches(&mut self) {
        *self.timeline_cache.borrow_mut() = None;
        *self.agenda_cache.borrow_mut() = None;
        *self.calendar_index.borrow_mut() = None;
        *self.calendar_panel_cache.borrow_mut() = None;
        *self.kanban_cache.borrow_mut() = None;
        *self.matrix_cache.borrow_mut() = None;
        *self.selection_pruned_for.borrow_mut() = None;
        self.table_indices = None;
    }

    /// 写路径本地变更后的统一收口：推进快照代次、同步逾期边界、失效派生缓存并刷新视图。
    /// 不走后台整快照 reload（`load_snapshot`），把写后刷新从 O(N) 查询/解码降为本地 O(1)。
    pub(super) fn after_local_snapshot_change(&mut self, cx: &mut Context<Self>) {
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        if let Some(snapshot) = &self.snapshot {
            self.next_overdue_ms.set(snapshot.next_overdue_ms);
        }
        self.absorb_local_changes(self.snapshot_rev, cx);
        *self.rows_cache.borrow_mut() = None;
        self.release_task_view_caches();
        self.sync_views(cx);
        cx.notify();
    }

    /// 消费快照本地变更日志：摘要缓存/快捷计数/统计页聚合按差量续期，
    /// 不再因一次本地写重扫全表或重新执行 DB 聚合。
    pub(super) fn absorb_local_changes(&mut self, new_rev: u64, cx: &mut Context<Self>) {
        let now = self.now_ms();
        let ctx = logic::SummaryDeltaContext::new(now);
        let today_zero = ctx.today_zero;
        let (changes, stats_changes, counts, project_rows, next_overdue) = {
            let Some(snapshot) = self.snapshot.as_mut() else {
                return;
            };
            let changes = snapshot.take_local_changes();
            let stats_changes = stats_changes_for(snapshot, &changes, now);
            let project_rows = summary_project_rows(snapshot);
            let counts = (
                snapshot.all,
                snapshot.undone,
                snapshot.done,
                snapshot.today,
                snapshot.week,
                snapshot.favorite,
                snapshot.projects.len() as i64,
            );
            (
                changes,
                stats_changes,
                counts,
                project_rows,
                snapshot.next_overdue_ms,
            )
        };

        if self.stats_until.get().is_some_and(|until| now >= until) {
            *self.stats_cache.borrow_mut() = None;
        }
        {
            let cached = self
                .stats_cache
                .borrow()
                .as_ref()
                .map(|(_, day, data)| (*day, data.clone()));
            if let Some((day, data)) = cached {
                if day != today_zero {
                    *self.stats_cache.borrow_mut() = None;
                } else {
                    let mut next = data.as_ref().clone();
                    for change in &changes {
                        if let Some(old) = &change.old {
                            let delta = logic::summary_task_delta_for(old, &ctx);
                            apply_summary_delta(&mut next, &delta, -1);
                        }
                        if let Some(new) = &change.new {
                            let delta = logic::summary_task_delta_for(new, &ctx);
                            apply_summary_delta(&mut next, &delta, 1);
                        }
                    }
                    next.total = counts.0;
                    next.undone = counts.1;
                    next.done = counts.2;
                    next.today = counts.3;
                    next.week = counts.4;
                    next.favorite = counts.5;
                    next.projects = counts.6;
                    next.project_rows = project_rows;
                    *self.stats_cache.borrow_mut() =
                        Some((new_rev, today_zero, std::rc::Rc::new(next)));
                }
            }
        }
        {
            let cached = *self.quick_counts_cache.borrow();
            if let Some((_, day, mut counts_cached)) = cached {
                if day != today_zero {
                    *self.quick_counts_cache.borrow_mut() = None;
                } else {
                    for change in &changes {
                        if let Some(old) = &change.old {
                            let (my_day, planned) = logic::quick_view_task_delta(old, today_zero);
                            counts_cached[0] -= my_day;
                            counts_cached[5] -= planned;
                        }
                        if let Some(new) = &change.new {
                            let (my_day, planned) = logic::quick_view_task_delta(new, today_zero);
                            counts_cached[0] += my_day;
                            counts_cached[5] += planned;
                        }
                    }
                    for (index, view) in QuickView::ALL.iter().enumerate() {
                        match view {
                            QuickView::MyDay | QuickView::Planned => {}
                            QuickView::All => counts_cached[index] = counts.0,
                            QuickView::Undone => counts_cached[index] = counts.1,
                            QuickView::Done => counts_cached[index] = counts.2,
                            QuickView::Today => counts_cached[index] = counts.3,
                            QuickView::Week => counts_cached[index] = counts.4,
                            QuickView::Favorite => counts_cached[index] = counts.5,
                        }
                    }
                    *self.quick_counts_cache.borrow_mut() =
                        Some((new_rev, today_zero, counts_cached));
                }
            }
        }
        self.stats_until.set(next_overdue);

        let cache_ok = self.stats_view.update(cx, |page, cx| {
            page.apply_local_changes(new_rev, &stats_changes, cx)
        });
        if self.page == Page::Stats && self.stats_loaded {
            if !cache_ok && let Some(pool) = self.db.clone() {
                self.stats_view
                    .update(cx, |page, cx| page.refresh(pool, cx));
            }
            self.push_stats_summary(cx);
        }
    }

    /// 项目元数据/列表变化后失效统计派生缓存（项目名/颜色/项目数会改变聚合行）。
    pub(super) fn invalidate_stats_derived(&mut self, cx: &mut Context<Self>) {
        *self.stats_cache.borrow_mut() = None;
        self.stats_view
            .update(cx, |page, cx| page.invalidate_cache(cx));
        self.stats_loaded = false;
    }

    /// 把当前摘要注入统计页（不触发 DB 聚合；聚合由缓存/增量负责）。
    pub(super) fn push_stats_summary(&mut self, cx: &mut Context<Self>) {
        let stats = self.stats();
        let summary = SummaryStats {
            today: stats.today,
            done_today: stats
                .daily_done
                .last()
                .map(|(_, count)| *count)
                .unwrap_or(0),
            overdue: stats.overdue,
            total: stats.total,
            undone: stats.undone,
            projects: stats.projects,
            done: stats.done,
            week: stats.week,
            favorite: stats.favorite,
            daily_created: stats.daily_created.clone(),
            daily_done: stats.daily_done.clone(),
        };
        self.stats_view
            .update(cx, |page, cx| page.set_summary(summary, cx));
    }

    /// Logbook 筛选是否激活（项目/时间范围任一非 All）。
    pub(super) fn logbook_filters_active(&self) -> bool {
        self.logbook_range != logic::LogbookRange::All
            || self.logbook_project != logic::LogbookProject::All
    }

    pub(super) fn set_logbook_range(&mut self, range: logic::LogbookRange, cx: &mut Context<Self>) {
        if self.logbook_range != range {
            self.logbook_range = range;
            *self.rows_cache.borrow_mut() = None;
            self.sync_views(cx);
            cx.notify();
        }
    }

    pub(super) fn set_logbook_project(
        &mut self,
        project: logic::LogbookProject,
        cx: &mut Context<Self>,
    ) {
        if self.logbook_project != project {
            self.logbook_project = project;
            *self.rows_cache.borrow_mut() = None;
            self.sync_views(cx);
            cx.notify();
        }
    }

    pub(super) fn clear_logbook_filters(&mut self, cx: &mut Context<Self>) {
        if self.logbook_filters_active() {
            self.logbook_range = logic::LogbookRange::All;
            self.logbook_project = logic::LogbookProject::All;
            *self.rows_cache.borrow_mut() = None;
            self.sync_views(cx);
            cx.notify();
        }
    }

    /// 当前 Logbook 过滤结果摘要（可见下标口径；随行缓存一次计算，O(1) 读取）。
    pub(super) fn logbook_summary(&self) -> logic::LogbookSummary {
        let _ = self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.logbook_summary)
            .unwrap_or_default()
    }

    /// 快速添加/复制路径的本地插入（不重拉整快照）。
    pub(super) fn apply_local_task_created(
        &mut self,
        task: TodoTaskListItem,
        label_ids: &[i64],
        reminder: Option<(i64, i64)>,
        cx: &mut Context<Self>,
    ) {
        let now = self.now_ms();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        snapshot.insert_task_local(task, label_ids, reminder, now);
        self.after_local_snapshot_change(cx);
    }

    /// 单/批量删除的本地摘除（保持顺序与其余下标一致）。
    pub(super) fn apply_local_task_deleted(&mut self, ids: &[i64], cx: &mut Context<Self>) {
        let now = self.now_ms();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        let mut changed = false;
        for id in ids {
            if snapshot.remove_task_local(*id, now).is_some() {
                changed = true;
            }
        }
        if !changed {
            return;
        }
        self.selected_ids.retain(|id| !ids.contains(id));
        if self.cursor.is_some_and(|id| ids.contains(&id)) {
            self.cursor = None;
        }
        if self.selected_task.is_some_and(|id| ids.contains(&id)) {
            self.dismiss_details(cx);
        }
        self.after_local_snapshot_change(cx);
    }

    /// 标签挂/卸的本地投影更新。
    pub(super) fn apply_local_label_change(
        &mut self,
        task_id: i64,
        label_id: i64,
        linked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        if linked {
            snapshot.detach_label_local(task_id, label_id);
        } else {
            snapshot.attach_label_local(task_id, label_id);
        }
        self.after_local_snapshot_change(cx);
    }

    /// 批量标签挂/卸的本地投影更新（一次收口，不逐任务清缓存）。
    pub(super) fn apply_local_batch_labels(
        &mut self,
        changes: &[(i64, i64, bool)],
        cx: &mut Context<Self>,
    ) {
        if changes.is_empty() {
            return;
        }
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        for (task_id, label_id, linked) in changes {
            if *linked {
                snapshot.attach_label_local(*task_id, *label_id);
            } else {
                snapshot.detach_label_local(*task_id, *label_id);
            }
        }
        self.after_local_snapshot_change(cx);
    }

    /// 完成/批量完成（含重复任务派生下一期）的本地补丁：完成行、旧提醒、
    /// 新实例及其提醒/子任务标记一次收敛，不整快照 reload。
    pub(super) fn apply_local_completed_tasks(
        &mut self,
        completed: &[service::CompletedTaskLocal],
        cx: &mut Context<Self>,
    ) {
        if completed.is_empty() {
            return;
        }
        let now = self.now_ms();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        for item in completed {
            snapshot.apply_completed_local(item, now);
        }
        self.after_local_snapshot_change(cx);
    }

    /// 复制任务的本地插入（子任务克隆全为未完成，用于存在性筛选标记）。
    pub(super) fn apply_local_task_duplicated(
        &mut self,
        task: orbit_core::models::business::TodoTask,
        has_open_subtasks: bool,
        cx: &mut Context<Self>,
    ) {
        let now = self.now_ms();
        let task_id = task.id;
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        snapshot.insert_task_local(service::task_list_item(&task), &[], None, now);
        if has_open_subtasks {
            snapshot.mark_open_subtasks_local(task_id);
        }
        self.after_local_snapshot_change(cx);
    }

    /// 批量复制的本地插入（一次收口）。
    pub(super) fn apply_local_tasks_duplicated(
        &mut self,
        copies: Vec<(orbit_core::models::business::TodoTask, bool)>,
        cx: &mut Context<Self>,
    ) {
        if copies.is_empty() {
            return;
        }
        let now = self.now_ms();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        for (task, has_open_subtasks) in copies {
            let task_id = task.id;
            snapshot.insert_task_local(service::task_list_item(&task), &[], None, now);
            if has_open_subtasks {
                snapshot.mark_open_subtasks_local(task_id);
            }
        }
        self.after_local_snapshot_change(cx);
    }

    /// 项目编辑/归档/恢复的本地替换（按真值排序规则插回活跃/归档列表）。
    pub(super) fn apply_local_project_updated(
        &mut self,
        project: orbit_core::models::business::TodoProject,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        snapshot.update_project_local(project);
        self.invalidate_stats_derived(cx);
        self.after_local_snapshot_change(cx);
        if self.page == Page::Stats {
            self.ensure_stats(cx);
        }
    }

    /// 新增提醒的本地投影更新。
    pub(super) fn apply_local_reminder_added(
        &mut self,
        task_id: i64,
        reminder_id: i64,
        remind_at: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        snapshot.add_reminder_local(task_id, reminder_id, remind_at);
        self.after_local_snapshot_change(cx);
    }

    /// 新建项目的本地树尾插入。
    pub(super) fn apply_local_project_created(
        &mut self,
        project: orbit_core::models::business::TodoProject,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        snapshot.insert_project_local(project);
        self.invalidate_stats_derived(cx);
        self.after_local_snapshot_change(cx);
        if self.page == Page::Stats {
            self.ensure_stats(cx);
        }
    }

    /// 乐观字段写的行缓存原地 patch（N2）。
    pub(super) fn patch_rows_content(&mut self, ids: &[i64], cx: &mut Context<Self>) {
        // 字段 patch 不换可见下标：表格行内 patch 后 sync_views 只同步选中态。
        // 视图缓存只存下标、渲染直接读快照，内容变化无需清空分桶/日历缓存。
        if let Some(cached) = self.rows_cache.borrow_mut().as_mut() {
            cached.snapshot_rev = self.snapshot_rev;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let mut changed: HashMap<i64, &TodoTaskListItem> = HashMap::new();
        for id in ids {
            if let Some(index) = snapshot.task_by_id.get(id).copied()
                && let Some(task) = snapshot.tasks.get(index)
            {
                changed.insert(*id, task);
            }
        }
        if changed.is_empty() {
            return;
        }
        if self.prefs.view_mode == ViewMode::Table
            && let Some(view) = self.table_view.clone()
        {
            let rows: Vec<TodoTaskListItem> =
                changed.values().map(|task| (*task).clone()).collect();
            // 表格行是独立字段快照：按 id patch 命中行，顺序/尺寸不动。
            view.update(cx, |view, cx| {
                view.patch_rows(
                    &rows,
                    &snapshot.projects,
                    &snapshot.labels,
                    &snapshot.task_label_index,
                    &snapshot.task_reminders,
                    cx,
                );
            });
        }
    }
    /// 行缓存里的 (任务数, 已完成数)；未命中时先构建缓存。
    pub(super) fn visible_row_counts(&self) -> (i64, i64) {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return (cache.task_count, cache.done_count);
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| (cache.task_count, cache.done_count))
            .unwrap_or_default()
    }
    /// 复用行缓存里的行高数组（不在每帧重算 14k Size）。
    pub(super) fn visible_row_sizes(&self) -> std::rc::Rc<Vec<Size<Pixels>>> {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return cache.sizes.clone();
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.sizes.clone())
            .unwrap_or_default()
    }
    /// 列表内容总高（滚动条 content 口径；随行缓存一次求得，不再每帧求和）。
    pub(super) fn visible_content_height(&self) -> f32 {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return cache.content_height;
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.content_height)
            .unwrap_or(0.)
    }
    /// 导航索引（id → 任务序号 / 行号；随行缓存构建一次）。
    pub(super) fn nav_index(&self) -> std::rc::Rc<NavIndex> {
        let _ = self.visible_rows();
        let empty = || {
            std::rc::Rc::new(NavIndex {
                ids: Vec::new(),
                order: std::collections::HashMap::new(),
                row: std::collections::HashMap::new(),
            })
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return empty();
        };
        let cache = self.rows_cache.borrow();
        let Some(cache) = cache.as_ref() else {
            return empty();
        };
        if let Some(nav) = cache.nav.borrow().as_ref().cloned() {
            return nav;
        }
        let mut ids = Vec::new();
        let mut order = std::collections::HashMap::new();
        let mut row = std::collections::HashMap::new();
        for (index, item) in cache.rows.iter().enumerate() {
            if let ListRow::Task(task_index) = item
                && let Some(task) = snapshot.tasks.get(*task_index)
            {
                order.insert(task.id, ids.len());
                row.insert(task.id, index);
                ids.push(task.id);
            }
        }
        let nav = std::rc::Rc::new(NavIndex { ids, order, row });
        *cache.nav.borrow_mut() = Some(nav.clone());
        nav
    }
    /// 可见任务的快照下标（有序；全部视图共享同一份下标，任务本体零 clone）。
    pub(super) fn visible_indices_shared(&self) -> std::rc::Rc<Vec<usize>> {
        if self.rows_cache.borrow().is_none() {
            self.visible_rows();
        }
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.indices.clone())
            .unwrap_or_else(|| std::rc::Rc::new(Vec::new()))
    }
    /// 快照任务切片（空快照定长回落，供视图按可见下标借用）。
    pub(super) fn snapshot_tasks(&self) -> &[TodoTaskListItem] {
        self.snapshot
            .as_ref()
            .map(|snapshot| snapshot.tasks.as_slice())
            .unwrap_or(&[])
    }
    pub(super) fn stats(&self) -> std::rc::Rc<StatsData> {
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(StatsData::default());
        };
        let today_zero = date_utils::start_of_day(self.now_ms());
        let now = self.now_ms();
        // P13：逾期计数只在下一条截止时刻失效；其余字段随日界/快照代次失效。
        if let Some(until) = self.stats_until.get()
            && now >= until
        {
            *self.stats_cache.borrow_mut() = None;
            self.stats_until.set(None);
        }
        if let Some((rev, day, stats)) = self.stats_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *day == today_zero
        {
            return stats.clone();
        }
        let mut stats = StatsData {
            total: snapshot.all,
            today_done: 0,
            today_planned_minutes: 0,
            undone: snapshot.undone,
            done: snapshot.done,
            today: snapshot.today,
            week: snapshot.week,
            favorite: snapshot.favorite,
            projects: snapshot.projects.len() as i64,
            ..Default::default()
        };
        let day_end = today_zero + DAY_MS;
        let mut activity = logic::DailyActivityCounter::new(today_zero);
        let mut next_overdue: Option<i64> = None;
        for task in &snapshot.tasks {
            if task.done == 0
                && let Some(due) = task.due_date
            {
                if due < now {
                    stats.overdue += 1;
                } else if due > now {
                    next_overdue = Some(next_overdue.map_or(due, |best| best.min(due)));
                }
            }
            // 今日已达成：按完成时刻落本地日界（Tauri `today-strip.tsx` 同口径）。
            if task.done != 0
                && task
                    .done_at
                    .is_some_and(|done_at| done_at >= today_zero && done_at < day_end)
            {
                stats.today_done += 1;
            }
            // 今日已排：未完成且 due 落今日窗口的预计时长合计（逾期不计，未设时长跳过）。
            if task.done == 0
                && task
                    .due_date
                    .is_some_and(|due| due >= today_zero && due < day_end)
            {
                stats.today_planned_minutes +=
                    task.duration_minutes.filter(|m| *m > 0).unwrap_or(0);
            }
            if task.priority >= 0 {
                let index = task.priority.clamp(0, 5) as usize;
                stats.priority_counts[index] += 1;
            }
            activity.observe(task);
        }
        // 近 7 天分桶并入同一派生周期（主循环单遍完成，不再二次扫全表）。
        let (created_days, done_days) = activity.finish();
        for offset in (0..7).rev() {
            let day = today_zero - offset * DAY_MS;
            let label = date_utils::format_day_label_at(day, now);
            let index = (6 - offset) as usize;
            stats
                .daily_created
                .push((format_weekday(label.as_str()), created_days[index]));
            stats
                .daily_done
                .push((format_weekday(label.as_str()), done_days[index]));
        }
        let mut project_rows: Vec<(String, Hsla, i64, i64)> = Vec::new();
        for project in &snapshot.projects {
            // 未完成数直接取快照的单遍聚合（不再每项目扫全量 20k）。
            let unfinished = snapshot
                .project_undone
                .get(&project.id)
                .copied()
                .unwrap_or(0);
            if unfinished == 0 {
                continue;
            }
            project_rows.push((
                project.title.clone(),
                project_color(&project.hex_color),
                unfinished,
                0,
            ));
        }
        project_rows.sort_by_key(|row| std::cmp::Reverse(row.2));
        stats.project_rows = project_rows.into_iter().take(6).collect();
        self.stats_until.set(next_overdue);
        // N5：命中与返回都只克隆 Rc，统计包每代次只构造一次。
        let stats = std::rc::Rc::new(stats);
        *self.stats_cache.borrow_mut() = Some((self.snapshot_rev, today_zero, stats.clone()));
        stats
    }
    /// 当前列表每个任务行相对列表顶部的 Y（FLIP 基线；含分组头高度）。
    pub(super) fn task_row_positions(&self) -> HashMap<i64, f32> {
        let rows = self.visible_rows();
        let sizes = self.visible_row_sizes();
        let snapshot = self.snapshot.as_ref();
        let mut y = 0f32;
        let mut positions = HashMap::new();
        for (index, row) in rows.iter().enumerate() {
            if let ListRow::Task(task_index) = row
                && let Some(task) = snapshot.and_then(|snapshot| snapshot.tasks.get(*task_index))
            {
                positions.insert(task.id, y);
            }
            y += sizes
                .get(index)
                .map(|size| f32::from(size.height))
                .unwrap_or(0.);
        }
        positions
    }
    /// reload 落地后计算 FLIP 偏移：新旧 Y 之差 > 0.5px 的行从旧位置滑入。
    pub(super) fn prepare_flip(&mut self) {
        let Some(before) = self.pending_flip.take() else {
            return;
        };
        let after = self.task_row_positions();
        let now = std::time::Instant::now();
        let mut started = false;
        for (id, old_y) in before {
            let Some(new_y) = after.get(&id) else {
                continue;
            };
            let delta = old_y - *new_y;
            if delta.abs() > 0.5 {
                // `Flips::moved` 的入参是「新位置 − 旧位置」；中断续播由它负责，
                // 上一段没滑完就从当前视觉位置继续。
                self.flip.moved(&id.to_string(), *new_y - old_y, now);
                started = true;
            }
        }
        if started {
            self.flip_generation
                .set(self.flip_generation.get().wrapping_add(1));
        }
    }
    /// 保存筛选器条件（snapshot_rev 键一次解析；侧栏与 rail 共用）。
    pub(super) fn parsed_saved_filters(&self) -> std::rc::Rc<Vec<SavedFilterEntry>> {
        if let Some((rev, list)) = self.saved_filter_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
        {
            return list.clone();
        }
        let list: Vec<SavedFilterEntry> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .saved_filters
                    .iter()
                    .map(|filter| {
                        (
                            filter.id,
                            filter.name.clone(),
                            logic::parse_saved_filter_conditions(&filter.conditions)
                                .map(std::rc::Rc::new),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let list = std::rc::Rc::new(list);
        *self.saved_filter_cache.borrow_mut() = Some((self.snapshot_rev, list.clone()));
        list
    }
    /// 到期回顾项目 id 集（快照/日界变化才重算；侧栏行与角标共用）。
    ///
    /// R89：缓存键用本地今日零点，命中时不再做 chrono 日序号换算（侧栏逐行调用）。
    pub(super) fn review_due_projects(&self) -> std::rc::Rc<HashSet<i64>> {
        let today_zero = date_utils::start_of_day(self.now_ms());
        if let Some((rev, day_zero, due)) = self.review_due_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *day_zero == today_zero
        {
            return due.clone();
        }
        let today_index = Local
            .timestamp_millis_opt(today_zero)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive()
            .num_days_from_ce() as i64
            - 719_163;
        let due: HashSet<i64> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .projects
                    .iter()
                    .filter(|project| project.is_archived == 0)
                    .filter(|project| {
                        orbit_core::api::project_review_api::review_due_day_index(
                            project,
                            today_index,
                        )
                        .is_some_and(|due| due <= today_index)
                    })
                    .map(|project| project.id)
                    .collect()
            })
            .unwrap_or_default();
        let due = std::rc::Rc::new(due);
        *self.review_due_cache.borrow_mut() = Some((self.snapshot_rev, today_zero, due.clone()));
        due
    }
    /// 待回顾项目数（周期开启且到期；暂缓只推迟到期判定）。
    pub(super) fn review_due_count(&self) -> i64 {
        self.review_due_projects().len() as i64
    }
    /// 侧栏项目树展平行（快照/折叠变化才重建；树构建 O(P) 不再逐帧）。
    pub(super) fn sidebar_project_rows(
        &self,
    ) -> std::rc::Rc<Vec<(TodoProject, usize, bool, bool)>> {
        if let Some((rev, collapsed, rows)) = self.sidebar_tree_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *collapsed == self.collapsed_projects
        {
            return rows.clone();
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return std::rc::Rc::new(Vec::new());
        };
        let tree = crate::project_tree::build_project_tree(&snapshot.projects);
        let collapsed: HashSet<&str> = snapshot
            .projects
            .iter()
            .filter(|project| self.collapsed_projects.contains(&project.id))
            .map(|project| project.uuid.as_str())
            .collect();
        let rows: Vec<(TodoProject, usize, bool, bool)> =
            crate::project_tree::flatten_project_tree(&tree, &|uuid| collapsed.contains(uuid))
                .iter()
                .map(|node| {
                    (
                        node.project.clone(),
                        node.depth,
                        node.has_children(),
                        !collapsed.contains(node.uuid()),
                    )
                })
                .collect();
        let rows = std::rc::Rc::new(rows);
        *self.sidebar_tree_cache.borrow_mut() = Some((
            self.snapshot_rev,
            self.collapsed_projects.clone(),
            rows.clone(),
        ));
        rows
    }
    /// 侧栏当前项目行的 Y（每行 30，按项目树展平顺序）。
    pub(super) fn project_row_positions(&self) -> HashMap<i64, f32> {
        self.sidebar_project_rows()
            .iter()
            .enumerate()
            .map(|(index, (project, ..))| (project.id, index as f32 * 30.))
            .collect()
    }
    /// 项目拖拽落位后的 FLIP：与任务行同口径（新位置 − 旧位置，中断续播）。
    pub(super) fn prepare_project_flip(&mut self) {
        let Some(before) = self.pending_project_flip.take() else {
            return;
        };
        let after = self.project_row_positions();
        let now = std::time::Instant::now();
        let mut started = false;
        for (id, old_y) in before {
            let Some(new_y) = after.get(&id) else {
                continue;
            };
            let delta = old_y - *new_y;
            if delta.abs() > 0.5 {
                self.project_flip
                    .moved(&id.to_string(), *new_y - old_y, now);
                started = true;
            }
        }
        if started {
            self.project_flip_generation = self.project_flip_generation.wrapping_add(1);
        }
    }
}

fn row_positions(
    rows: &[logic::ListRow],
    sizes: &[Size<Pixels>],
    tasks: &[orbit_core::models::business::TodoTaskListItem],
) -> HashMap<i64, f32> {
    let mut positions = HashMap::new();
    let mut y = 0f32;
    for (index, row) in rows.iter().enumerate() {
        if let logic::ListRow::Task(task_index) = row
            && let Some(task) = tasks.get(*task_index)
        {
            positions.insert(task.id, y);
        }
        y += sizes
            .get(index)
            .map(|size| f32::from(size.height))
            .unwrap_or(0.);
    }
    positions
}

fn apply_summary_delta(stats: &mut StatsData, delta: &logic::SummaryTaskDelta, sign: i64) {
    stats.overdue += delta.overdue * sign;
    stats.today_done += delta.today_done * sign;
    stats.today_planned_minutes += delta.today_planned_minutes * sign;
    for (target, value) in stats.priority_counts.iter_mut().zip(delta.priority_counts) {
        *target += value * sign;
    }
    for (index, value) in delta.created_buckets.into_iter().enumerate() {
        if let Some((_, count)) = stats.daily_created.get_mut(index) {
            *count += value * sign;
        }
    }
    for (index, value) in delta.done_buckets.into_iter().enumerate() {
        if let Some((_, count)) = stats.daily_done.get_mut(index) {
            *count += value * sign;
        }
    }
}

fn summary_project_rows(snapshot: &service::Snapshot) -> Vec<(String, Hsla, i64, i64)> {
    let mut rows: Vec<(String, Hsla, i64, i64)> = Vec::new();
    for project in &snapshot.projects {
        let unfinished = snapshot
            .project_undone
            .get(&project.id)
            .copied()
            .unwrap_or(0);
        if unfinished == 0 {
            continue;
        }
        rows.push((
            project.title.clone(),
            project_color(&project.hex_color),
            unfinished,
            0,
        ));
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.2));
    rows.truncate(6);
    rows
}

fn stats_fact(
    task: &orbit_core::models::business::TodoTaskListItem,
) -> orbit_core::api::stats_api::StatsTaskFact {
    orbit_core::api::stats_api::StatsTaskFact::from_fields(
        task.done,
        task.done_at,
        task.project_id,
        task.priority,
    )
}

fn stats_changes_for(
    snapshot: &service::Snapshot,
    changes: &[service::TaskLocalChange],
    now_ms: i64,
) -> Vec<orbit_core::api::stats_api::StatsTaskChange> {
    use orbit_core::api::stats_api::{StatsProjectFact, StatsTaskChange};
    let mut project_ids: HashSet<i64> = HashSet::new();
    for change in changes {
        for task in change.old.iter().chain(change.new.iter()) {
            if let Some(id) = task.project_id {
                project_ids.insert(id);
            }
        }
    }
    let projects: Vec<StatsProjectFact> = snapshot
        .projects
        .iter()
        .chain(snapshot.archived_projects.iter())
        .filter(|project| project_ids.contains(&project.id))
        .map(|project| StatsProjectFact {
            id: project.id,
            uuid: project.uuid.clone(),
            title: project.title.clone(),
            hex_color: project.hex_color.clone(),
        })
        .collect();
    changes
        .iter()
        .filter_map(|change| {
            let old = change.old.as_ref().map(stats_fact);
            let new = change.new.as_ref().map(stats_fact);
            if old == new {
                return None;
            }
            Some(StatsTaskChange {
                old,
                new,
                projects: projects.clone(),
                now_ms,
            })
        })
        .collect()
}
