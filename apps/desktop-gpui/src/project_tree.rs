//! 项目层级树构建（React `project-tree.ts` 的 Rust 移植）。
//!
//! 数据口径：`TodoProject.parent_uuid` 指向父项目的**同步主键 uuid**（空 = 顶层）。
//! 读取侧四条容错与 React 版逐条一致：
//! 1. `parent_uuid` 空白 → 顶层；
//! 2. 父不存在（已软删/尚未同步）→ 回落顶层，行不丢；
//! 3. 自引用 → 顶层；
//! 4. 环（A→B→A）：**真正处于环上**的节点整体回落顶层保证递归终止；
//!    父链接入环但自身不在环上的节点（C→A，而 A↔B）仍挂在父下，子树不丢。
//!
//! 同层顺序沿用输入顺序（调用方先按 sort_order 排好），本模块不排序。
//!
//! 本文件只依赖 trait [`ProjectRef`]，不直接依赖 `TodoProject`，便于纯函数单测。

#![allow(dead_code)]
use std::collections::HashMap;

/// 建树所需的最小项目视图；`TodoProject` 的适配见 [`ProjectRef for orbit_core::models::business::TodoProject`]。
pub trait ProjectRef {
    fn project_id(&self) -> i64;
    fn project_uuid(&self) -> &str;
    fn parent_uuid(&self) -> Option<&str>;
}

impl ProjectRef for orbit_core::models::business::TodoProject {
    fn project_id(&self) -> i64 {
        self.id
    }

    fn project_uuid(&self) -> &str {
        &self.uuid
    }

    fn parent_uuid(&self) -> Option<&str> {
        self.parent_uuid.as_deref()
    }
}

/// 父 uuid 归一化：空白 → None（与 Rust `normalize_parent_uuid` 同口径）。
pub fn normalize_parent_uuid(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// 项目树节点：`depth` 顶层为 0，子节点深度 +1。
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectNode<T> {
    pub project: T,
    pub depth: usize,
    pub children: Vec<ProjectNode<T>>,
}

impl<T: ProjectRef> ProjectNode<T> {
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    pub fn uuid(&self) -> &str {
        self.project.project_uuid()
    }
}

/// 按 `parent_uuid` 构建项目树。`projects` 应为已排序的**全量活跃项目**。
pub fn build_project_tree<T: ProjectRef + Clone>(projects: &[T]) -> Vec<ProjectNode<T>> {
    let index_by_uuid = index_projects_by_uuid(projects);
    let parent_indices = resolve_effective_parents(projects, &index_by_uuid);

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); projects.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (idx, parent) in parent_indices.iter().enumerate() {
        match parent {
            Some(parent_idx) if *parent_idx != idx => children[*parent_idx].push(idx),
            _ => roots.push(idx),
        }
    }

    fn build<T: ProjectRef + Clone>(
        projects: &[T],
        children: &[Vec<usize>],
        idx: usize,
        depth: usize,
    ) -> ProjectNode<T> {
        ProjectNode {
            project: projects[idx].clone(),
            depth,
            children: children[idx]
                .iter()
                .map(|child| build(projects, children, *child, depth + 1))
                .collect(),
        }
    }

    roots
        .into_iter()
        .map(|idx| build(projects, &children, idx, 0))
        .collect()
}

/// 按折叠状态把树展平为渲染序列（父在前，子紧随其后；折叠节点的子孙跳过）。
pub fn flatten_project_tree<'a, T: ProjectRef>(
    nodes: &'a [ProjectNode<T>],
    is_collapsed: &dyn Fn(&str) -> bool,
) -> Vec<&'a ProjectNode<T>> {
    fn walk<'a, T: ProjectRef>(
        list: &'a [ProjectNode<T>],
        collapsed: &dyn Fn(&str) -> bool,
        out: &mut Vec<&'a ProjectNode<T>>,
    ) {
        for node in list {
            out.push(node);
            if node.has_children() && !collapsed(node.uuid()) {
                walk(&node.children, collapsed, out);
            }
        }
    }

    let mut out = Vec::new();
    walk(nodes, is_collapsed, &mut out);
    out
}

/// 收集某项目全部后代**本地 id**（不含自身）；不存在返回空。
pub fn collect_descendant_ids<T: ProjectRef>(nodes: &[ProjectNode<T>], root_id: i64) -> Vec<i64> {
    fn find<T: ProjectRef>(nodes: &[ProjectNode<T>], root_id: i64) -> Option<&ProjectNode<T>> {
        for node in nodes {
            if node.project.project_id() == root_id {
                return Some(node);
            }
            if let Some(hit) = find(&node.children, root_id) {
                return Some(hit);
            }
        }
        None
    }

    fn walk<T: ProjectRef>(nodes: &[ProjectNode<T>], out: &mut Vec<i64>) {
        for node in nodes {
            out.push(node.project.project_id());
            walk(&node.children, out);
        }
    }

    let Some(root) = find(nodes, root_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(&root.children, &mut out);
    out
}

/// 收集某项目全部后代 **uuid**（不含自身）；不存在返回空。
pub fn collect_descendant_uuids<T: ProjectRef>(
    nodes: &[ProjectNode<T>],
    root_uuid: &str,
) -> Vec<String> {
    fn find<'a, T: ProjectRef>(
        nodes: &'a [ProjectNode<T>],
        root_uuid: &str,
    ) -> Option<&'a ProjectNode<T>> {
        for node in nodes {
            if node.project.project_uuid() == root_uuid {
                return Some(node);
            }
            if let Some(hit) = find(&node.children, root_uuid) {
                return Some(hit);
            }
        }
        None
    }

    fn walk<T: ProjectRef>(nodes: &[ProjectNode<T>], out: &mut Vec<String>) {
        for node in nodes {
            out.push(node.project.project_uuid().to_owned());
            walk(&node.children, out);
        }
    }

    let Some(root) = find(nodes, root_uuid) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(&root.children, &mut out);
    out
}

/// 项目拖拽改父阈值（px，与 Tauri `DRAG_REPARENT_PX` 同档）：
/// 右移 ≥ 阈值 = 嵌套为落点子项，左移 ≥ 阈值 = 提升一级，否则同级重排。
pub const DRAG_REPARENT_PX: f32 = 48.;

/// 拖拽落点意图（与 Tauri `ProjectDropKind` 同口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectDropKind {
    Reorder,
    Nest,
    Outdent,
}

/// 项目拖拽落点计划：全量 DFS 序号 + 拖拽项应挂的父 uuid。
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectDropPlan {
    pub kind: ProjectDropKind,
    /// 拖拽后应挂的父 uuid（None = 顶层）。`Reorder` 时原样返回归一化值、不落库。
    pub parent_uuid: Option<String>,
    /// 未折叠全量 DFS 顺序（本地 id）；调用方逐项写 `sort_order = 序号 + 1`。
    pub order: Vec<i64>,
}

/// 项目拖拽落点纯函数（移植 Tauri `shared/project-tree.ts::planProjectDrop`）。
///
/// - 嵌套：`delta_x >= DRAG_REPARENT_PX` 且落点可作父、且不在被拖子树内；
/// - 提升：`delta_x <= -DRAG_REPARENT_PX` 且被拖项有父，挂到祖父下、紧跟原父；
/// - 其余：同级重排；落点不在本组时按 DFS 位置就近取锚。
///
/// 返回的 `order` 是**未折叠**全量 DFS 序——折叠只是浏览态，不参与落库。
pub fn plan_project_drop<T: ProjectRef + Clone>(
    projects: &[T],
    active_id: i64,
    over_id: i64,
    delta_x: f32,
) -> Option<ProjectDropPlan> {
    if active_id == over_id {
        return None;
    }
    let index_by_uuid = index_projects_by_uuid(projects);
    let parents = resolve_effective_parents(projects, &index_by_uuid);
    let mut id_index: HashMap<i64, usize> = HashMap::new();
    for (idx, project) in projects.iter().enumerate() {
        id_index.entry(project.project_id()).or_insert(idx);
    }
    let active_idx = *id_index.get(&active_id)?;
    let over_idx = *id_index.get(&over_id)?;

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); projects.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (idx, parent) in parents.iter().enumerate() {
        match parent {
            Some(parent_idx) if *parent_idx != idx => children[*parent_idx].push(idx),
            _ => roots.push(idx),
        }
    }

    fn walk(list: &[usize], children: &[Vec<usize>], depth: usize, out: &mut Vec<(usize, usize)>) {
        for idx in list {
            out.push((*idx, depth));
            walk(&children[*idx], children, depth + 1, out);
        }
    }

    let mut full: Vec<(usize, usize)> = Vec::new();
    walk(&roots, &children, 0, &mut full);
    let dfs_index: HashMap<usize, usize> = full
        .iter()
        .enumerate()
        .map(|(pos, (idx, _))| (*idx, pos))
        .collect();
    let active_pos = *dfs_index.get(&active_idx)?;
    let over_pos = *dfs_index.get(&over_idx)?;
    let active_depth = full[active_pos].1;
    let mut subtree_end = active_pos;
    while subtree_end + 1 < full.len() && full[subtree_end + 1].1 > active_depth {
        subtree_end += 1;
    }
    let over_in_active_subtree = over_pos >= active_pos && over_pos <= subtree_end;

    let active_parent = parents[active_idx];
    let mut old_siblings: Vec<usize> = match active_parent {
        Some(parent_idx) => children[parent_idx].clone(),
        None => roots.clone(),
    };
    old_siblings.retain(|idx| *idx != active_idx);
    // 先从原兄弟组摘除；三种意图各自决定插到哪。
    if let Some(parent_idx) = active_parent {
        children[parent_idx] = old_siblings.clone();
    } else {
        roots = old_siblings.clone();
    }

    let over_uuid = normalize_parent_uuid(Some(projects[over_idx].project_uuid()));
    let mut kind = ProjectDropKind::Reorder;
    let mut parent_uuid = normalize_parent_uuid(projects[active_idx].parent_uuid());

    if delta_x >= DRAG_REPARENT_PX && over_uuid.is_some() && !over_in_active_subtree {
        kind = ProjectDropKind::Nest;
        parent_uuid = over_uuid;
        children[over_idx].push(active_idx);
    } else if delta_x <= -DRAG_REPARENT_PX
        && let Some(parent_idx) = active_parent
    {
        kind = ProjectDropKind::Outdent;
        let grand = parents[parent_idx];
        parent_uuid =
            grand.and_then(|idx| normalize_parent_uuid(Some(projects[idx].project_uuid())));
        let target: &mut Vec<usize> = match grand {
            Some(idx) => &mut children[idx],
            None => &mut roots,
        };
        let insert_at = target
            .iter()
            .position(|idx| *idx == parent_idx)
            .map(|pos| pos + 1)
            .unwrap_or(target.len());
        target.insert(insert_at, active_idx);
    } else {
        let mut next = old_siblings;
        let insert_at = if active_pos < over_pos {
            let mut anchor: Option<usize> = None;
            for (pos, sibling) in next.iter().enumerate() {
                if dfs_index.get(sibling).copied().unwrap_or(0) <= over_pos {
                    anchor = Some(pos);
                }
            }
            anchor.map(|pos| pos + 1).unwrap_or(0)
        } else {
            next.iter()
                .position(|sibling| {
                    dfs_index.get(sibling).copied().unwrap_or(usize::MAX) >= over_pos
                })
                .unwrap_or(next.len())
        };
        next.insert(insert_at, active_idx);
        let target: &mut Vec<usize> = match active_parent {
            Some(idx) => &mut children[idx],
            None => &mut roots,
        };
        *target = next;
    }

    let mut ordered: Vec<(usize, usize)> = Vec::new();
    walk(&roots, &children, 0, &mut ordered);
    Some(ProjectDropPlan {
        kind,
        parent_uuid,
        order: ordered
            .into_iter()
            .map(|(idx, _)| projects[idx].project_id())
            .collect(),
    })
}

fn index_projects_by_uuid<T: ProjectRef>(projects: &[T]) -> HashMap<String, usize> {
    let mut index = HashMap::new();
    for (idx, project) in projects.iter().enumerate() {
        if let Some(uuid) = normalize_parent_uuid(Some(project.project_uuid())) {
            index.entry(uuid).or_insert(idx);
        }
    }
    index
}

fn parent_index_of<T: ProjectRef>(
    projects: &[T],
    index_by_uuid: &HashMap<String, usize>,
    idx: usize,
) -> Option<usize> {
    let parent_uuid = normalize_parent_uuid(projects[idx].parent_uuid())?;
    index_by_uuid.get(&parent_uuid).copied()
}

/// 标定「处于环上」的节点索引（含自引用）。三色迭代 DFS，与 React 版一致。
fn find_cyclic_nodes<T: ProjectRef>(
    projects: &[T],
    index_by_uuid: &HashMap<String, usize>,
) -> Vec<bool> {
    let mut state = vec![0u8; projects.len()]; // 0 未访问 / 1 访问中 / 2 完成
    let mut cyclic = vec![false; projects.len()];

    for start in 0..projects.len() {
        if state[start] != 0 {
            continue;
        }
        let mut path: Vec<usize> = Vec::new();
        let mut pos_in_path: HashMap<usize, usize> = HashMap::new();
        let mut current = Some(start);

        while let Some(cur) = current {
            if state[cur] != 0 {
                break;
            }
            state[cur] = 1;
            pos_in_path.insert(cur, path.len());
            path.push(cur);

            let next = parent_index_of(projects, index_by_uuid, cur);
            match next {
                Some(next) if next == cur => {
                    cyclic[cur] = true;
                    current = None;
                }
                other => current = other,
            }
        }

        // 命中「访问中」节点 → 从该节点到路径末尾构成环。
        if let Some(cur) = current
            && state[cur] == 1
            && let Some(from) = pos_in_path.get(&cur).copied()
        {
            for idx in &path[from..] {
                cyclic[*idx] = true;
            }
        }
        for idx in path {
            state[idx] = 2;
        }
    }

    cyclic
}

fn resolve_effective_parents<T: ProjectRef>(
    projects: &[T],
    index_by_uuid: &HashMap<String, usize>,
) -> Vec<Option<usize>> {
    let cyclic = find_cyclic_nodes(projects, index_by_uuid);
    (0..projects.len())
        .map(|idx| {
            if cyclic[idx] {
                return None;
            }
            match parent_index_of(projects, index_by_uuid, idx) {
                None => None,
                Some(out) if out == idx => None,
                other => other,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    struct TestProject {
        id: i64,
        uuid: String,
        parent: Option<String>,
    }

    impl ProjectRef for TestProject {
        fn project_id(&self) -> i64 {
            self.id
        }
        fn project_uuid(&self) -> &str {
            &self.uuid
        }
        fn parent_uuid(&self) -> Option<&str> {
            self.parent.as_deref()
        }
    }

    fn project(id: i64, uuid: &str, parent: Option<&str>) -> TestProject {
        TestProject {
            id,
            uuid: uuid.to_owned(),
            parent: parent.map(str::to_owned),
        }
    }

    fn ids(nodes: &[ProjectNode<TestProject>]) -> Vec<i64> {
        nodes.iter().map(|node| node.project.id).collect()
    }

    #[test]
    fn builds_nested_tree_and_depth() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", Some("a")),
            project(3, "c", Some("b")),
            project(4, "d", None),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![1, 4]);
        assert_eq!(roots[0].children[0].project.id, 2);
        assert_eq!(roots[0].children[0].depth, 1);
        assert_eq!(roots[0].children[0].children[0].project.id, 3);
        assert_eq!(roots[0].children[0].children[0].depth, 2);
    }

    #[test]
    fn orphan_parent_falls_back_to_root() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", Some("deleted-parent")),
            project(3, "c", Some("")),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![1, 2, 3]);
    }

    #[test]
    fn self_reference_falls_back_to_root() {
        let projects = vec![project(1, "a", Some("a")), project(2, "b", None)];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![1, 2]);
        assert!(roots[0].children.is_empty());
    }

    #[test]
    fn cycle_members_become_roots_but_outsider_child_stays() {
        // A<->B 成环；C 的父是 A（A 在环上→提为顶层），C 仍挂在 A 下。
        let projects = vec![
            project(1, "a", Some("b")),
            project(2, "b", Some("a")),
            project(3, "c", Some("a")),
            project(4, "d", None),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![1, 2, 4]);
        // A 的 children：C（不能把 B 挂到 A 下形成环）。
        assert_eq!(ids(&roots[0].children), vec![3]);
    }

    #[test]
    fn keeps_input_order_for_siblings() {
        let projects = vec![
            project(10, "a2", None),
            project(20, "a1", None),
            project(1, "p", None),
            project(2, "p-k1", Some("p")),
            project(3, "p-k2", Some("p")),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![10, 20, 1]);
        assert_eq!(ids(&roots[2].children), vec![2, 3]);
    }

    #[test]
    fn flatten_respects_collapse() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", Some("a")),
            project(3, "c", Some("b")),
            project(4, "d", None),
        ];
        let roots = build_project_tree(&projects);
        let open = flatten_project_tree(&roots, &|_| false);
        assert_eq!(
            open.iter().map(|node| node.project.id).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        let collapsed = flatten_project_tree(&roots, &|uuid| uuid == "a");
        assert_eq!(
            collapsed
                .iter()
                .map(|node| node.project.id)
                .collect::<Vec<_>>(),
            vec![1, 4]
        );
    }

    #[test]
    fn collects_descendant_ids_and_uuids() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", Some("a")),
            project(3, "c", Some("b")),
            project(4, "d", None),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(collect_descendant_ids(&roots, 1), vec![2, 3]);
        assert_eq!(collect_descendant_uuids(&roots, "a"), vec!["b", "c"]);
        assert!(collect_descendant_ids(&roots, 99).is_empty());
    }

    #[test]
    fn duplicate_uuid_uses_first_project() {
        let projects = vec![
            project(1, "dup", None),
            project(2, "dup", None),
            project(3, "child", Some("dup")),
        ];
        let roots = build_project_tree(&projects);
        assert_eq!(ids(&roots), vec![1, 2]);
        assert_eq!(ids(&roots[0].children), vec![3]);
    }

    #[test]
    fn plan_drop_reorders_down_and_up() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", None),
            project(3, "c", None),
            project(4, "d", None),
        ];
        let down = plan_project_drop(&projects, 1, 3, 0.).unwrap();
        assert_eq!(down.kind, ProjectDropKind::Reorder);
        assert_eq!(down.order, vec![2, 3, 1, 4]);

        let up = plan_project_drop(&projects, 4, 2, 0.).unwrap();
        assert_eq!(up.kind, ProjectDropKind::Reorder);
        assert_eq!(up.order, vec![1, 4, 2, 3]);
        assert_eq!(up.parent_uuid, None);
    }

    #[test]
    fn plan_drop_nests_and_rejects_subtree_target() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", None),
            project(3, "c", None),
        ];
        let nest = plan_project_drop(&projects, 3, 1, DRAG_REPARENT_PX).unwrap();
        assert_eq!(nest.kind, ProjectDropKind::Nest);
        assert_eq!(nest.parent_uuid.as_deref(), Some("a"));
        assert_eq!(nest.order, vec![1, 3, 2]);

        let parent_child = vec![project(1, "a", None), project(2, "b", Some("a"))];
        let rejected = plan_project_drop(&parent_child, 1, 2, DRAG_REPARENT_PX).unwrap();
        assert_eq!(rejected.kind, ProjectDropKind::Reorder);
        assert_eq!(rejected.order, vec![1, 2]);
    }

    #[test]
    fn plan_drop_outdents_to_grandparent() {
        let projects = vec![
            project(1, "a", None),
            project(2, "b", Some("a")),
            project(3, "c", Some("b")),
            project(4, "d", None),
        ];
        let plan = plan_project_drop(&projects, 3, 4, -DRAG_REPARENT_PX).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Outdent);
        assert_eq!(plan.parent_uuid.as_deref(), Some("a"));
        assert_eq!(plan.order, vec![1, 2, 3, 4]);

        let top_level = plan_project_drop(&projects, 2, 4, -DRAG_REPARENT_PX).unwrap();
        assert_eq!(top_level.kind, ProjectDropKind::Outdent);
        assert_eq!(top_level.parent_uuid, None);
        assert_eq!(top_level.order, vec![1, 2, 3, 4]);
    }

    #[test]
    fn plan_drop_empty_uuid_cannot_be_parent() {
        let projects = vec![project(1, "a", None), project(2, "  ", None)];
        let plan = plan_project_drop(&projects, 1, 2, DRAG_REPARENT_PX).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Reorder);
        assert_eq!(plan.order, vec![2, 1]);
    }

    #[test]
    fn plan_drop_self_returns_none() {
        let projects = vec![project(1, "a", None)];
        assert!(plan_project_drop(&projects, 1, 1, 0.).is_none());
        assert!(plan_project_drop(&projects, 1, 99, 0.).is_none());
    }
}
