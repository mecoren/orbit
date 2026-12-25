// 附件缩略图 base64 有界 LRU（按条数 + 总字符预算双重封顶，防大图长期驻留）。

export const THUMB_CACHE_MAX_ENTRIES = 24;
/** 总字符预算（base64 文本长度；约 4MiB 文本，约 3MiB 二进制）。 */
export const THUMB_CACHE_MAX_TOTAL_CHARS = 4 * 1024 * 1024;

export function cacheThumb(
  cache: Map<string, string>,
  hash: string,
  encoded: string,
  maxEntries = THUMB_CACHE_MAX_ENTRIES,
  maxTotalChars = THUMB_CACHE_MAX_TOTAL_CHARS,
): void {
  if (encoded.length > maxTotalChars) return;
  cache.delete(hash);
  cache.set(hash, encoded);
  while (cache.size > maxEntries) {
    const oldest = cache.keys().next().value;
    if (oldest == null) break;
    cache.delete(oldest);
  }
  let total = 0;
  for (const value of cache.values()) total += value.length;
  while (total > maxTotalChars && cache.size > 0) {
    const oldest = cache.keys().next().value;
    if (oldest == null) break;
    const value = cache.get(oldest);
    cache.delete(oldest);
    total -= value?.length ?? 0;
  }
}
