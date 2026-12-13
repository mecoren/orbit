// 将 .cache/icons 下的 lucide SVG 转成 OrbitIconPaths.kt（stroke 24dp 网格）
// lucide 许可 ISC；生成物入库，运行时用 PathParser 解析路径，无第三方 UI 依赖。
import { readFile, writeFile, readdir } from 'node:fs/promises';

const dir = '.cache/icons';
const files = (await readdir(dir)).filter(f => f.endsWith('.svg')).sort();

function attrs(tag) {
  const out = {};
  for (const m of tag.matchAll(/([\w-]+)="([^"]*)"/g)) out[m[1]] = m[2];
  return out;
}
function num(v, d = 0) { const n = parseFloat(v); return Number.isFinite(n) ? n : d; }

function circleToPath(a) {
  const cx = num(a.cx), cy = num(a.cy), r = num(a.r);
  return `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`;
}
function rectToPath(a) {
  const x = num(a.x), y = num(a.y), w = num(a.width), h = num(a.height), r = num(a.rx ?? a.ry);
  if (!r) return `M${x} ${y}H${x + w}V${y + h}H${x}Z`;
  return `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${-(w - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${-r}v${-(h - 2 * r)}a${r} ${r} 0 0 1 ${r} ${-r}z`;
}
function lineToPath(a) {
  return `M${num(a.x1)} ${num(a.y1)}L${num(a.x2)} ${num(a.y2)}`;
}
function polyToPath(a, close) {
  const pts = (a.points ?? '').trim().split(/\s+/).map(p => p.replace(',', ' '));
  if (!pts.length) return '';
  return `M${pts[0]}${pts.slice(1).map(p => `L${p}`).join('')}${close ? 'Z' : ''}`;
}

const icons = {};
for (const file of files) {
  const name = file.replace(/\.svg$/, '');
  const svg = await readFile(`${dir}/${file}`, 'utf8');
  const paths = [];
  for (const m of svg.matchAll(/<(path|circle|rect|line|polyline|polygon)\b([^>]*)\/?>/g)) {
    const tag = m[1], a = attrs(m[2]);
    let d = '';
    if (tag === 'path') d = a.d ?? '';
    else if (tag === 'circle') d = circleToPath(a);
    else if (tag === 'rect') d = rectToPath(a);
    else if (tag === 'line') d = lineToPath(a);
    else if (tag === 'polyline') d = polyToPath(a, false);
    else if (tag === 'polygon') d = polyToPath(a, true);
    if (d) paths.push(d);
  }
  icons[name] = paths;
}

// swift 名称转 Kotlin 标识：kebab-case → camelCase
function kotlinName(n) {
  return n.replace(/-([a-z0-9])/g, (_, c) => c.toUpperCase()).replace(/^([0-9])/, '_\$1');
}

const lines = [];
lines.push('package cn.wait.orbit.cmp.core.ui');
lines.push('');
lines.push('// 本文件由 scripts/gen-icons.mjs 生成，勿手改。图标来源：lucide-static（ISC）。');
lines.push('// 24dp 网格、2px stroke，路径用 Compose PathParser 运行期解析。');
lines.push('enum class OrbitIconName {');
for (const name of Object.keys(icons)) lines.push(`    ${kotlinName(name)},`);
lines.push('}');
lines.push('');
lines.push('internal val OrbitIconPaths: Map<OrbitIconName, List<String>> = mapOf(');
for (const [name, paths] of Object.entries(icons)) {
  lines.push(`    OrbitIconName.${kotlinName(name)} to listOf(`);
  const BS = String.fromCharCode(92);
  for (const p of paths) lines.push('        "' + p.split(BS).join(BS + BS).split('"').join(BS + '"') + '",');
  lines.push('    ),');
}
lines.push(')');
lines.push('');
await writeFile('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/ui/OrbitIconPaths.kt', lines.join('\n'));
console.log('generated', Object.keys(icons).length, 'icons');
