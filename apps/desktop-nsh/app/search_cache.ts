// 任务标题/描述小写索引（纯函数）：搜索输入法连续击键时复用同一份快照索引，
// 避免每个按键都重新 toLowerCase 全库字符串；任务数组换新引用即重建缓存。

export interface TaskSearchText {
  title: string;
  description?: string | null;
}

export interface TaskSearchIndex {
  titles: string[];
  descriptions: string[];
}

export function buildTaskSearchIndex(rows: readonly TaskSearchText[]): TaskSearchIndex {
  const titles = new Array<string>(rows.length);
  const descriptions = new Array<string>(rows.length);
  for (let i = 0; i < rows.length; i += 1) {
    const row = rows[i];
    titles[i] = row.title.toLowerCase();
    descriptions[i] = (row.description ?? "").toLowerCase();
  }
  return { titles, descriptions };
}

/** `queryLower` 必须已 trim + toLowerCase；空查询不匹配（调用方不建索引）。 */
export function matchesTaskSearchIndex(
  index: TaskSearchIndex,
  position: number,
  queryLower: string,
): boolean {
  if (queryLower === "") return false;
  return (
    index.titles[position].includes(queryLower) ||
    (index.descriptions[position] !== "" && index.descriptions[position].includes(queryLower))
  );
}
