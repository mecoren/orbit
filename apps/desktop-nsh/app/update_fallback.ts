// 应用内更新的兜底出口（对齐 Tauri lib/update-fallback.ts）：
// 就地升级不可用（签名校验/网络/安装方式未覆盖）时给用户一条可走的路——
// 复制 GitHub Release 页链接手动下载。纯函数，无平台依赖。

/** Release 页根地址（与 nsh.json updater url 同仓）。 */
export const RELEASES_URL = "https://github.com/mecoren/orbit/releases";

/**
 * 兜底下载地址：给了版本号就定位到该 tag（`v` 前缀容错，重复前缀不会叠加），
 * 否则落 `/latest`（等价于更新清单所在的那次发布）。
 */
export function resolveReleaseFallbackUrl(version?: string | null): string {
  const v = (version ?? "").trim().replace(/^v+/i, "");
  return v ? `${RELEASES_URL}/tag/v${v}` : `${RELEASES_URL}/latest`;
}
