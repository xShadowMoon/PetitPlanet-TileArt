// 桌面版界面测试：主界面桥接、悬浮蓝图、控制条、编号图。主程序用假的代替。
// 用法：node tests/desktop_ui.mjs（先跑 python desktop/scripts/prepare_dist.py；设 SHOT_DIR 可存截图）
import assert from 'node:assert/strict';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { open } from './cdp.mjs';

const at = p => fileURLToPath(new URL(p, import.meta.url));
const ok = m => console.log('✓', m);
const b = await open({ w: 1200, h: 800 });
const go = async f => { await b.send('Page.navigate', { url: pathToFileURL(at(f)).href }); await b.wait(700); };
const size = (width, height) => b.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
const shot = async n => { if (process.env.SHOT_DIR) await b.shot(`${process.env.SHOT_DIR}/${n}.png`); };
const text = id => b.ev(`return document.getElementById('${id}').textContent`);
const click = s => b.ev(`document.querySelector(${JSON.stringify(s)}).click()`);
const hidden = id => b.ev(`return document.getElementById('${id}').hidden`);
const calls = cmd => b.ev(`return window.__INV.filter(x => x.cmd === '${cmd}').map(x => x.args)`);
const upd = (what, p) => b.ev(`window.__PP_TEST.upd('${what}', ${JSON.stringify(p)})`);
const near = (a, c, e = 1) => assert.ok(Math.abs(a - c) <= e, `${a} 应约等于 ${c}`);

try {
  await go('../index.html');
  assert.ok(await hidden('hdrLandBtn') && await hidden('landEmptyBtn') && await hidden('updBtn'));
  assert.ok(await hidden('openOverlayBtn') && await hidden('hdrOverlayBtn') && await hidden('resumeOverlayBtn'));
  ok('普通网页里不出现桌面版按钮');

  await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `
    window.__INV = []; window.__SENT = [];
    window.__TAURI__ = { event: { listen: () => {}, emit: e => { window.__SENT.push(e); } } };
    window.__TAURI_INTERNALS__ = { invoke: (cmd, args) => { window.__INV.push({ cmd, args: JSON.parse(JSON.stringify(args)) });
      return Promise.resolve(cmd === 'check_update' ? (window.__UPD || { here: '1.5.0', version: null, size: 0 }) : cmd === 'install_update' && window.__BAD ? Promise.reject('连不上网站（12007）') : cmd === 'saved_progress' ? { w: 40, h: 30, correct: 120, total: 900, minutes: 75 } : null); } };` });
  await go('../index.html');
  assert.match(await text('resumeOverlayBtn'), /40×30.*120\/900.*1 小时前/);
  // 软件内更新：没新版只显示版本号；有新版亮起来，点了才下载；失败能重试
  assert.ok(!await hidden('hdrLandBtn') && !await hidden('landEmptyBtn'), '谷地工坊蓝图入口已在桌面版正式开放');
  assert.equal(await text('updBtn'), 'v1.5.0'); await click('#updBtn'); await b.wait(100); assert.equal(await text('updBtn'), '已经是最新版'); assert.equal((await calls('install_update')).length, 0);
  await b.ev(`window.__UPD = { here: '1.5.0', version: '1.6.0', size: 11261440, notes: ['防更新缓存错配', '更省内存'] }; window.__BAD = true`); await click('#updBtn'); await b.wait(100); assert.equal(await text('updBtn'), '更新到 v1.6.0'); assert.match(await b.ev(`return document.getElementById('updBtn').title`), /防更新缓存错配/); await shot('update');
  await click('#updBtn'); await b.wait(100); assert.match(await text('updBtn'), /更新失败/); assert.ok(await b.ev(`return !!document.querySelector('#upMsg a[href*="xbgd.shadowcary.com"]')`), '更新失败应提供手动下载链接'); await b.ev(`window.__BAD = false`); await click('#updBtn'); await b.wait(100); assert.equal((await calls('install_update')).length, 2); assert.match(await text('updBtn'), /重新打开/);
  await go('../index.html');
  ok('软件内更新：没新版不打扰，有新版展示更新要点，失败能重试并给手动下载链接');
  await click('#resumeOverlayBtn'); assert.equal((await calls('resume_overlay')).length, 1);
  await click('#trySampleEmpty'); await b.wait(1000);
  await click('#openOverlayBtn'); await b.wait(400);
  const bp = (await calls('open_overlay'))[0].blueprint;
  assert.equal(bp.cells.length, bp.w * bp.h);
  assert.ok(bp.palette.length > 1 && bp.palette.every(p => p.px.length === 768 && p.tex && p.code && p.name));
  assert.ok(bp.others.length > 5 && bp.others.every(p => p.px.length === 768 && !bp.palette.some(q => q.id === p.id)));
  assert.ok(new Set(bp.palette[0].px).size > 5, '贴图颜色应来自真实贴图，不是一片纯色');
  ok(`主界面把贴图、编号、没用到的砖都传给悬浮蓝图（${bp.w}×${bp.h}，${bp.palette.length} 种）`);

  // 线条画：印花带朝向的图也要传过去
  await click('[data-m=line]'); await b.wait(300);
  await click('[data-lstyle="field"]'); await b.wait(900);
  const field = await b.ev(`const p = window.__PP_BUILD_BLUEPRINT(); return p.stamps ? { n: p.stamps.filter(Boolean).length, bad: p.stamps.filter(s => s && !s.tex.startsWith('data:image/png')).length, codes: p.stamps.filter(Boolean).every(s => p.palette.some(q => q.code === s.code)) } : null`);
  assert.ok(field && field.n > 0 && field.bad === 0 && field.codes);
  ok(`线条画的 ${field.n} 块印花连同朝向一起传过去`);

  // 一张小图，方便数格子：4 列 9 排，两种砖
  const W = 4, H = 9, cells = Array.from({ length: W * H }, (_, i) => i === 3 ? -1 : (i % W < 2 ? 0 : 1));
  const small = { ...bp, w: W, h: H, palette: bp.palette.slice(0, 2), cells, stamps: cells.map((_, i) => i === 3 ? { code: 'Z', name: '直线', rot: 90, tex: bp.palette[0].tex } : null) };
  const st = cells.map((c, i) => c < 0 ? 0 : i === 0 ? 1 : i === 1 ? 2 : i === 2 ? 4 : 0);
  const view = { mode: 'build', visible: true, opacity: 0.6, filter: 'all', row: 0, color: 0, show_codes: true, verify: true, follow: true, loose: 1, slice_on: false, slice_start: 0, slice_size: 5, slice_col: 0, slice_w: 26, recordable: false, legend: true, snapped: true };
  const m = [60, 0, 200, 0, 60, 100, 0, 0, 1];
  const progress = { statuses: st, detected: st.map(s => s === 2 ? -2 : -1), other: st.map(s => s === 2 ? '碎石路' : null), total: 35, correct: 1, wrong: 1, unsure: 1, left: [16, 17] };
  const snap = (v = {}, o = {}) => ({ blueprint: small, view: { ...view, ...v }, pose: { m, st: 'ok', rev: 1 }, progress, msg: { text: '', kind: 'info' }, ...o });

  await go('../desktop/dist/overlay.html');
  await upd('snapshot', snap()); await b.wait(300);
  const alpha = (id, x, y) => b.ev(`const C = window.__PP_OVERLAY.C, c = document.getElementById('${id}'); return [...c.getContext('2d').getImageData(${x} * C | 0, ${y} * C | 0, 1, 1).data]`);
  assert.equal((await alpha('tiles', 0.5, 0.25))[3], 0, '铺对的格子不该再盖贴图');
  assert.ok((await alpha('tiles', 0.5, 1.2))[3] > 200, '没铺的格子要显示贴图');
  const red = await alpha('marks', 1.055, 0.5); assert.ok(red[0] > 200 && red[1] < 90, '铺错的要有红框');
  await shot('overlay'); ok('悬浮蓝图：铺对的露出真砖、铺错的红框、没铺的显示贴图');
  const box = await b.ev(`const r = document.getElementById('tiles').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]`);
  [200, 100, 240, 540].forEach((v, i) => near(box[i], v));
  ok('蓝图准确落在给定的格子位置上');

  await upd('cursor', [1, 0]); assert.match(await text('tip'), /铺错了，换成 A.*碎石路.*第 1 排/);
  await upd('cursor', [0, 0]); assert.match(await text('tip'), /铺对了/);
  await upd('cursor', [2, 4]); assert.match(await text('tip'), /铺 B.*往右连着 2 块.*还差 17 块.*第 5 排 · 左起第 3 格/);
  await upd('cursor', [3, 0]); assert.match(await text('tip'), /Z 直线（转 90°）/);
  ok('指着哪格就提示该铺什么、铺错成了什么');

  await upd('view', { ...snap({ slice_on: true, slice_start: 4 }), }); await b.wait(100);
  const b2 = await b.ev(`const r = document.getElementById('tiles').getBoundingClientRect(); return [r.top, r.height]`);
  near(b2[0], 340); near(b2[1], 300); ok('切换分块不变形、每格还在原来的位置');
  const far = snap(); far.pose = { m: [60, 0, 5000, 0, 60, 100, 0, 0, 1], st: 'ok', rev: 1 };
  await upd('view', far);
  assert.ok(await b.ev(`return !document.getElementById('arrow').classList.contains('off')`)); ok('蓝图在画面外时用箭头指方向');
  await upd('view', snap({}, { pose: { m, st: 'lost', rev: 1 } })); assert.match(await text('pill'), /跟丢/);
  await upd('view', snap({}, { pose: { m, st: 'paused', rev: 1 } }));
  assert.ok(await b.ev(`return document.getElementById('stage').classList.contains('off')`)); ok('跟丢有提示，切到别的窗口自动收起');

  const drag = async (x0, y0, x1, y1) => {
    await b.mouse('mousePressed', x0, y0, { buttons: 1 });
    await b.mouse('mouseMoved', (x0 + x1) / 2, (y0 + y1) / 2, { buttons: 1 });
    await b.mouse('mouseMoved', x1, y1, { buttons: 1 }); await b.mouse('mouseReleased', x1, y1); await b.wait(150);
  };
  await upd('snapshot', snap({ mode: 'place' }));
  await drag(300, 300, 425, 235);
  const sum = (await calls('shift_cells')).reduce((a, c) => [a[0] + c.dx, a[1] + c.dy], [0, 0]);
  assert.deepEqual(sum, [2, -1]); assert.equal((await calls('set_pose')).length, 0);
  near(await b.ev(`return window.__PP_TEST.S.pose.m[2]`), 320);
  await upd('pose', { m, st: 'ok', rev: 1 }); near(await b.ev(`return window.__PP_TEST.S.pose.m[2]`), 320);
  ok('贴住格子后按整格挪，迟到的旧位置不会让蓝图跳回去');
  await go('../desktop/dist/overlay.html');
  await upd('snapshot', snap({ mode: 'place', snapped: false }));
  await drag(200, 100, 180, 90);
  const c4 = (await calls('set_pose')).at(-1).m, p4 = [(c4[2]) / c4[8], c4[5] / c4[8]]; near(p4[0], 180); near(p4[1], 90);
  near((c4[0] * 4 + c4[1] * 9 + c4[2]) / (c4[6] * 4 + c4[7] * 9 + c4[8]), 440); assert.equal((await calls('snap_now')).length, 0);
  ok('可以拖四角手动对，拖的时候不会被自动吸附抢走');
  await go('../desktop/dist/overlay.html');
  await upd('snapshot', snap({ mode: 'place', snapped: false })); await drag(300, 300, 340, 320);
  assert.equal((await calls('snap_now')).length, 1); ok('随手拖到附近，松手自动贴格子');
  await go('../desktop/dist/overlay.html');
  await upd('snapshot', snap({ mode: 'place', snapped: false, follow: false })); await drag(300, 300, 340, 320);
  assert.equal((await calls('snap_now')).length, 0); ok('固定蓝图后拖动松手不会自动乱贴');

  // 正在找格子：鼠标归游戏，蓝图淡下去别挡着绿框，黄点先收起来
  const dim = () => b.ev(`return document.getElementById('stage').classList.contains('dim')`), dots = () => b.ev(`return document.querySelectorAll('.hd').length`), pilled = () => b.ev(`return !document.getElementById('pill').classList.contains('off')`);
  await upd('snapshot', snap({ mode: 'place', snapped: false, looking: true }));
  assert.ok(await dim() && await pilled()); assert.equal(await dots(), 0); assert.match(await text('pill'), /正在找.*鼠标放到要铺的空地上/s); await shot('looking');
  await upd('view', snap({ mode: 'build', snapped: false, looking: true })); assert.ok(!await dim() && !await pilled(), '开始铺砖以后边铺边找，不挡着');
  await upd('view', snap({ mode: 'place', snapped: true, looking: false })); assert.ok(!await dim() && !await pilled());
  await upd('view', snap({ mode: 'place', snapped: false, looking: false })); assert.equal(await dots(), 4);
  ok('找格子时蓝图变淡、提示把鼠标放到空地上，找到或改成手动就恢复');

  await size(860, 420);
  await go('../desktop/dist/dock.html'); await b.ev(`localStorage.setItem('pp_roll', '0')`);
  await upd('snapshot', snap({ mode: 'place', snapped: false })); assert.match(await text('hint'), /贴合格子/); assert.equal(await hidden('rowBuild'), true);
  await click('#corners'); assert.equal((await calls('stop_looking')).length, 1); await upd('view', snap({ mode: 'place', snapped: false, looking: true })); assert.match(await text('hint'), /正在找/);
  await upd('snapshot', snap({ slice_on: true })); assert.match(await text('hint'), /1 块铺错/); assert.match(await text('score'), /1\/35.*1.*1/); assert.equal(await hidden('rowPlace'), true);
  assert.match(await text('sTxt'), /第 1 块 \/ 共 2 块/);
  await click('#sD'); assert.equal((await calls('update_view')).at(-1).patch.slice_start, 4); assert.match(await b.ev(`return document.getElementById('sTxt').title`), /5～9 排/); assert.equal(await hidden('sL'), true);
  await click('[data-f=row]'); assert.deepEqual((await calls('update_view')).at(-1).patch, { filter: 'row', row: 4 }); assert.match(await text('runs'), /A×2B×2/);
  await click('[data-f=color]'); await click('#next'); assert.equal((await calls('update_view')).at(-1).patch.color, 1); assert.match(await text('nowTxt'), /还差 17 块/);
  await shot('dock');
  await click('#build'); assert.equal((await calls('update_view')).at(-1).patch.mode, 'build');
  await click('#score'); assert.ok((await b.ev(`return window.__SENT`)).includes('bp-flash'));
  await click('#moreBtn'); assert.equal(await hidden('more'), false); await shot('dock_more');
  // 录屏能拍到蓝图：新系统照样查对错，旧系统说明会停
  await upd('snapshot', snap({ recordable: true, solo: true })); assert.equal(await hidden('score'), false); assert.equal(await hidden('recNote'), true);
  await upd('snapshot', snap({ recordable: true, solo: false })); assert.equal(await hidden('score'), true); assert.equal(await hidden('recNote'), false);
  await upd('snapshot', snap({ slice_on: true }));
  await click('[data-l="1.4"]'); assert.equal((await calls('update_view')).at(-1).patch.loose, 1.4);
  // 快捷键默认带 Ctrl，可以换成单按，换了界面上写的键也跟着变
  assert.equal(await text('kF7'), 'Ctrl+F7'); assert.equal(await text('kF9'), 'Ctrl+F9'); assert.match(await text('f8'), /Ctrl\+F8/); assert.match(await text('hide'), /Ctrl\+F10/);
  await click('[data-v="plain_hotkeys"]'); assert.equal((await calls('update_view')).at(-1).patch.plain_hotkeys, true);
  assert.equal(await text('kF7'), 'F7'); assert.equal(await text('kF9'), 'F9'); assert.match(await text('f8'), /：F8/); assert.match(await text('hide'), /[^+]F10/);
  await click('[data-v="plain_hotkeys"]'); assert.equal((await calls('update_view')).at(-1).patch.plain_hotkeys, false); assert.equal(await text('kF7'), 'Ctrl+F7');
  await click('#clear'); assert.equal((await calls('clear_progress')).length, 0); await click('#clear'); assert.equal((await calls('clear_progress')).length, 1);
  await click('#hide'); assert.match(await text('hint'), /藏起来了/);
  // ✕ 先问清楚，不会直接把蓝图关掉
  await click('#close'); assert.equal(await hidden('rowClose'), false); assert.equal((await calls('close_overlay')).length, 0); await shot('dock_close');
  await click('#stay'); assert.equal(await hidden('rowClose'), true);
  await click('#close'); await click('#closeOnly'); assert.equal((await calls('close_overlay')).length, 1); assert.equal(await hidden('rowClose'), true); assert.equal((await calls('quit_app')).length, 0);
  await click('#close'); await click('#quit'); assert.equal((await calls('quit_app')).length, 1); await click('#stay');
  assert.equal(await b.ev(`return document.documentElement.scrollWidth > innerWidth`), false);
  ok('控制条：说明随状态变化，分块/一排一排/一种一种、清空要点两次、✕ 二选一都正常');


  // 鼠标移开缩成一小条，移上来再展开
  {
    const last = async () => { const r = (await calls('resize_panel')).at(-1); return [r.width, r.height]; }, mini = () => b.ev(`return document.getElementById('root').classList.contains('mini')`), move = (x, y) => b.mouse('mouseMoved', x, y);
    const leave = () => b.ev(`document.documentElement.dispatchEvent(new MouseEvent('mouseleave'))`), seen = id => b.ev(`return !!document.getElementById('${id}').offsetWidth`);
    await move(850, 410); await go('../desktop/dist/dock.html'); await b.ev(`localStorage.removeItem('pp_roll')`); await go('../desktop/dist/dock.html');
    await upd('snapshot', snap({ slice_on: true })); await b.wait(200); assert.equal(await mini(), false, '刚打开先展开几秒'); const full = await last();
    await move(200, 20); await b.wait(200); await leave(); await b.wait(750); assert.equal(await mini(), true); const small = await last(); await shot('dock_mini');
    assert.ok(full[0] <= 540 && full[1] <= 120, `展开 ${full}`); assert.ok(small[0] <= 230 && small[1] <= 34, `缩小 ${small}`); assert.match(await text('miniTxt'), /1\/35.*第 1\/2 块/);
    await move(50, 10); await b.wait(250); assert.equal(await mini(), false); assert.ok(await seen('build')); assert.deepEqual(await last(), full);
    // 一排一排铺要看着单子铺，缩小了单子也在；出了事也要说
    await upd('view', { view: { ...view, filter: 'row' }, pose: snap().pose, msg: { text: '', kind: 'info' } }); await leave(); await b.wait(750); assert.match(await text('miniMore'), /A×2B×1/); assert.ok(await seen('miniMore')); await shot('dock_mini_row');
    await upd('view', { view, pose: { ...snap().pose, st: 'lost' }, msg: { text: '', kind: 'info' } }); await b.wait(150); assert.match(await text('miniMore'), /跟丢了/); await shot('dock_mini_lost');
    await upd('view', { view, pose: snap().pose, msg: { text: '', kind: 'info' } }); await b.wait(100); assert.ok(!await seen('miniMore'));
    // 摆位置时按钮都要用，不缩；在问要不要退出时也不缩
    await upd('view', { view: { ...view, mode: 'place' }, pose: snap().pose, msg: { text: '', kind: 'info' } }); assert.equal(await mini(), false); await leave(); await b.wait(750); assert.equal(await mini(), false); await shot('dock_place');
    await upd('snapshot', snap()); await click('#close'); await leave(); await b.wait(750); assert.equal(await mini(), false); await click('#stay');
    await b.wait(100); await click('#moreBtn'); await shot('dock_more2'); await click('#roll'); await b.wait(750); assert.equal(await mini(), false, '不想缩可以关'); await b.ev(`localStorage.setItem('pp_roll', '0')`);
    ok(`铺砖时菜单自动缩成一小条：展开 ${full.join('×')}，缩小 ${small.join('×')}`);
  }

  // 特别大的图：左右也要分块
  const W2 = 64, H2 = 40, big = { ...small, w: W2, h: H2, cells: Array.from({ length: W2 * H2 }, (_, i) => i % 2), stamps: null };
  const wide = { ...snap({ slice_on: true, slice_size: 12, slice_w: 26 }), blueprint: big, progress: { ...progress, statuses: Array(W2 * H2).fill(0), detected: [], other: [], total: W2 * H2 } };
  await size(860, 520);
  await upd('snapshot', wide); assert.match(await text('sTxt'), /第 1 块 \/ 共 12 块/);
  await click('#sR'); assert.equal((await calls('update_view')).at(-1).patch.slice_col, 25); assert.match(await text('sTxt'), /第 2 块/);
  await click('#mapBtn'); await b.wait(100); await shot('dock_map');
  const mr = await b.ev(`const r = document.getElementById('map').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]`);
  await b.mouse('mousePressed', mr[0] + mr[2] * 0.95, mr[1] + mr[3] * 0.95); await b.mouse('mouseReleased', mr[0] + mr[2] * 0.95, mr[1] + mr[3] * 0.95); await b.wait(100);
  assert.match(await text('sTxt'), /第 12 块/);
  await upd('pose', { m: [40, 0, 3000, 0, 40, -1100, 0, 0, 1], st: 'ok', rev: 90 }); assert.match(await text('hint'), /画面右方外面/);
  await upd('pose', { m: [40, 0, -5000, 0, 40, -6000, 0, 0, 1], st: 'ok', rev: 91 }); assert.match(await text('hint'), /画面左上方外面/);
  await upd('pose', { m: [10, 0, -300, 0, 10, -200, 0, 0, 1], st: 'ok', rev: 92 }); assert.doesNotMatch(await text('hint'), /外面/);
  const done = wide.progress.statuses.map(() => 1); await upd('progress', { ...wide.progress, statuses: done, correct: 5 }); assert.match(await text('hint'), /这一块铺完了/);
  await size(1200, 800); await go('../desktop/dist/overlay.html');
  await upd('snapshot', { ...wide, view: { ...wide.view, slice_col: 25 }, pose: { m: [30, 0, -600, 0, 30, 100, 0, 0, 1], st: 'ok', rev: 1 } });
  const wb = await b.ev(`const r = document.getElementById('tiles').getBoundingClientRect(); return [r.left, r.width]`); near(wb[0], 150); near(wb[1], 780);
  ok('很宽的图左右也自动分块：四个方向换块、全图点着跳、每块位置不变');

  await size(260, 470);
  await go('../desktop/dist/legend.html');
  await upd('snapshot', snap()); assert.match(await text('list'), /A.*还差 16 块.*B.*还差 17 块/); await shot('legend');
  await click('#list button:nth-child(2)'); assert.deepEqual((await calls('update_view')).at(-1).patch, { filter: 'color', color: 1 });
  await click('#list button:nth-child(2)'); assert.deepEqual((await calls('update_view')).at(-1).patch, { filter: 'all' });
  await upd('cursor', [2, 2]); assert.equal(await b.ev(`return document.querySelector('.here').dataset.i`), '1');
  {
    const pal = Array.from({ length: 24 }, (_, i) => ({ ...small.palette[i % 2], id: 'k' + i, code: String.fromCharCode(65 + i) }));
    await b.ev(`localStorage.removeItem('pp_roll')`);
    for (const [n, p] of [['legend_mini', small.palette], ['legend_mini24', pal]]) {
      await size(260, 470); await go('../desktop/dist/legend.html'); await upd('snapshot', { ...snap(), blueprint: { ...small, palette: p } });
      await b.mouse('mouseMoved', 50, 50); await b.wait(200); await b.ev(`document.documentElement.dispatchEvent(new MouseEvent('mouseleave'))`); await b.wait(750); await shot(n);
      const r = (await calls('resize_panel')).at(-1); assert.ok(r.width <= (p.length > 2 ? 175 : 62) && r.height <= 290, `${n} ${r.width}×${r.height}`);
      assert.equal(await b.ev(`const r = document.getElementById('root').getBoundingClientRect(); return [...document.querySelectorAll('#list i')].every(e => { const q = e.getBoundingClientRect(); return q.width > 5 && q.right <= r.right && q.bottom <= r.bottom; })`), true);
    }
    await b.ev(`localStorage.setItem('pp_roll', '0')`);
  }
  ok('编号图：编号、贴图、名字、还差几块，点一种只看它，指着的砖会亮框');

  // ---- 别的窗口、跟丢、固定、放大文字 ----
  {
    await size(1200, 800); await go('../desktop/dist/overlay.html');
    const cs = k => b.ev(`return getComputedStyle(document.getElementById('stage')).${k}`), at0 = (x, y) => b.ev(`const s = document.getElementById('stage'); s.style.pointerEvents = 'auto'; const e = document.elementFromPoint(${x}, ${y}); return !!e && (e === s || s.contains(e))`);
    const p0 = snap().pose; assert.ok((await calls('page_scale')).length > 0);
    await upd('snapshot', snap()); assert.equal(await cs('clipPath'), 'none');
    // 两个互相叠着的窗口：盖住的地方都不画，露出来的照画
    await upd('pose', { ...p0, holes: [[100, 100, 300, 200], [300, 200, 300, 200]] }); await b.wait(60);
    assert.deepEqual([await at0(150, 150), await at0(350, 250), await at0(500, 350), await at0(700, 300), await at0(500, 150)], [false, false, false, true, true]); await shot('holes');
    await upd('pose', { ...p0, st: 'lost', holes: [] }); await b.wait(250); assert.ok(+await cs('opacity') >= 0.5, '跟丢了也要看得见'); assert.equal(await cs('clipPath'), 'none');
    await upd('view', { view: { ...view, follow: false }, pose: { ...p0, st: 'moved' }, msg: { text: '', kind: 'info' } }); await b.wait(250); assert.equal(await cs('opacity'), '1');
    await upd('cursor', [2, 2]); assert.ok(!await b.ev(`return document.getElementById('tip').classList.contains('off')`));
    ok('别的窗口只挡住它自己那一块；跟丢了、固定着动镜头，蓝图都不会不见');

    await size(860, 640); await b.ev(`localStorage.removeItem('pp_pin')`); await go('../desktop/dist/dock.html'); await upd('snapshot', snap()); assert.equal(await text('pin'), '固定蓝图');
    await click('#pin'); assert.deepEqual((await calls('update_view')).at(-1).patch, { follow: false }); assert.equal(await text('pin'), '已固定'); await shot('dock_pin');
    await upd('view', { view: { ...view, follow: false, snapped: true }, pose: { ...p0, st: 'moved' }, msg: { text: '', kind: 'info' } }); assert.match(await text('hint'), /固定着.*转回去/);
    await go('../desktop/dist/dock.html'); await upd('snapshot', snap()); assert.deepEqual((await calls('update_view')).at(-1).patch, { follow: false }, '下次打开还是固定的');
    await click('#pin'); assert.deepEqual((await calls('update_view')).at(-1).patch, { follow: true });
    // 系统把文字调大 1.5 倍：报的是屏幕像素，窗口才够大；屏幕窄放不下就缩小
    for (const [w, k] of [[1280, 1.5], [600, 2]]) {
      await b.send('Emulation.setDeviceMetricsOverride', { width: 860, height: 640, deviceScaleFactor: k, mobile: false, screenWidth: w, screenHeight: 700 });
      await go('../desktop/dist/dock.html'); await upd('snapshot', snap()); await b.wait(150);
      const r = (await calls('resize_panel')).at(-1), q = await b.ev(`const r = document.getElementById('root').getBoundingClientRect(), a = document.getElementById('close').getBoundingClientRect(); return [r.width, r.height, a.right]`);
      near(r.width, q[0] * k, 2); near(r.height, q[1] * k, 2); assert.ok(q[0] <= w && q[2] <= q[0], `${w}：${q}`);
    }
    ok('控制条：固定蓝图记得住；文字调大、屏幕窄，按钮都显示得全');
  }

  // ---- 地形投影 ----
  {
    await size(1200, 800); await b.ev(`localStorage.setItem('pt_labs', '1')`); await go('../index.html');
    assert.ok(!await hidden('hdrLandBtn') && !await hidden('landEmptyBtn'));
    const N = 169 * 140, save = c => JSON.stringify({ cells: c, metadata: { savedAt: '2026-12-25T08:00:00Z' } });
    // 现在：全是第 3 层；想改成：前 2 格垫到第 5 层，1 格挖到第 2 层，1 格挖成水，1 格是斜切角（看 B 几）
    const read = await b.ev(`const L = window.__PP_LAND, a = L.parseLand(${JSON.stringify(save(`${N}*t1:2`))}), c = L.parseLand(${JSON.stringify(save(`2*t1:4,t1:1:x,t2:2,t1:3:P:B2,_,${N - 6}*t1:2`))});
      const bad = ['x', '{}', '{"img":"a"}', '{"cells":"3*t1:2"}', '{"cells":"${N}*t9:z"}'].map(t => { try { L.parseLand(t); return ''; } catch (e) { return e.message; } });
      return { head: c.cells.slice(0, 8), n: L.diffLand(a.cells, c.cells), bad }`);
    assert.equal(read.head, '441c2022'); assert.deepEqual(read.n, { up: 2, down: 2, water: 1, all: 5 });
    assert.ok(read.bad.every(Boolean) && /工程/.test(read.bad[2]) && /大小/.test(read.bad[3]));
    const drop = (k, name, body) => b.ev(`const f = document.getElementById('landFile_${k}'), d = new DataTransfer(); d.items.add(new File([${JSON.stringify(body)}], '${name}')); f.files = d.files; f.dispatchEvent(new Event('change'))`);
    // 没有「现在的地形」：用自带的原始地形，只选一份就能开始
    const home = await b.ev(`const h = window.__PP_LAND.homeLand(); return { n: h.cells.length, ok: /^[0-9a-j]+$/.test(h.cells), water: (h.cells.match(/[a-j]/g) || []).length }`);
    assert.deepEqual(home, { n: N, ok: true, water: 872 });
    await click('#hdrLandBtn'); assert.match(await text('landName_now'), /原来的样子/); assert.ok(!await hidden('landRough'));
    await drop('goal', '设计.json', JSON.stringify({ cells: `${N}*t1:2`, templateId: 'other' })); await b.wait(150); assert.match(await text('landSum'), /只有豆豆星/); assert.ok(await b.ev(`return document.getElementById('landGo').disabled`));
    await drop('goal', '设计.json', JSON.stringify({ cells: `${N}*t1:2`, templateId: 'hexia' })); await b.wait(150); assert.match(await text('landSum'), /一共要改/); await shot('land_home');
    await click('#landGo'); await b.wait(150); { const t = (await calls('open_overlay'))[0].blueprint.terrain; assert.equal(t.rough, true); assert.equal(t.area.length, N); assert.ok([...t.area].every((c, i) => c === '1' ? t.goal[i] === '2' : t.goal[i] === t.now[i]), '虚线外面改不了，不能算进去'); }
    // 全岛铲平：虚线以内全是选的那一层，外面不动，水都没了；换层数马上跟着变
    await click('#hdrLandBtn'); await click('#landFlat'); assert.match(await text('landName_now'), /铲平.*第 1 层/); assert.match(await text('landSum'), /跳过/); await shot('land_flat');
    await b.ev(`const s = document.getElementById('landFlatTo'); s.value = '2'; s.dispatchEvent(new Event('change'))`); assert.match(await text('landName_now'), /第 3 层/); assert.match(await text('landRough'), /挖到第 3 层/);
    const fl = await b.ev(`const a = window.__PP_LAND.homeArea(), f = window.__PP_LAND.flatLand(1).cells; return [f === a, a.length, a.replace(/0/g, '').length, [...new Set(window.__PP_LAND.flatLand(0).cells)].join('')]`); assert.deepEqual(fl, [true, N, 16057, '0']);
    // 以前版本存下来的「铲平」把第 1 层当沙滩，打开时换成新的
    await b.ev(`localStorage.setItem('pt_land', JSON.stringify({ now: { w: 169, h: 140, cells: '1'.repeat(${N}), rough: true, flat: 1, name: '旧' }, goal: null }))`); await go('../index.html'); await click('#hdrLandBtn'); assert.match(await text('landName_now'), /铲平.*第 1 层/);
    await click('#landHome'); assert.match(await text('landName_now'), /原来的样子/);
    await b.ev(`window.__INV = []; localStorage.removeItem('pt_land')`);
    await go('../index.html');
    ok('没有「现在的地形」也能开始：自带豆豆星原始地形，也能从全岛铲平开始');
    await click('#hdrLandBtn'); await drop('now', '现在.json', save(`${N}*t1:2`)); await b.wait(150);
    assert.ok(await b.ev(`return document.getElementById('landGo').disabled`)); assert.ok(await hidden('landRough'));
    await drop('goal', '坏的.json', '{}'); await b.wait(150); assert.match(await text('landErr'), /坏的.*不是谷地工坊/);
    await drop('goal', '目标.json', save(`2*t1:4,t1:1,t2:2,${N - 4}*t1:2`)); await b.wait(150);
    assert.match(await text('landSum'), /一共要改 4 格：垫高 2 格.*挖低 1 格.*水有变化 1 格/); assert.ok(await hidden('landErr')); assert.ok(await b.ev(`return document.getElementById('landGo').getBoundingClientRect().bottom < innerHeight - 20`), '按钮要在屏幕里'); await shot('land_modal');
    await click('#landSwap'); await b.wait(100); assert.match(await text('landSum'), /垫高 1 格.*挖低 2 格/); await click('#landSwap');
    await click('#landGo'); await b.wait(150);
    const lb = (await calls('open_overlay'))[0].blueprint; assert.equal(lb.terrain.goal.slice(0, 5), '441c2'); assert.equal(lb.terrain.rough, undefined); assert.equal(lb.cells.length, N); assert.ok(!lb.palette.length);
    await go('../index.html'); await click('#hdrLandBtn'); assert.match(await text('landName_goal'), /目标/);
    ok('两份工坊存档：读得对、比得对，坏文件说清楚原因，下次打开还记得');

    // 8×6 的小岛：平地第 3 层；两格垫两层，一格挖一层，一格挖成水
    const tw = 8, th = 6, now = '2'.repeat(48), put = (s, o) => [...s].map((c, i) => o[i] ?? c).join('');
    const goal = put(now, { 18: '4', 19: '4', 21: '1', 29: 'c' }), f = 1.98 * 800, D = 20, p = 0.9, sp = Math.sin(p), cp = Math.cos(p);
    // 俯角 52 度，正对 (4,3)
    const H3 = [600 * 0 + f, -600 * cp, 600 * (D + 3 * cp) - 4 * f, 0, f * sp - 400 * cp, 400 * (D + 3 * cp) - 3 * f * sp, 0, -cp, D + 3 * cp].map(v => v / (D + 3 * cp));
    const lp = { m: H3, eye: [600, 400, f], base: 2, st: 'ok', rev: 1 };
    const land = (v = {}, ground = now) => ({ blueprint: { v: 1, w: tw, h: th, palette: [], cells: Array(48).fill(-1), terrain: { now, goal } }, view: { ...view, terrain: true, part: 'auto', half: true, ...v }, pose: lp,
      progress: { statuses: [], detected: [], other: [], left: [], total: 4, correct: 0, wrong: 0, unsure: 0, ground }, msg: { text: '', kind: 'info' } });
    const ink = (x, y) => b.ev(`const c = document.getElementById('land'), k = devicePixelRatio; return [...c.getContext('2d').getImageData(${x} * k | 0, ${y} * k | 0, 1, 1).data]`);
    const spot = (x, y, l) => b.ev(`return TR.put(TR.lens(window.__PP_TEST.S.pose), ${x}, ${y}, ${l})`);
    await go('../desktop/dist/overlay.html');
    await upd('snapshot', land({ part: 'all' })); await b.wait(200); await shot('land_all');
    const c1 = await spot(2.5, 2.2, 4), c2 = await spot(5.5, 2.15, 2), c3 = await spot(5.5, 3.2, 2), c4 = await spot(1.5, 4.5, 2);
    const blue = await ink(...c1), red = await ink(...c2), cyan = await ink(...c3);
    assert.ok(blue[2] > blue[0] + 80 && red[0] > red[2] + 80 && cyan[1] > cyan[0] + 80, `${blue} ${red} ${cyan}`); assert.equal((await ink(...c4))[3], 0, '不用改的地方不画');
    await upd('snapshot', land()); await b.wait(100);
    assert.ok((await ink(...c2))[3] > 0); assert.equal((await ink(...c1))[3], 0, '还没轮到的步骤不显示');
    ok('立体投影：垫高是蓝方块、挖低是红坑、水是青色；一步一步来时只亮当前这步');

    // 可改范围的虚线：画在范围的边上，摆位置和改的时候都看得到
    const zone = Array.from({ length: 48 }, (_, i) => i % tw > 0 && i % tw < 7 && i >= tw && i < 40 ? '1' : '0').join('');
    { const z = land({ mode: 'place', part: 'all' }); z.blueprint.terrain = { now, goal, area: zone }; await upd('snapshot', z); await b.wait(150); await shot('land_zone');
      const y = await ink(...await spot(1, 3.57, 2)); assert.ok(y[0] > 200 && y[1] > 180 && y[2] < 160 && y[3] > 200, `虚线该是黄的：${y}`);
      assert.equal(await b.ev(`return TR.load(window.__PP_TEST.S.bp).rim.length`), 20); await upd('snapshot', land({ part: 'all' })); await b.wait(100); assert.equal((await ink(...await spot(1, 3.57, 2)))[3], 0); }
    ok('游戏里能改地形的范围，用同样的虚线画出来');

    // F6 标一格、按住划过去、标一整片、再按退回
    const last = async () => (await calls('set_ground')).at(-1).cells;
    await upd('cursor', [5, 2]); assert.match(await text('tip'), /往下挖 1 层.*现在第 3 层.*第 2 层/);
    await upd('mark', [true, false]); await upd('mark', [false, false]); assert.deepEqual(await last(), [[21, 49]]);
    await upd('snapshot', land({}, put(now, { 21: '1' }))); await upd('cursor', [2, 2]);
    assert.match(await text('tip'), /垫到第 4 层/);
    await upd('mark', [true, true]); await upd('mark', [false, true]); assert.deepEqual((await last()).sort(), [[18, 51], [19, 51]]);
    const before = (await calls('set_ground')).length; await upd('mark', [true, false]); await upd('cursor', [3, 2]); await upd('mark', [false, false]);
    const swept = (await calls('set_ground')).slice(before).flatMap(a => a.cells).map(c => c[0]); assert.ok(swept.includes(18) && swept.includes(19));
    await upd('snapshot', land({ part: 'down1' }, put(now, { 21: '1' }))); await upd('cursor', [5, 2]); await upd('mark', [true, false]); await upd('mark', [false, false]);
    assert.deepEqual(await last(), [[21, 50]]);
    const cnt = (await calls('set_ground')).length; await upd('cursor', [0, 0]); await upd('mark', [true, false]); await upd('mark', [false, false]); assert.equal((await calls('set_ground')).length, cnt, '不用改的格子按了没反应');
    ok('按 F6 标一格、划过去一路标、标一整片，标错了再按一次退回');

    await upd('snapshot', land({ mode: 'place' })); await b.wait(100); assert.ok(await b.ev(`return document.getElementById('tip').classList.contains('off')`));
    await b.mouse('mousePressed', 600, 400); await b.mouse('mouseMoved', 700, 400); await b.mouse('mouseReleased', 700, 400); await b.wait(100);
    assert.ok((await calls('shift_cells')).length > 0); ok('摆位置时能直接拖着蓝图走');

    await size(860, 640); await go('../desktop/dist/dock.html');
    await upd('snapshot', land({ mode: 'place', snapped: true })); await b.wait(150); await shot('land_dock_place');
    assert.ok(await hidden('corners') && await hidden('legend') && !await hidden('half') && !await hidden('rowMap')); assert.match(await text('hint'), /全图上你现在的位置/);
    { const fb = land({ mode: 'place', snapped: true }); fb.blueprint.terrain = { now: '0022200022' + '2'.repeat(38), goal, rough: true }; await upd('snapshot', fb); assert.match(await text('hint'), /走到海边/); await upd('snapshot', land({ mode: 'place', snapped: true })); }
    { const z = land({ mode: 'place', snapped: true }); z.blueprint.terrain = { now, goal, area: zone }; await upd('snapshot', z); assert.match(await text('hint'), /黄色虚线和游戏里的虚线重合/); await shot('land_dock_zone'); await upd('snapshot', land({ mode: 'place', snapped: true })); }
    await click('#bP'); assert.deepEqual((await calls('update_view')).at(-1).patch, { base: 3 });
    const lm = await b.ev(`const r = document.getElementById('map').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]`);
    await b.mouse('mousePressed', lm[0] + lm[2] * 0.5 + 2, lm[1] + lm[3] * 0.5 + 2); await b.mouse('mouseReleased', lm[0] + lm[2] * 0.5 + 2, lm[1] + lm[3] * 0.5 + 2); await b.wait(100);
    assert.deepEqual((await calls('jump_to')).at(-1), { x: 4.5, y: 3.5 });
    await upd('view', { view: land().view, pose: lp, msg: { text: '', kind: 'info' } }); await upd('snapshot', land()); await b.wait(150); await shot('land_dock');
    assert.match(await text('nowTxt'), /挖低到第 2 层.*第 1 步 \/ 共 4 步 · 还差 1 格/); assert.ok(await hidden('slice'));
    await click('#next'); assert.deepEqual((await calls('update_view')).at(-1).patch, { part: 'up3' });
    await click('#allDone'); assert.equal((await calls('set_ground')).length, 0); assert.match(await text('allDone'), /再点一次/);
    await click('#allDone'); assert.deepEqual((await calls('set_ground')).at(-1).cells, [[18, 51], [19, 51]]);
    await upd('snapshot', { ...land({}, goal), progress: { ...land().progress, ground: goal, correct: 4 } }); assert.match(await text('hint'), /完工/);
    // 换回铺砖，原来的按钮都在
    await upd('snapshot', snap()); assert.ok(await hidden('steps') && await hidden('allDone') && !await hidden('filter')); assert.match(await text('build'), /铺砖/);
    ok('控制条：点全图挪位置、改层数、换步骤、这一步都改好要点两次；换回铺砖一切照旧');
  }

  // ---- 谷地工坊完整蓝图（物品 + 区域蓝图包 + 3D 物品投影 + 清单高亮）----
  {
    await size(1200, 800);
    await b.ev(`window.__INV = []; localStorage.removeItem('pt_land')`);
    await go('../index.html');
    const N = 169 * 140;
    const drop = (k, name, body) => b.ev(`const f = document.getElementById('landFile_${k}'), d = new DataTransfer(); d.items.add(new File([${JSON.stringify(body)}], '${name}')); f.files = d.files; f.dispatchEvent(new Event('change'))`);
    // 1. 整岛存档包含建筑、路面、装饰、花树以及自定义 catalogInfo
    const fullWithItems = JSON.stringify({
      format: 'petitmaker.map',
      templateId: 'hexia',
      notes: { title: '樱花小镇' },
      cells: `${N}*t1:0`,
      catalogInfo: { 'custom-arch-01': { name: '星愿拱门', w: 3, h: 1, category: 'decoration' } },
      objects: [
        { id: 'o1', catalogId: 'building-myhouse', x: 20, y: 20, rotation: 0, elevation: 1 },
        { id: 'o2', catalogId: 'path-cobblestone', x: 25, y: 20, rotation: 0, elevation: 1 },
        { id: 'o3', catalogId: 'path-cobblestone', x: 26, y: 20, rotation: 90, elevation: 1 },
        { id: 'o4', catalogId: 'custom-arch-01', x: 25, y: 22, rotation: 90, elevation: 1 },
        { id: 'o5', catalogId: 'tree-apple', x: 28, y: 20, rotation: 0, elevation: 1 },
      ],
    });
    await click('#hdrLandBtn');
    await drop('goal', '樱花小镇.json', fullWithItems); await b.wait(150);
    assert.ok(!await hidden('landItems') && !await hidden('landExport'));
    assert.match(await text('landItems'), /建筑.*1.*路面.*2.*装饰.*1.*树.*1/);
    await click('#landExport'); await b.wait(100);
    assert.match(await text('mtxt'), /樱花小镇.*共 5 件.*温馨小别墅（自己） × 1.*广场石砖路 × 2.*星愿拱门 × 1.*苹果树 × 1/s);
    await click('#mclose');
    await click('#landGo'); await b.wait(150);
    const fullBp = (await calls('open_overlay')).at(-1).blueprint;
    assert.equal(fullBp.terrain.items.length, 5);
    assert.equal(fullBp.terrain.items[0].name, '温馨小别墅（自己）');
    assert.equal(fullBp.terrain.items[0].group, 'struct');
    assert.deepEqual([fullBp.terrain.items[3].w, fullBp.terrain.items[3].h], [1, 3], '旋转 90° 时宽高应对调');
    assert.equal(fullBp.palette.length, 1);
    assert.equal(fullBp.palette[0].id, 'path-cobblestone');
    assert.ok(fullBp.palette[0].tex.startsWith('data:image/'), '路面应携带真实贴图');
    ok('谷地工坊整岛存档：正确识别 870+ 物品库与 catalogInfo、旋转宽高、路面贴图与备货清单导出');

    // 2. 区域蓝图包（petitmaker.blueprint），包含 2 份蓝图（其中第 2 份纯平地物品蓝图）
    const pack = JSON.stringify({
      format: 'petitmaker.blueprint',
      version: 2,
      records: [
        { name: '门口小花坛', author: '小满', body: { w: 6, h: 5, cells: `${7 * 6}*_`, objects: [{ catalogId: 'flower-rose', x: 1, y: 1, rotation: 0, rise: 0 }] } },
        { name: '庭院小广场', author: '小星', body: { w: 7, h: 5, cells: `${8 * 6}*_`, objects: [
          { catalogId: 'path-cobblestone', x: 1, y: 1, rotation: 0, rise: 0 },
          { catalogId: 'path-cobblestone', x: 2, y: 1, rotation: 0, rise: 0 },
          { catalogId: 'ramp-park-steps', x: 0, y: 2, rotation: 0, rise: 0 },
          { catalogId: 'furniture-park-bench', x: 4, y: 1, rotation: 180, rise: 0 },
          { catalogId: 'tree-ginkgo', x: 5, y: 3, rotation: 0, rise: 0 },
        ] } },
      ],
    });
    await click('#hdrLandBtn');
    await drop('goal', '庭院合集.json', pack); await b.wait(150);
    assert.ok(!await hidden('landRecBox') && await hidden('landPick_now') && await hidden('landBaseBox'));
    await b.ev(`const s = document.getElementById('landRec'); s.value = '1'; s.dispatchEvent(new Event('change'))`); await b.wait(100);
    assert.match(await text('landSum'), /地形无需改动，共包含 5 件物品/);
    assert.ok(!await b.ev(`return document.getElementById('landGo').disabled`), '纯物品平地蓝图也应允许投影');
    await click('#landGo'); await b.wait(150);
    const regBp = (await calls('open_overlay')).at(-1).blueprint;
    assert.equal(regBp.w, 8); assert.equal(regBp.h, 6);
    assert.equal(regBp.terrain.now, '0'.repeat(48));
    assert.equal(regBp.terrain.goal, '0'.repeat(48));
    assert.equal(regBp.terrain.items.length, 5);
    ok('区域蓝图包：支持多蓝图切换、自动隐藏整岛基准、允许纯物品平地蓝图直接投影');

    // 3. 3D 物品投影、悬停提示、F6 单件标记、Shift+F6 连标同款路面、清单单品高亮
    const f = 1.98 * 800, D = 20, p = 0.9, sp = Math.sin(p), cp = Math.cos(p);
    const H3 = [f, -600 * cp, 600 * (D + 3 * cp) - 4 * f, 0, f * sp - 400 * cp, 400 * (D + 3 * cp) - 3 * f * sp, 0, -cp, D + 3 * cp].map(v => v / (D + 3 * cp));
    const lp = { m: H3, eye: [600, 400, f], base: 0, st: 'ok', rev: 1 };
    const wsnap = (v = {}, done = [false, false, false, false, false]) => ({
      blueprint: regBp,
      view: { ...view, terrain: true, part: 'auto', half: false, item_pick: '', ...v },
      pose: lp,
      progress: { statuses: [], detected: [], other: [], left: [], total: 5, correct: done.filter(Boolean).length, wrong: 0, unsure: 0, ground: regBp.terrain.now, item_done: done },
      msg: { text: '', kind: 'info' },
    });
    const ink = (x, y) => b.ev(`const c = document.getElementById('land'), k = devicePixelRatio; return [...c.getContext('2d').getImageData(${x} * k | 0, ${y} * k | 0, 1, 1).data]`);
    const spot = (x, y, l) => b.ev(`return TR.put(TR.lens(window.__PP_TEST.S.pose), ${x}, ${y}, ${l})`);
    await go('../desktop/dist/overlay.html');
    await upd('snapshot', wsnap({ part: 'all' })); await b.wait(250);
    // 公园长凳位于 (4,1) 朝北 180°，占位 [4.5,6.5]×[1.5,2.5] 紫色立体块（采样偏左避免压到白色朝向箭头）
    const benchPx = await ink(...await spot(4.8, 2.0, 0.48));
    assert.ok(benchPx[3] > 80 && benchPx[0] > 90 && benchPx[2] > 140, `装饰立体块应画成紫色：${benchPx}`);
    // 悬停在公园长凳上（地形格 (4,1)）应显示物品名、尺寸、朝向与 F6 提示
    await upd('cursor', [4, 1]);
    assert.match(await text('tip'), /摆.*公园长凳.*装饰.*2×1 格.*朝北 ↑.*第 1 层.*同类还差 1 个/);
    // 按 F6 标记公园长凳为已摆好
    await upd('mark', [true, false]); await upd('mark', [false, false]);
    assert.deepEqual((await calls('set_items')).at(-1).items, [[3, true]]);
    // 在连着的两块广场石砖路 (1,1)+(2,1) 上按 Shift+F6，一次连标两块
    await upd('cursor', [1, 1]);
    await upd('mark', [true, true]); await upd('mark', [false, true]);
    assert.deepEqual((await calls('set_items')).at(-1).items.sort((a, b) => a[0] - b[0]), [[0, true], [1, true]]);
    // 物品清单单品高亮 item_pick：只亮银杏树，不亮公园长凳
    await upd('snapshot', wsnap({ part: 'all', item_pick: 'tree-ginkgo' })); await b.wait(150);
    const benchOff = await ink(...await spot(4.8, 2.0, 0.48));
    const treeOn = await ink(...await spot(6.0, 4.0, 0.42));
    assert.equal(benchOff[3], 0, '单品高亮时其它物品不画');
    assert.ok(treeOn[3] > 80 && treeOn[1] > 120, `单品高亮时目标植物应画成绿色：${treeOn}`);
    ok('3D 物品投影：立体块与朝向、悬停提示、F6 单标、Shift+F6 连标同款、单品高亮全部正常');

    // 4. 控制条（dock.html）：有物品时显示「物品清单」按钮，步骤包含 4 个 obj:* 步骤，「这一步都摆好了」调用 set_items
    await size(860, 640); await go('../desktop/dist/dock.html'); await b.ev(`localStorage.setItem('pp_roll', '0')`);
    await upd('snapshot', wsnap()); await b.wait(150);
    assert.equal(await hidden('legend'), false, '有物品的工坊蓝图应显示物品清单按钮');
    assert.equal(await text('legend'), '物品清单');
    assert.match(await text('build'), /开始建造/);
    assert.match(await text('nowTxt'), /铺路与印花.*第 1 步 \/ 共 4 步 · 还差 2 件/);
    await click('#allDone'); assert.equal((await calls('set_items')).length, 0); assert.match(await text('allDone'), /再点一次，2 件都算摆好/);
    await click('#allDone'); assert.deepEqual((await calls('set_items')).at(-1).items, [[0, true], [1, true]]);
    await click('#next'); assert.deepEqual((await calls('update_view')).at(-1).patch, { part: 'obj:struct' });
    assert.match(await text('nowTxt'), /摆建筑.*还差 1 件/);
    ok('控制条：支持工坊物品步骤、物品清单开关和批量标好');

    // 5. 物品清单面板（legend.html）：按类别分组展示数量、点击切换 item_pick、悬停高亮对应行
    await size(260, 470); await go('../desktop/dist/legend.html');
    await upd('snapshot', wsnap({ part: 'all' })); await b.wait(150);
    assert.match(await text('title'), /物品清单（5）/);
    assert.match(await text('list'), /公园石阶.*还差 1 件.*广场石砖路.*还差 2 件.*公园长凳.*还差 1 件.*银杏树.*还差 1 件/);
    await click('#list button[data-id="path-cobblestone"]');
    assert.deepEqual((await calls('update_view')).at(-1).patch, { item_pick: 'path-cobblestone' });
    await click('#list button[data-id="path-cobblestone"]');
    assert.deepEqual((await calls('update_view')).at(-1).patch, { item_pick: '' });
    await upd('cursor', [4, 1]);
    assert.equal(await b.ev(`return document.querySelector('#list .here')?.dataset.id`), 'furniture-park-bench');
    ok('物品清单面板：按建筑/路面/装饰/植物分组、实时计数、点击单品高亮、悬停联动');
  }

  // ---- 地砖画微调面板、Shift 快捷微调、F6 手动标对、收尾筛选 ----
  {
    await size(860, 640);
    await go('../desktop/dist/dock.html'); await b.ev(`localStorage.setItem('pp_roll', '0')`);
    await upd('snapshot', snap({ mode: 'place', snapped: true }, { pose: { ...snap().pose, fine_deg: -44, can_undo: true } }));
    assert.equal(await hidden('fineBox'), true);
    await click('#fineBtn'); assert.equal(await hidden('fineBox'), false);
    assert.equal(await text('degTxt'), '-44°');
    await click('[data-deg="-45"]'); assert.equal((await calls('nudge_pose')).at(-1).deg, -45);
    await click('[data-deg="1"]'); assert.equal((await calls('nudge_pose')).at(-1).deg, 1);
    await click('#degReset'); assert.equal((await calls('nudge_pose')).at(-1).deg, 44);
    await click('[data-sc="0.95"]'); assert.equal((await calls('nudge_pose')).at(-1).scale, 0.95);
    await click('[data-pitch="2"]'); assert.equal((await calls('nudge_pose')).at(-1).pitch, 2);
    await click('#stepFine');
    await click('[data-d="1,0"]');
    assert.equal((await calls('nudge_pose')).at(-1).dx, 0.1);
    assert.equal((await calls('nudge_pose')).at(-1).dy, 0);
    await click('#stepFine');
    await click('[data-d="1,0"]');
    assert.equal((await calls('shift_cells')).at(-1).dx, 1);
    await click('#poseUndo'); assert.equal((await calls('undo_pose')).length, 1);
    await upd('snapshot', snap({ mode: 'build', filter: 'todo' }));
    assert.equal(await hidden('fineBox'), true);
    assert.equal(await hidden('now'), true);
    assert.match(await text('hint'), /收尾模式.*还差 34 块.*1 块铺错.*F6/);
    ok('控制条微调面板与收尾模式：1°/5°/45° 旋转、回正、细移 0.1 格、缩放、透视、撤销与仅未铺筛选都正常');

    await size(1200, 800);
    await go('../desktop/dist/overlay.html');
    await upd('snapshot', snap({ mode: 'place', snapped: true }));
    await b.ev(`window.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, shiftKey: true, cancelable: true }))`);
    assert.equal((await calls('nudge_pose')).at(-1).deg, 1);
    await b.ev(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', shiftKey: true, cancelable: true }))`);
    assert.equal((await calls('nudge_pose')).at(-1).dx, 0.1);
    // F6 手动标对误判红框 & 再次按 F6 取消；Shift+F6 连标同色相邻片
    await upd('snapshot', snap({ mode: 'build', filter: 'all' }));
    await upd('cursor', [1, 0]);
    assert.match(await text('tip'), /铺错了.*误判按 F6 标好/);
    await upd('mark', [true, false]); await upd('mark', [false, false]);
    assert.deepEqual((await calls('set_tiles')).at(-1).cells, [[1, true]]);
    const lockedProg = { ...progress, statuses: progress.statuses.map((s, i) => i === 1 ? 1 : s), locked: progress.statuses.map((_, i) => i === 1) };
    await upd('progress', lockedProg); await upd('cursor', [1, 0]);
    assert.match(await text('tip'), /手动标好.*再按 F6 取消/);
    await upd('mark', [true, false]); await upd('mark', [false, false]);
    assert.deepEqual((await calls('set_tiles')).at(-1).cells, [[1, false]]);
    await upd('cursor', [2, 0]);
    await upd('mark', [true, true]); await upd('mark', [false, true]);
    assert.ok((await calls('set_tiles')).at(-1).cells.length > 5, 'Shift+F6 应一次标完一整片同色砖');
    // 收尾模式：把画面内都标成已铺好，只留一块画面外的铺错砖，箭头应指过去
    const allOkExceptLast = progress.statuses.map((_, i) => i === W * H - 1 ? 2 : 1);
    await upd('snapshot', {
      ...snap({ mode: 'build', filter: 'todo' }),
      pose: { m: [120, 0, 100, 0, 120, 100, 0, 0, 1], st: 'ok', rev: 5 },
      progress: { ...progress, statuses: allOkExceptLast, correct: 34, wrong: 1, unsure: 0 },
    });
    await b.wait(100);
    assert.ok(!await b.ev(`return document.getElementById('arrow').classList.contains('off')`), '收尾模式画面外有错砖时箭头应亮起');
    assert.match(await text('arrowTxt'), /铺错的砖在这边.*第 9 排/);
    ok('悬浮蓝图：Shift+滚轮旋转、Shift+方向键细移、F6/Shift+F6 手动标对与收尾模式箭头指路全部正常');
  }

  assert.deepEqual(b.errors, []); ok('桌面界面没有脚本错误');
} finally {
  await b.close();
}

