// 网页上的蓝图试玩：贴格子、点哪格铺哪格（含转镜头后）、对错、自动铺、下载链接。加 --shot=目录 可存截图。
// 用法：node tests/demo.mjs
import assert from 'node:assert/strict';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {open} from './cdp.mjs';

const b = await open({w: 1280, h: 860}), dir = process.argv.find(a => a.startsWith('--shot='))?.slice(7);
const ok = m => console.log('✓', m), txt = id => b.ev(`return document.getElementById('${id}').textContent`);
const shot = async n => { if (dir) await b.shot(`${dir}/${n}.png`); };
const click = async s => { await b.ev(`document.querySelector(${JSON.stringify(s)}).click()`); await b.wait(120); };
// 在第 x 列第 y 行（从 0 数，蓝图左上角起）的中心放个小点，读浏览器真正画出来的位置，再点那里
const tap = async (x, y) => {
  const p = await b.ev(`const c = document.getElementById('demoCam'), d = document.createElement('i'); d.style.cssText = 'position:absolute;width:2px;height:2px;left:${(6 + x) * 40 + 19}px;top:${(4 + y) * 40 + 19}px'; c.append(d); const r = d.getBoundingClientRect(); d.remove(); return [r.left + r.width / 2, r.top + r.height / 2]`);
  await b.mouse('mouseMoved', ...p); await b.mouse('mousePressed', ...p, {buttons: 1}); await b.mouse('mouseReleased', ...p); await b.wait(60);
};
try {
  await b.send('Page.navigate', {url: pathToFileURL(fileURLToPath(new URL('../index.html', import.meta.url))).href}); await b.wait(1200);
  await shot('home');
  const links = await b.ev(`return [...document.querySelectorAll('[data-dl]')].map(a => a.href)`);
  assert.equal(links.length, 2); links.forEach(l => assert.equal(l, 'https://github.com/xShadowMoon/PetitPlanet-TileArt/releases/latest/download/PetitPlanet-TileArt.exe'));
  assert.ok(await b.ev(`return [...document.querySelectorAll('a')].some(a => a.href === 'https://github.com/xShadowMoon/PetitPlanet-TileArt')`)); ok('下载和 GitHub 链接');

  await click('.desk-card [data-demo]'); await b.wait(300); await shot('demo_loose');
  await tap(1, 1); assert.match(await txt('demoScore'), /✓ 0/);
  await b.wait(2300); assert.match(await txt('demoHint'), /贴住格子/); ok('打开后自动贴住格子，贴住前不能铺');
  await tap(1, 1); assert.match(await txt('demoScore'), /✓ 1\//); await tap(10, 6); assert.match(await txt('demoScore'), /✓ 2\//);
  const s = await b.ev(`const r = document.getElementById('demoStage').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]`);
  await b.mouse('mousePressed', ...s, {buttons: 1}); await b.mouse('mouseMoved', s[0] - 90, s[1] + 40, {buttons: 1}); await b.mouse('mouseReleased', s[0] - 90, s[1] + 40);
  assert.match(await txt('demoScore'), /✓ 2\//); await tap(2, 8); await tap(9, 3); await tap(3, 5); assert.match(await txt('demoScore'), /✓ 4\/\d+✕ 1/); ok('转镜头后点哪格还是铺哪格，拖动不会误铺');
  assert.match(await txt('demoHint'), /1 块铺错|要铺 B/); await click('[data-k="1"]'); await tap(3, 5); assert.match(await txt('demoScore'), /✓ 5\/\d+$/); ok('铺错画红框，换对的砖点一下改好');
  await shot('demo_mid');
  await click('#demoAuto'); await b.wait(11500); await b.mouse('mouseMoved', 5, 5); assert.match(await txt('demoHint'), /1 块铺错/); await shot('demo_auto');
  await b.send('Input.dispatchKeyEvent', {type: 'keyDown', key: 'Escape', code: 'Escape'}); await b.wait(100);
  assert.equal(await b.ev(`return document.getElementById('demo').classList.contains('on')`), false); ok('自动铺完，Esc 关闭');

  for (const [w, h] of [[375, 812], [320, 640]]) {
    await b.send('Emulation.setDeviceMetricsOverride', {width: w, height: h, deviceScaleFactor: 1, mobile: true}); await b.wait(250);
    assert.equal(await b.ev(`return document.documentElement.scrollWidth > innerWidth`), false, w + ' 宽度下页面横向溢出');
    assert.ok(await b.ev(`return document.querySelector('h1').getBoundingClientRect().right <= document.querySelector('.hdr-acts').getBoundingClientRect().left + 1`), w + ' 宽度下标题和按钮重叠'); await shot('home_' + w);
    await click('.desk-card [data-demo]'); await b.wait(2300);
    assert.equal(await b.ev(`const x = document.querySelector('.demo-box'); return x.scrollWidth > x.clientWidth`), false); await tap(5, 4); assert.match(await txt('demoScore'), /✓ 1\//); await shot('demo_' + w); await click('#demoClose');
  }
  ok('手机宽度不溢出，也能点着铺');
  await b.send('Emulation.setDeviceMetricsOverride', {width: 375, height: 812, deviceScaleFactor: 1, mobile: true}); await click('#trySampleEmpty'); await b.wait(900);
  assert.equal(await b.ev(`return document.documentElement.scrollWidth > innerWidth`), false); await shot('work_375');
  assert.deepEqual(b.errors, []); ok('没有脚本错误');
} finally { await b.close(); }
