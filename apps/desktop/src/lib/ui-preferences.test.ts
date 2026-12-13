import { beforeEach, describe, expect, it, vi } from "vitest";

const readShared = vi.fn();
const mergeShared = vi.fn();

vi.mock("@/lib/tauri", () => ({
  uiPreferencesRead: () => readShared(),
  uiPreferencesMerge: (values: Record<string, string | null>) => mergeShared(values),
}));

import {
  UI_PREFERENCE_KEYS,
  exportUiPreferences,
  hydrateUiPreferences,
} from "./ui-preferences";

const SYNCED_AT_KEY = "orbit.ui_preferences_synced_at";

function stubStorage(initial: Record<string, string> = {}): Storage {
  const map = new Map(Object.entries(initial));
  return {
    get length() {
      return map.size;
    },
    clear: () => map.clear(),
    getItem: (key: string) => (map.has(key) ? map.get(key)! : null),
    key: (index: number) => [...map.keys()][index] ?? null,
    removeItem: (key: string) => {
      map.delete(key);
    },
    setItem: (key: string, value: string) => {
      map.set(key, String(value));
    },
  } as Storage;
}

describe("ui-preferences", () => {
  beforeEach(() => {
    readShared.mockReset();
    mergeShared.mockReset();
  });

  it("首次运行把本地值合并导出，不先导入", async () => {
    const storage = stubStorage({ theme_mode: "dark", todo_view_mode: "table" });
    vi.stubGlobal("window", { localStorage: storage });
    readShared.mockResolvedValue(null);
    mergeShared.mockResolvedValue({ version: 1, updated_at: 1_000, values: {} });

    await hydrateUiPreferences();

    expect(mergeShared).toHaveBeenCalledTimes(1);
    expect(mergeShared.mock.calls[0][0]).toMatchObject({
      theme_mode: "dark",
      todo_view_mode: "table",
    });
    expect(storage.getItem(SYNCED_AT_KEY)).toBe("1000");
  });

  it("共享文件更新时导入本地，不反向导出", async () => {
    const storage = stubStorage({
      theme_mode: "light",
      font_size_level: "1",
      [SYNCED_AT_KEY]: "500",
    });
    vi.stubGlobal("window", { localStorage: storage });
    readShared.mockResolvedValue({
      version: 1,
      updated_at: 2_000,
      values: {
        theme_mode: "dark",
        font_size_level: "4",
        color_theme_custom_themes: '[{"id":"t1","name":"海","accent":"#123456","mode":"dark"}]',
      },
    });

    await hydrateUiPreferences();

    expect(storage.getItem("theme_mode")).toBe("dark");
    expect(storage.getItem("font_size_level")).toBe("4");
    expect(storage.getItem("color_theme_custom_themes")).toContain("t1");
    expect(storage.getItem(SYNCED_AT_KEY)).toBe("2000");
    expect(mergeShared).not.toHaveBeenCalled();
  });

  it("导出只收集白名单键的本地值", async () => {
    const storage = stubStorage({
      theme_mode: "dark",
      orbit_device_id: "not-shared",
    });
    vi.stubGlobal("window", { localStorage: storage });
    mergeShared.mockResolvedValue({ version: 1, updated_at: 3_000, values: {} });

    await exportUiPreferences();

    const values = mergeShared.mock.calls[0][0];
    expect(values.theme_mode).toBe("dark");
    expect(values.orbit_device_id).toBeUndefined();
    expect(storage.getItem(SYNCED_AT_KEY)).toBe("3000");
  });

  it("共享键清单无重复且覆盖主题/视图/字体", () => {
    expect(new Set(UI_PREFERENCE_KEYS).size).toBe(UI_PREFERENCE_KEYS.length);
    for (const key of [
      "theme_mode",
      "color_palette",
      "custom_palette_accent",
      "font_size_level",
      "font_weight_level",
      "todo_view_mode",
      "color_theme_custom_themes",
    ]) {
      expect(UI_PREFERENCE_KEYS).toContain(key);
    }
  });
});
