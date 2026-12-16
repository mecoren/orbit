// 从 lucide-static 拉取复刻所需线性图标（ISC），落 .cache/icons 供生成器使用
import { mkdir, writeFile } from 'node:fs/promises';
const names = [
  'layers','list-todo','calendar-days','layout-grid','bar-chart-3','search','trash-2','settings',
  'plus','ellipsis','chevron-left','chevron-right','chevron-down','check','x','star','sun','bell',
  'flag','tag','folder','inbox','clock','repeat','file-text','message-circle','paperclip','pencil',
  'filter','arrow-up-down','circle','calendar-check','flame','trophy','archive','move-right','list',
  'check-circle-2','circle-dot','calendar','folder-open','folder-closed','layers-2','square-check','link',
  'triangle-alert','send','cloud','calendar-range','calendar-x','grip-vertical','sunrise','lock','lock-open',
];
await mkdir('.cache/icons', { recursive: true });
let ok = 0;
for (const name of names) {
  const url = `https://unpkg.com/lucide-static@latest/icons/${name}.svg`;
  const res = await fetch(url);
  if (!res.ok) { console.error('FAIL', name, res.status); continue; }
  await writeFile(`.cache/icons/${name}.svg`, await res.text());
  ok++;
}
console.log('downloaded', ok, '/', names.length);
