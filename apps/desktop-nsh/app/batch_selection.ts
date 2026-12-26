// 批量选择可见集统计（纯函数）：跨筛选/搜索保留已选时提示其中多少项不在当前可见集。

export function hiddenSelectionCount(
  selected: ReadonlySet<number>,
  visibleIds: ReadonlySet<number>,
): number {
  let hidden = 0;
  for (const id of selected) {
    if (!visibleIds.has(id)) hidden += 1;
  }
  return hidden;
}
