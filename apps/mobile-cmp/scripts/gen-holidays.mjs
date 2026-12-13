// 生成内置节假日快照（来源 NateScarlet/holiday-cn，数据为国务院公告整理）
import { readFileSync, writeFileSync } from 'node:fs';

const years = [2025, 2026];
const entries = [];
for (const year of years) {
  const data = JSON.parse(readFileSync(`.cache/holidays/${year}.json`, 'utf8'));
  for (const day of data.days) entries.push(day);
}
const str = (s) => '"' + s.split(String.fromCharCode(92)).join(String.fromCharCode(92, 92)).split('"').join(String.fromCharCode(92) + '"') + '"';
const lines = [];
lines.push('package cn.wait.orbit.cmp.core.holiday');
lines.push('');
lines.push('// 数据来源：NateScarlet/holiday-cn（国务院节假日公告整理）。由 scripts/gen-holidays.mjs 生成。');
lines.push('// 内置 2025-2026 快照，其余年份可在设置页联网更新并缓存。');
lines.push('import cn.wait.orbit.cmp.data.model.HolidayEntry');
lines.push('');
lines.push('object HolidayData {');
lines.push('    val days: List<HolidayEntry> = listOf(');
for (const e of entries) {
  lines.push(`        HolidayEntry(${str(e.date)}, ${str(e.name)}, ${e.isOffDay}),`);
}
lines.push('    )');
lines.push('}');
writeFileSync('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/holiday/HolidayData.kt', lines.join('\n'));
console.log('holidays generated:', entries.length);
