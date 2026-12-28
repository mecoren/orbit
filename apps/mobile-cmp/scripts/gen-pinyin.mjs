#!/usr/bin/env node
/**
 * gen-pinyin.mjs — 从 pinyin crate 的 pinyin-data 文本生成 CMP 汉字拼音表（PinyinData.kt）。
 *
 * 与 Rust 核心 `search_pinyin` 同口径：取首选读音、去声调小写、ü 保留；
 * 覆盖 BMP 汉字区 U+3400..U+9FFF。生成物为压缩 base64（2 字节/码位）+ 音节表。
 *
 * 用法：node scripts/gen-pinyin.mjs --source <path/to/pinyin.txt>
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT = path.join(ROOT, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/core/pinyin/PinyinData.kt');
const argv = process.argv.slice(2);
const sourceIndex = argv.indexOf('--source');
const source = sourceIndex >= 0 ? argv[sourceIndex + 1] : process.env.ORBIT_PINYIN_SOURCE || '';
if (!source) {
  console.error('用法：node scripts/gen-pinyin.mjs --source <pinyin.txt>');
  process.exit(1);
}

const RANGE_START = 0x3400;
const RANGE_END = 0x9fff;
const COUNT = RANGE_END - RANGE_START + 1;

// 声调字母 → 无调字母（plain 风格与 pinyin crate 一致：ü 保留，ê 保留）。
const TONE_MAP = {
  ā: 'a', á: 'a', ǎ: 'a', à: 'a',
  ē: 'e', é: 'e', ě: 'e', è: 'e',
  ī: 'i', í: 'i', ǐ: 'i', ì: 'i',
  ō: 'o', ó: 'o', ǒ: 'o', ò: 'o',
  ū: 'u', ú: 'u', ǔ: 'u', ù: 'u',
  ǖ: 'ü', ǘ: 'ü', ǚ: 'ü', ǜ: 'ü', ü: 'ü',
  ń: 'n', ň: 'n', ǹ: 'n', ḿ: 'm',
  ế: 'ê', ề: 'ê',
};

function plain(raw) {
  let out = '';
  for (const ch of raw) {
    if (TONE_MAP[ch]) out += TONE_MAP[ch];
    else if (/[\u0300-\u036f]/.test(ch)) continue;
    else out += ch;
  }
  return out.toLowerCase();
}

const lines = readFileSync(source, 'utf8').split(/\r?\n/);
const byCode = new Map();
for (const line of lines) {
  const match = line.match(/^U\+([0-9A-Fa-f]+):\s*([^#]+)/);
  if (!match) continue;
  const code = parseInt(match[1], 16);
  if (code < RANGE_START || code > RANGE_END) continue;
  const first = match[2].trim().split(',')[0].trim();
  const value = plain(first);
  if (value) byCode.set(code, value);
}

const syllables = [...new Set(byCode.values())].sort();
const indexOf = new Map(syllables.map((syllable, index) => [syllable, index + 1]));
const bytes = Buffer.alloc(COUNT * 2);
for (let code = RANGE_START; code <= RANGE_END; code++) {
  const py = byCode.get(code);
  const idx = py ? indexOf.get(py) : 0;
  bytes.writeUInt16BE(idx, (code - RANGE_START) * 2);
}
const b64 = bytes.toString('base64');
// 单个 Kotlin 常量池 UTF-8 字符串上限 64KB：按 15k 分块（块内 100 字符换行），
// 运行时再拼接为非 const 的 B64，避免编译期常量折叠超出限制。
const b64Consts = [];
for (let i = 0; i < b64.length; i += 15000) {
  const chunk = b64.slice(i, i + 15000);
  const lines = [];
  for (let j = 0; j < chunk.length; j += 100) lines.push(chunk.slice(j, j + 100));
  const name = `B64_${String(b64Consts.length).padStart(2, '0')}`;
  b64Consts.push({ name, lines });
}
const b64Decls = b64Consts
  .map(
    ({ name, lines }) =>
      `    private const val ${name} =\n${lines
        .map((line, i) => `${i === 0 ? '        ' : '            '}"${line}"${i === lines.length - 1 ? '' : ' +'}`)
        .join('\n')}`,
  )
  .join('\n\n');
const b64Expr = `private val B64 = ${b64Consts.map(({ name }) => name).join(' + ')}`;
const syllablesLines = [];
let syllableLine = '';
for (let i = 0; i < syllables.length; i++) {
  const piece = `${i === 0 ? '' : '\\u0001'}${syllables[i]}`;
  if (syllableLine.length + piece.length > 100) {
    syllablesLines.push(syllableLine);
    syllableLine = piece;
  } else {
    syllableLine += piece;
  }
}
if (syllableLine) syllablesLines.push(syllableLine);
const syllablesExpr = `private const val SYLLABLES_RAW =\n${syllablesLines.map((line, i) => `${i === 0 ? '        ' : '            '}"${line}"${i === syllablesLines.length - 1 ? '' : ' +'}`).join('\n')}`;

const output = `package cn.wait.orbit.cmp.core.pinyin

import cn.wait.orbit.cmp.core.crypto.unb64

/**
 * 汉字拼音表（自动生成，勿手改；生成脚本 scripts/gen-pinyin.mjs）。
 *
 * 数据源：pinyin crate 0.11 随行 pinyin-data 0.15.0（pinyin.txt），与 Rust 核心
 * \`search_pinyin\` 同口径：取汉字首选读音、去声调小写、ü 保留；覆盖 BMP 汉字区
 * U+${RANGE_START.toString(16).toUpperCase()}..U+${RANGE_END.toString(16).toUpperCase()}（${COUNT} 码位）。
 * 重新生成：node scripts/gen-pinyin.mjs --source <pinyin.txt>
 */
internal object PinyinData {
    const val RANGE_START = 0x${RANGE_START.toString(16).toUpperCase()}
    const val CHAR_COUNT = ${COUNT}

    ${syllablesExpr}

    private val SYLLABLES: Array<String> by lazy { SYLLABLES_RAW.split('\\u0001').toTypedArray() }

${b64Decls}

    ${b64Expr}

    /** 码位 → 拼音音节下标（1 起；0 = 表中无拼音）。首次使用解码，常驻约 ${Math.round((COUNT * 4) / 1024)}KB。 */
    val INDICES: IntArray by lazy {
        val bytes = B64.unb64()
        check(bytes.size == CHAR_COUNT * 2) { "pinyin table size mismatch: \${bytes.size}" }
        IntArray(CHAR_COUNT) { i ->
            val hi = bytes[i * 2].toInt() and 0xFF
            val lo = bytes[i * 2 + 1].toInt() and 0xFF
            (hi shl 8) or lo
        }
    }

    fun syllableOf(ch: Char): String? {
        val index = ch.code - RANGE_START
        if (index < 0 || index >= CHAR_COUNT) return null
        val syllableIndex = INDICES[index]
        if (syllableIndex <= 0) return null
        return SYLLABLES[syllableIndex - 1]
    }
}
`;

mkdirSync(path.dirname(OUT), { recursive: true });
writeFileSync(OUT, output);
console.log(
  `[gen-pinyin] 生成 ${path.relative(ROOT, OUT)}：码位 ${COUNT}，已录入 ${byCode.size}，音节 ${syllables.length}，base64 ${b64.length} 字符`,
);
