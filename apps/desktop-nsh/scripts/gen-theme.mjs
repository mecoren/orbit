// 从 themes/orbit.json 生成 app/theme.ts（ThemeScope 覆盖强调色时整份交给 setTheme）。
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const theme = JSON.parse(readFileSync(resolve(appDir, "themes/orbit.json"), "utf8"));
delete theme.name;
const body = `// 由 scripts/gen-theme.mjs 从 themes/orbit.json 生成，勿手改。
import type { Theme } from "nsh";

export const ORBIT_THEME: Theme = ${JSON.stringify(theme, null, 2)};
`;
writeFileSync(resolve(appDir, "app/theme.ts"), body);
console.log("THEME_GENERATED");
