// B 站 Toy 更新包：在子路径下打开、没有站外链接、避开安全区、图片存进相册。先运行 python scripts/build.py --toy
// 用法：node tests/toy.mjs    加 --shot=目录 可存截图
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import {fileURLToPath} from 'node:url';
import {open} from './cdp.mjs';

const root = fileURLToPath(new URL('../dist/toy/', import.meta.url)), missing = [];
const type = {html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', png: 'image/png', ico: 'image/x-icon'};
const srv = http.createServer((q, r) => {
  const p = new URL(q.url, 'http://x').pathname, f = root + p.replace('/toy/demo/', '');
  if (!p.startsWith('/toy/demo/') || !fs.existsSync(f)) { missing.push(p); r.writeHead(404); r.end(); return; }
  r.writeHead(200, {'content-type': type[f.split('.').pop()] || 'application/octet-stream'}); r.end(fs.readFileSync(f));
}).listen(0, '127.0.0.1'); await new Promise(r => srv.once('listening', r));
const url = `http://127.0.0.1:${srv.address().port}/toy/demo/index.html`, dir = process.argv.find(a => a.startsWith('--shot='))?.slice(7);
const b = await open({w: 390, h: 844}), ok = m => console.log('✓', m), shot = async n => { if (dir) await b.shot(`${dir}/${n}.png`); };
const css = v => b.ev(`return getComputedStyle(document.documentElement).getPropertyValue('${v}').trim()`), click = s => b.ev(`document.querySelector(${JSON.stringify(s)}).click()`);
try {
  // 先用真的官方组件打开一次（电脑浏览器里它的 App 功能都不可用，页面要照常能用）
  await b.send('Page.navigate', {url}); await b.wait(2000);
  assert.equal(await b.ev(`return typeof window.toy?.getContainerState`), 'function'); assert.equal(await css('--st'), '88px');
  const links = await b.ev(`return [...document.querySelectorAll('a[href]')].map(a => a.href)`); assert.deepEqual(links, []);
  assert.equal(await b.ev(`return document.documentElement.scrollWidth > innerWidth`), false);
  assert.ok(await b.ev(`return document.querySelector('h1').getBoundingClientRect().top`) >= 88); await shot('toy_home');
  assert.ok(await b.ev(`return document.querySelector('h1').getBoundingClientRect().right <= document.querySelector('.hdr-acts').getBoundingClientRect().left + 1`), '标题和按钮重叠');
  ok('真实组件能加载，没有任何链接，标题让开顶部按钮');

  // 再模拟手机 App
  await b.send('Network.enable'); await b.send('Network.setBlockedURLs', {urls: ['*toy-sdk.js*']});
  await b.send('Page.addScriptToEvaluateOnNewDocument', {source: `window.__saved = []; const st = top => ({ viewport: { width: 390, height: 844 }, orientation: 'portrait', immersive: true, safeArea: { top, right: 0, bottom: 34, left: 0 } });
    window.toy = { getContainerState: async () => st(96), onContainerChange: f => { window.__area = t => f(st(t)); }, getAbilities: async () => ({ abilities: ['toy.saveImageToAlbum'] }),
      saveImageToAlbum: async o => { if (o.base64Data.length > 5242880) throw new Error('too big'); window.__saved.push([o.base64Data.slice(0, 22), o.base64Data.length]); } }`});
  await b.send('Page.navigate', {url}); await b.wait(1200);
  assert.equal(await css('--st'), '96px'); assert.match(await css('--sb'), /34px/); await b.ev(`window.__area(120)`); assert.equal(await css('--st'), '120px'); await b.ev(`window.__area(96)`);
  ok('跟着 App 给的安全区变化');
  await click('.desk-card [data-demo]'); await b.wait(2400); await shot('toy_demo');
  const r = await b.ev(`const r = document.querySelector('.demo-box').getBoundingClientRect(); return [r.top, r.bottom, innerHeight, r.left, innerWidth - r.right]`); assert.ok(r[0] >= 96 && r[1] <= r[2] - 34, String(r)); assert.ok(Math.abs(r[3] - r[4]) <= 1 && r[3] >= 8, '试玩窗口左右没居中 ' + r); assert.ok(await b.ev(`const x = document.querySelector('.demo-box'); return x.scrollHeight <= x.clientHeight + 1`), '试玩窗口要滚动才看得全'); await click('#demoClose'); ok('试玩窗口不会被顶部按钮和底部手势条挡住');
  await click('#trySampleEmpty'); await b.wait(1200); await shot('toy_work');
  await click('#dlTile'); await b.wait(1500); assert.match(await b.ev(`return document.getElementById('msub').textContent`), /已存到手机相册/); await shot('toy_save'); await click('#mclose');
  await click('#dlPlan'); await b.wait(2500); assert.equal(await b.ev(`return window.__saved.length`), 2); await click('#mclose');
  // 噪点大图压不小，必须自动转 JPG 或缩小
  const big = await b.ev(`const c = document.createElement('canvas'); c.width = c.height = 2600; const g = c.getContext('2d'), d = g.createImageData(2600, 2600); for (let i = 0; i < d.data.length; i++) d.data[i] = i % 4 === 3 ? 255 : Math.random() * 256; g.putImageData(d, 0, 0); return [await window.PP_ALBUM(c), window.__saved.at(-1)]`);
  assert.equal(big[0], true); assert.match(big[1][0], /jpeg/); ok('图片直接存进相册，超过 5MB 会自动压小');
  await b.ev(`window.toy.saveImageToAlbum = async () => { throw new Error('denied') }`); await click('#dlTile'); await b.wait(1200); assert.match(await b.ev(`return document.getElementById('msub').textContent`), /长按图片保存/); ok('存相册失败时提示长按保存');
  assert.deepEqual(missing, []); assert.deepEqual(b.errors, []); ok('没有缺文件，没有脚本错误');
} finally { await b.close(); srv.close(); }
