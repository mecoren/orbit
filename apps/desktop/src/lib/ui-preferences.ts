/**
 * 双壳 UI 偏好镜像（Tauri localStorage ↔ 共享 ui_preferences.json ↔ GPUI settings.json）
 *
 * 为什么需要它：Tauri 的外观/视图偏好存在 WebView localStorage，GPUI 存
 * `gpui/settings.json`；两壳共用数据目录但此前互不可见，换壳后主题/字号/视图
 * 全部回到默认。本模块把 Tauri 侧参与共享的键镜像到数据目录的
 * `ui_preferences.json`（schema/原子写由 `orbit_core::api::ui_preferences_api`
 * 负责），GPUI 侧读写同一文件。
 *
 * 时序：
 * - `hydrateUiPreferences()` 必须在 React 挂载/主题初始化**之前** await：
 *   共享文件更新则导入 localStorage，否则把本地值导出（首次迁移）；
 * - `installUiPreferenceMirror()` 在 hydrate 之后安装：只监听白名单键的
 *   setItem/removeItem，300ms 合并导出；`beforeunload` 再补一次。
 *
 * 边界：
 * - 只镜像原始字符串，不做语义转换；未知键由 core 的合并写入保留；
 * - 自定义主题损坏的原始值由 color-theme.ts 单独保护，本模块只传字符串；
 * - localStorage 不可用（隐私模式）时静默降级为本地值。
 */
import { uiPreferencesMerge, uiPreferencesRead } from "@/lib/tauri";

/** 参与双壳共享的 localStorage 键（与 GPUI `settings::SHARED_KEYS` 一一对应）。 */
export const UI_PREFERENCE_KEYS = [
  "theme_mode",
  "color_palette",
  "custom_palette_accent",
  "font_family",
  "font_size_level",
  "font_weight_level",
  "todo_view_mode",
  "todo_sort_key",
  "todo_sort_dir",
  "todo_hide_done",
  "todo_calendar_date_field",
  "todo_capacity_budget_minutes",
  "todo_constant_interval_default",
  "todo_sidebar_ungrouped_after",
  "todo_planned_collapsed",
  "todo_section_collapsed",
  "desc_preview_enabled",
  "desc_preview_delay",
  "color_theme_custom_themes",
  "color_theme_current_custom_id",
] as const;

const KEY_SET: ReadonlySet<string> = new Set(UI_PREFERENCE_KEYS);
const SYNCED_AT_KEY = "orbit.ui_preferences_synced_at";
const MIRROR_DELAY_MS = 300;

let mirrorInstalled = false;
let mirrorTimer: number | undefined;

function storageOrNull(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null; // 隐私模式/禁用 storage
  }
}

/** 把本地白名单键合并写入共享文件；失败只告警，不阻断 UI。 */
export async function exportUiPreferences(): Promise<void> {
  const storage = storageOrNull();
  if (!storage) return;
  const values: Record<string, string> = {};
  for (const key of UI_PREFERENCE_KEYS) {
    const value = storage.getItem(key);
    if (value !== null) values[key] = value;
  }
  const written = await uiPreferencesMerge(values);
  storage.setItem(SYNCED_AT_KEY, String(written.updated_at));
}

/**
 * 启动时同步一次：共享文件比本机 `synced_at` 新 → 导入；否则导出本地值（首次迁移）。
 *
 * 调用方必须在 React 渲染前 await，避免组件先按旧值挂载后再闪一次。
 */
export async function hydrateUiPreferences(): Promise<void> {
  try {
    const storage = storageOrNull();
    if (!storage) return;
    const shared = await uiPreferencesRead();
    const syncedAt = Number(storage.getItem(SYNCED_AT_KEY) ?? "0");
    if (shared && shared.updated_at > syncedAt) {
      for (const key of UI_PREFERENCE_KEYS) {
        const value = shared.values[key];
        if (typeof value === "string") storage.setItem(key, value);
      }
      storage.setItem(SYNCED_AT_KEY, String(shared.updated_at));
      return;
    }
    await exportUiPreferences();
  } catch (error) {
    console.warn("[ui-preferences] 同步共享偏好失败，继续使用本地值", error);
  }
}

/**
 * 监听白名单键的后续变更并合并导出（300ms 去抖）。
 *
 * 通过原型补丁实现，避免改 17 个直接读写 localStorage 的调用点；只对
 * `window.localStorage` 实例生效（sessionStorage 不受影响）。
 */
export function installUiPreferenceMirror(): void {
  if (mirrorInstalled) return;
  const storage = storageOrNull();
  if (!storage) return;
  mirrorInstalled = true;

  const schedule = () => {
    if (typeof mirrorTimer === "number") window.clearTimeout(mirrorTimer);
    mirrorTimer = window.setTimeout(() => {
      void exportUiPreferences().catch((error) => {
        console.warn("[ui-preferences] 镜像导出失败", error);
      });
    }, MIRROR_DELAY_MS);
  };

  const originalSetItem = Storage.prototype.setItem;
  const originalRemoveItem = Storage.prototype.removeItem;
  Storage.prototype.setItem = function patchedSetItem(key: string, value: string) {
    originalSetItem.call(this, key, value);
    if (this === storage && KEY_SET.has(key)) schedule();
  };
  Storage.prototype.removeItem = function patchedRemoveItem(key: string) {
    originalRemoveItem.call(this, key);
    if (this === storage && KEY_SET.has(key)) schedule();
  };

  window.addEventListener("beforeunload", () => {
    void exportUiPreferences().catch(() => {
      // 退出瞬间失败属预期（进程即将结束）；300ms 去抖已覆盖绝大多数修改
    });
  });
}
