-- =============================================================================
-- 0004：todo_tasks 键集分页 updated_at 档复合索引
--      （2026-12-23，对应 docs/40 §五 NSH P1 可交互首帧剖析）
--
-- 首屏快照（Rune / NSH 均走 `list_todo_tasks_page_with_description`，排序档
-- `updated DESC, id DESC`，1000/页键集循环）此前缺该排序档的复合索引：
-- 查询恒带 `is_deleted = 0` 与归档项目排除子查询，规划器退化为
-- `idx_todo_tasks_is_deleted` 过滤 + TEMP B-TREE 全量排序，**每页**都重排
-- 全表（20k 库 20 页实测 601ms → 108ms，5.6×）。补 `(is_deleted, updated_at, id)`
-- 后「过滤 + 有序扫 + LIMIT 提前终止」走同一棵索引树，与 0001 的 priority /
-- created / due / start / done_at 键集索引同构。
--
-- 只加索引，不改表结构；老库启动时按增量迁移原地创建（IF NOT EXISTS 幂等）。
-- =============================================================================

CREATE INDEX IF NOT EXISTS idx_todo_tasks_keyset_updated
  ON todo_tasks(is_deleted, updated_at, id);
