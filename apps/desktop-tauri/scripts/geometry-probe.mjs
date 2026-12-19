#!/usr/bin/env node
/**
 * Tauri 桌面壳几何探针（Playwright + dist + mock IPC，只读）。
 *
 * 为什么走浏览器：Tauri 壳的几何是 DOM/CSS，不是原生窗口常量；
 * `apps/desktop-gpui/scripts/check-geometry.mjs` 的 8 项是 Argus 基线，
 * 不能拿来断言 Tauri（标题栏 36 vs 48、行高 57 vs 30）。
 *
 * 用法：
 *   VITE_E2E_MOCK=1 pnpm --filter orbit build
 *   node apps/desktop-tauri/scripts/geometry-probe.mjs
 *
 * 退出码：0 = 4 项全部命中；1 = 漂移；2 = 缺 dist/mock 桩。
 */
import { chromium } from '@playwright/test';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const DIST = path.join(ROOT, 'apps/desktop-tauri/dist');
const PORT = 5276;
const EXPECTED = {
  titlebar: 36,
  sidebar: 224,
  row: 57,
  groupHeader: 33,
};

if (!fs.existsSync(path.join(DIST, 'index.html'))) {
  console.error('GEOMETRY_SKIP: 缺 apps/desktop-tauri/dist（先 VITE_E2E_MOCK=1 pnpm --filter orbit build）');
  process.exit(2);
}

const srv = http
  .createServer((req, res) => {
    let p = decodeURIComponent(req.url.split('?')[0]);
    if (p === '/') p = '/index.html';
    const f = path.join(DIST, p);
    if (!f.startsWith(DIST + path.sep)) {
      res.statusCode = 403;
      res.end();
      return;
    }
    if (fs.existsSync(f) && fs.statSync(f).isFile()) {
      res.setHeader(
        'Content-Type',
        f.endsWith('.js') ? 'text/javascript' : f.endsWith('.css') ? 'text/css' : 'text/html',
      );
      res.end(fs.readFileSync(f));
    } else {
      res.setHeader('Content-Type', 'text/html');
      res.end(fs.readFileSync(path.join(DIST, 'index.html')));
    }
  })
  .listen(PORT);

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 832 } });
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await page.waitForTimeout(1500);
  // 种 2 条：一条逾期触发分组头，一条普通行；mock 桩缺失时按 SKIP 处理。
  const seeded = await page.evaluate(() => {
    const m = window.__orbitMock;
    if (!m || !m.db || !Array.isArray(m.db.tasks)) return false;
    const now = Date.now();
    const mk = (i, due) => ({
      id: 900 + i,
      uuid: 'geom-' + i,
      title: '几何探针任务 ' + i,
      description: null,
      project_id: null,
      priority: 0,
      status: 'pending',
      done: 0,
      done_at: null,
      due_date: due,
      start_date: null,
      repeat_after: 0,
      repeat_mode: 0,
      percent_done: 0,
      position: i,
      is_favorite: 0,
      my_day_date: null,
      is_deleted: 0,
      created_at: now,
      updated_at: now,
      deleted_at: null,
      version: 1,
    });
    m.db.tasks.push(mk(0, now - 86_400_000), mk(1, now + 86_400_000));
    m.emitDbChange();
    return true;
  });
  if (!seeded) {
    console.error('GEOMETRY_SKIP: dist 未含 mock IPC 桩（VITE_E2E_MOCK=1）');
    process.exitCode = 2;
    throw new Error('mock missing');
  }
  await page.waitForTimeout(1200);
  const actual = await page.evaluate(() => {
    const px = (el) => (el ? Math.round(el.getBoundingClientRect().height) : 0);
    const width = (el) => (el ? Math.round(el.getBoundingClientRect().width) : 0);
    const title = document.querySelector('.title-bar');
    const sidebar = document.querySelector('aside, [class*="w-56"][class*="border-r"]');
    const row = document.querySelector('[aria-label*="任务："]');
    const header = document.querySelector('[class*="h-[33px]"]');
    return {
      titlebar: px(title),
      sidebar: width(sidebar),
      row: px(row?.closest('[class*="h-[57px]"]') ?? row),
      groupHeader: px(header),
    };
  });
  const bad = Object.entries(EXPECTED).filter(([k, v]) => Math.abs(actual[k] - v) > 1);
  console.log(
    `GEOMETRY ${bad.length ? 'FAIL' : 'OK'} ` +
      Object.entries(EXPECTED)
        .map(([k, v]) => `${k}=${actual[k]}/${v}`)
        .join(' '),
  );
  process.exitCode = bad.length ? 1 : 0;
} finally {
  await browser.close();
  srv.close();
}
