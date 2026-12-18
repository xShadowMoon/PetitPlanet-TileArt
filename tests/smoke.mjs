// 冒烟测试：上传示例图，把主要功能点一遍，结果不对就报错退出。
// 用法：node tests/smoke.mjs
import assert from 'node:assert/strict';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {open} from './cdp.mjs';

const at = p => fileURLToPath(new URL(p, import.meta.url));
const b = await open();
const ok = m => console.log('✓', m);
const laid = () => b.ev(`return +document.getElementById('stats').innerText.match(/要铺\\s*(\\d+)/)[1]`);
const click = async s => { await b.ev(`document.querySelector(${JSON.stringify(s)}).click()`); await b.wait(500); };
const set = async (id, v) => { await b.ev(`const e=document.getElementById('${id}');e.value=${v};e.dispatchEvent(new Event('input'))`); await b.wait(900); };
const checked = id => b.ev(`return document.querySelector('#pal [data-id="${id}"]').checked`);
const cell = async (fx, fy) => {
  const [x, y] = await b.ev(`const r=document.getElementById('cv').getBoundingClientRect();return [r.left+r.width*${fx},r.top+r.height*${fy}]`);
  await b.mouse('mousePressed', x, y, {buttons: 1}); await b.mouse('mouseReleased', x, y); await b.wait(500);
};

try {
  await b.send('Page.navigate', {url: pathToFileURL(at('../index.html')).href}); await b.wait(1500);
  await b.upload('#file', at('sample.png')); await b.wait(1500);
  assert.ok(await laid() > 0); ok('上传后生成地砖画');

  await set('w', 32);
  assert.equal(await b.ev(`return document.getElementById('h').value`), '32'); ok('比例锁定');

  assert.equal(await checked('path-flower-meadow'), false);
  await click('#addGacha'); assert.equal(await checked('path-flower-meadow'), true);
  await click('#allRoad'); assert.equal(await checked('path-flower-meadow'), false); ok('抽卡路面默认不选，可一键加上');

  const clean = await laid();
  await click('#bg'); const full = await laid(); assert.ok(full > clean); ok('自动去背景');
  await click('[data-t=wand]'); await cell(.02, .02); assert.ok(await laid() < full);
  await click('#undo'); assert.equal(await laid(), full); ok('魔棒和撤销');
  await click('#bg');

  await click('[data-t=brush]'); await click('#brush button');
  const before = await laid(); await cell(.5, .45); assert.equal(await laid(), before - 1);
  await click('#undo2'); assert.equal(await laid(), before); ok('画笔和撤销');
  await click('[data-t=pick]'); await cell(.5, .45);
  assert.equal(await b.ev(`return document.querySelector('.tools button.on').dataset.t`), 'brush'); ok('吸管');
  await click('[data-t=fill]'); await click('#brush button'); await cell(.5, .45);
  assert.ok(await laid() < before - 1); await click('#clearOver'); assert.equal(await laid(), before); ok('整片换色和清掉手动修改');

  for (const v of ['orig', 'pix', 'tile', 'plan']) { await click(`[data-v=${v}]`); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0); }
  ok('四个视图');
  assert.deepEqual(b.errors, []); ok('没有脚本错误');
} finally { await b.close(); }
