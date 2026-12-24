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
  assert.ok(await hidden('openOverlayBtn') && await hidden('hdrOverlayBtn') && await hidden('resumeOverlayBtn'));
  ok('普通网页里不出现桌面版按钮');

  await b.send('Page.addScriptToEvaluateOnNewDocument', { source: `
    window.__INV = []; window.__SENT = [];
    window.__TAURI__ = { event: { listen: () => {}, emit: e => { window.__SENT.push(e); } } };
    window.__TAURI_INTERNALS__ = { invoke: (cmd, args) => { window.__INV.push({ cmd, args: JSON.parse(JSON.stringify(args)) });
      return Promise.resolve(cmd === 'saved_progress' ? { w: 40, h: 30, correct: 120, total: 900, minutes: 75 } : null); } };` });
  await go('../index.html');
  assert.match(await text('resumeOverlayBtn'), /40×30.*120\/900.*1 小时前/);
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

  // 正在找格子：鼠标归游戏，蓝图淡下去别挡着绿框，黄点先收起来
  const dim = () => b.ev(`return document.getElementById('stage').classList.contains('dim')`), dots = () => b.ev(`return document.querySelectorAll('.hd').length`), pilled = () => b.ev(`return !document.getElementById('pill').classList.contains('off')`);
  await upd('snapshot', snap({ mode: 'place', snapped: false, looking: true }));
  assert.ok(await dim() && await pilled()); assert.equal(await dots(), 0); assert.match(await text('pill'), /正在找.*鼠标放到要铺的空地上/s); await shot('looking');
  await upd('view', snap({ mode: 'build', snapped: false, looking: true })); assert.ok(!await dim() && !await pilled(), '开始铺砖以后边铺边找，不挡着');
  await upd('view', snap({ mode: 'place', snapped: true, looking: false })); assert.ok(!await dim() && !await pilled());
  await upd('view', snap({ mode: 'place', snapped: false, looking: false })); assert.equal(await dots(), 4);
  ok('找格子时蓝图变淡、提示把鼠标放到空地上，找到或改成手动就恢复');

  await size(860, 420);
  await go('../desktop/dist/dock.html');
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
  await click('#clear'); assert.equal((await calls('clear_progress')).length, 0); await click('#clear'); assert.equal((await calls('clear_progress')).length, 1);
  await click('#fold'); assert.equal(await hidden('rest'), true); await b.wait(150);
  assert.ok((await calls('resize_panel')).at(-1).height < 60);
  await click('#fold'); await click('#hide'); assert.match(await text('hint'), /藏起来了/);
  // ✕ 先问清楚，不会直接把蓝图关掉
  await click('#close'); assert.equal(await hidden('rowClose'), false); assert.equal((await calls('close_overlay')).length, 0); await shot('dock_close');
  await click('#stay'); assert.equal(await hidden('rowClose'), true);
  await click('#close'); await click('#closeOnly'); assert.equal((await calls('close_overlay')).length, 1); assert.equal(await hidden('rowClose'), true); assert.equal((await calls('quit_app')).length, 0);
  await click('#fold'); await click('#close'); assert.equal(await hidden('rowClose'), false); await click('#quit'); assert.equal((await calls('quit_app')).length, 1);
  await click('#stay'); await click('#fold');
  assert.equal(await b.ev(`return document.documentElement.scrollWidth > innerWidth`), false);
  ok('控制条：说明随状态变化，分块/一排一排/一种一种、收起、清空要点两次、✕ 二选一都正常');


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
  ok('编号图：编号、贴图、名字、还差几块，点一种只看它，指着的砖会亮框');

  assert.deepEqual(b.errors, []); ok('桌面界面没有脚本错误');
} finally {
  await b.close();
}
