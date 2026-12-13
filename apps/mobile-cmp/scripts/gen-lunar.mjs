// 从 solarlunar 2.0.7（MIT）数据表生成 Kotlin 常量；数据一次生成后入库。
import { writeFile, mkdir } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const dir = './.cache/lunar';
const load = async (name) => (await import(pathToFileURL(`${process.cwd()}/${dir}/${name}.js`).href)).default;
const lunarInfo = await load('lunarInfo');
const lTermInfo = await load('lTermInfo');
const lunarTerm = await load('lunarTerm');
const nStr1 = await load('nStr1');
const nStr2 = await load('nStr2');
const nStr3 = await load('nStr3');
const nStr4 = await load('nStr4');

const BS = String.fromCharCode(92);
const kstr = (s) => '"' + s.split(BS).join(BS + BS).split('"').join(BS + '"') + '"';
const charArray = (arr) => arr.map(c => "'" + c.split(BS).join(BS + BS).split("'").join(BS + "'") + "'").join(', ');

const lines = [];
lines.push('package cn.wait.orbit.cmp.core.lunar');
lines.push('');
lines.push('// 数据来源：solarlunar 2.0.7（MIT，Ajing/JJonline）。由 scripts/gen-lunar.mjs 生成，勿手改。');
lines.push('internal val LUNAR_INFO = intArrayOf(');
for (let i = 0; i < lunarInfo.length; i += 10) {
  lines.push('    ' + lunarInfo.slice(i, i + 10).map(n => '0x' + n.toString(16)).join(', ') + ',');
}
lines.push(')');
lines.push('');
lines.push('internal val LTERM_INFO = arrayOf(');
for (let i = 0; i < lTermInfo.length; i += 6) {
  lines.push('    ' + lTermInfo.slice(i, i + 6).map(kstr).join(', ') + ',');
}
lines.push(')');
lines.push('');
lines.push('internal val LUNAR_TERMS = arrayOf(' + lunarTerm.map(kstr).join(', ') + ')');
lines.push('internal val N_STR1 = charArrayOf(' + charArray(nStr1) + ')');
lines.push('internal val N_STR2 = arrayOf(' + nStr2.map(kstr).join(', ') + ')');
lines.push('internal val N_STR3 = arrayOf(' + nStr3.map(kstr).join(', ') + ')');
lines.push('internal val N_STR4 = arrayOf(' + nStr4.map(kstr).join(', ') + ')');
lines.push('');
await mkdir('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/lunar', { recursive: true });
await writeFile('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/lunar/LunarData.kt', lines.join('\n'));
console.log('lunar data generated:', lunarInfo.length, 'years,', lTermInfo.length, 'term years');
