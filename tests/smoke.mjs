// 冒烟测试：上传示例图，把主要功能（含 3 标签工作台与专注单排施工模式）点一遍，结果不对就报错退出。
// 用法：node tests/smoke.mjs
import assert from 'node:assert/strict';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {open} from './cdp.mjs';

const at = p => fileURLToPath(new URL(p, import.meta.url));
const b = await open();
const ok = m => console.log('✓', m);
const laid = () => b.ev(`return +document.getElementById('stats').innerText.match(/要铺\\s*(\\d+)/)[1]`);
const click = async s => { await b.ev(`document.querySelector(${JSON.stringify(s)}).click()`); await b.wait(450); };
const set = async (id, v) => { await b.ev(`const e=document.getElementById('${id}');e.value=${v};e.dispatchEvent(new Event('input'))`); await b.wait(850); };
const checked = id => b.ev(`return document.querySelector('#pal [data-id="${id}"]').checked`);
const tab = async t => click(`#panelTabs [data-pt="${t}"]`);
const cell = async (fx, fy) => {
  const [x, y] = await b.ev(`const r=document.getElementById('cv').getBoundingClientRect();return [r.left+r.width*${fx},r.top+r.height*${fy}]`);
  await b.mouse('mousePressed', x, y, {buttons: 1}); await b.mouse('mouseReleased', x, y); await b.wait(450);
};

try {
  await b.send('Page.navigate', {url: pathToFileURL(at('../index.html')).href}); await b.wait(1200);
  // 未上传图片时展示极简引导态
  assert.equal(await b.ev(`return document.getElementById('workspace').classList.contains('is-empty')`), true);
  await click('#trySampleEmpty'); await b.wait(800);
  assert.equal(await b.ev(`return document.getElementById('workspace').classList.contains('is-empty')`), false);
  assert.ok(await laid() > 0); ok('空状态引导页与示例图一键进入工作台');

  await b.upload('#file', at('sample.png')); await b.wait(1200);
  assert.ok(await laid() > 0); ok('上传后生成地砖画');
  assert.equal(await b.ev(`return document.getElementById('grass').checked`), false); ok('草地默认不参与配色');

  // 兼容安卓/内置浏览器 file.type 为空的图片上传
  const emptyMimeOk = await b.ev(`
    const uri = document.getElementById('sampleImg').textContent.trim();
    const bin = atob(uri.split(',')[1]);
    const u8 = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
    const f = new File([u8], 'photo.jpg', { type: '' });
    const dt = new DataTransfer(); dt.items.add(f);
    const inp = document.getElementById('file');
    inp.files = dt.files; inp.dispatchEvent(new Event('change'));
    return true;
  `);
  assert.ok(emptyMimeOk); await b.wait(800);
  assert.ok(await laid() > 0);
  assert.equal(await b.ev(`return document.getElementById('upMsgSide').hidden`), true); ok('兼容空 MIME 图片上传');
  await b.upload('#file', at('sample.png')); await b.wait(1000);

  // 3 标签检查器切换与条件显隐
  await set('w', 32);
  assert.equal(await b.ev(`return document.getElementById('h').value`), '32'); ok('比例锁定');

  await tab('mat');
  assert.equal(await checked('path-flower-meadow'), false);
  await click('#addGacha'); assert.equal(await checked('path-flower-meadow'), true);
  await click('#allRoad'); assert.equal(await checked('path-flower-meadow'), false); ok('材料标签：抽卡路面默认不选，可一键加上');

  // 自动去背景条件展开容差条 + 修图标签统一工具栏
  await tab('gen');
  const clean = await laid();
  assert.equal(await b.ev(`return document.getElementById('tolBox').hidden`), false);
  await click('#bg');
  assert.equal(await b.ev(`return document.getElementById('tolBox').hidden`), true);
  const full = await laid(); assert.ok(full > clean); ok('自动去背景与容差条件显隐');

  await tab('edit');
  await click('[data-t=wand]');
  assert.equal(await b.ev(`return document.getElementById('editTolOpts').hidden`), false);
  await cell(.02, .02); assert.ok(await laid() < full);
  await click('#undo'); assert.equal(await laid(), full); ok('魔棒（条件显示容差）与撤销');
  await tab('gen'); await click('#bg');

  await tab('edit');
  await click('[data-t=brush]'); await click('#brush button');
  assert.equal(await b.ev(`return document.getElementById('editBrushOpts').hidden`), false);
  const before = await laid(); await cell(.5, .45); assert.equal(await laid(), before - 1);
  await click('#undo'); assert.equal(await laid(), before);
  await click('#redo'); assert.equal(await laid(), before - 1);
  await click('#undo'); assert.equal(await laid(), before); ok('统一修图栏：画笔、撤销和重做');

  // 笔刷大小 2x2 与左右对称画笔
  await click('[data-bs="2"]');
  await cell(.5, .45);
  assert.equal(await laid(), before - 4);
  await click('#undo'); assert.equal(await laid(), before);
  await click('[data-bs="1"]');
  await click('#sym');
  await cell(.35, .45);
  assert.equal(await laid(), before - 2);
  await click('#undo'); await click('#sym'); assert.equal(await laid(), before); ok('笔刷大小与左右对称画笔');

  // 像素图下选画笔应自动切回地砖效果
  await click('[data-v=pix]');
  await click('[data-t=brush]');
  await click('[data-t=brush]');
  assert.equal(await b.ev(`return document.querySelector('#tabs button.on').dataset.v`), 'tile'); ok('像素图切画笔自动切回地砖效果');

  // 焦点在复选框上时 Ctrl+Z 依然可用
  await cell(.5, .45); assert.equal(await laid(), before - 1);
  await b.ev(`document.getElementById('grid').focus(); dispatchEvent(new KeyboardEvent('keydown', {key: 'Z', ctrlKey: true, bubbles: true}))`);
  await b.wait(300);
  assert.equal(await laid(), before); ok('复选框聚焦与大写锁定时 Ctrl+Z 撤销');

  // 吸管、区域填充、同类全换与统一还原全部修图
  await click('[data-t=pick]'); await cell(.5, .45);
  assert.equal(await b.ev(`return document.querySelector('.tools button.on').dataset.t`), 'brush'); ok('吸管');
  await click('[data-t=bucket]'); await click('#brush button'); await cell(.5, .45);
  assert.ok(await laid() < before);
  await click('#undo'); assert.equal(await laid(), before); ok('区域填充和撤销');
  await click('[data-t=fill]'); await click('#brush button'); await cell(.5, .45);
  assert.ok(await laid() < before - 1); await click('#clearEdits'); assert.equal(await laid(), before); ok('同类全换与一键还原全部修图');

  // 远景缩略图与画面调整抽屉（亮度 / 翻转 / 旋转 / 重置）
  assert.equal(await b.ev(`return document.getElementById('minimap').hidden`), false);
  assert.ok(await b.ev(`return document.getElementById('mcv').width`) > 0);
  await click('#mini');
  assert.equal(await b.ev(`return document.getElementById('minimap').hidden`), true);
  await click('#mini'); ok('远景缩略图');

  await tab('gen');
  await b.ev(`document.getElementById('adjFold').open = true; document.getElementById('advFold').open = true;`);
  await set('bri', 15);
  await click('#flipX');
  await click('#rot90');
  assert.equal(await b.ev(`return document.getElementById('rot90').textContent`), '旋转 90°');
  await click('#resetAdj');
  assert.equal(await b.ev(`return document.getElementById('bri').value`), '0'); ok('画面微调与翻转旋转');

  // 进阶算法开关、快捷尺寸、紧贴裁剪
  await click('#gamut'); assert.ok(await laid() > 0); await click('#gamut');
  await click('#sepTone'); assert.ok(await laid() > 0); await click('#sepTone');
  await click('#lineart'); assert.ok(await laid() > 0); await click('#lineart');
  await click('#clean'); assert.ok(await laid() > 0); await click('#clean'); ok('色域适配、近似色拉开、细线稿增强与杂点清理');
  await click('[data-sz="64"]');
  assert.equal(await b.ev(`return document.getElementById('w').value`), '64');
  await set('w', 32);
  await click('#cropSubject'); assert.ok(await laid() > 0);
  await click('#resetCrop'); assert.equal(await b.ev(`return document.getElementById('h').value`), '32'); ok('快捷尺寸与紧贴主体裁剪');
  await click('#dither'); assert.ok(await laid() > 0); await click('#dither'); ok('抖动开关');

  // 近看也清楚
  const kinds = () => b.ev(`return document.querySelectorAll('#list button').length`);
  await click('[data-v=tile]');
  assert.equal(await b.ev(`return document.getElementById('clear').checked`), false);
  const k0 = await kinds();
  await click('#clear'); assert.ok(await laid() > 0); const k1 = await kinds(); assert.ok(k1 <= k0);
  await click('#clear'); assert.equal(await kinds(), k0); ok('近看也清楚（默认关闭，可按需开启）');

  // 小图清晰增强、迷你 28 预设与 1 格深色外描边
  const beforeOutline = await laid();
  await click('#outline');
  assert.ok(await laid() > beforeOutline, '开启 1 格深色外描边应在主体外圈增加铺砖数');
  await click('#outline');
  assert.equal(await laid(), beforeOutline, '关闭外描边应完全恢复');
  await click('[data-sz="28"]');
  assert.equal(await b.ev(`return document.getElementById('w').value`), '28');
  assert.ok(await b.ev(`return +document.getElementById('k').value <= 8`), '选迷你 28 应自动收紧颜色数');
  assert.ok((await b.ev(`return document.getElementById('sizeHint').textContent`)).includes('小图清晰增强'));
  await click('#smallOpt'); assert.ok(await laid() > 0); await click('#smallOpt');
  await set('w', 32);
  await set('k', 12);
  assert.equal(await laid(), before); ok('小图清晰增强、迷你 28 预设与一键 1 格深色外描边');

  // 线条画 / 线稿模式（路面块线条 + 绿茵白线印花）
  await click('[data-m=line]');
  assert.equal(await b.ev(`return document.getElementById('lineOpts').hidden`), false);
  const lineLaid = await laid();
  assert.ok(lineLaid > 0 && lineLaid < before, `线条画应大幅省砖: ${lineLaid} < ${before}`);
  assert.equal(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`), 1);
  await click('[data-lt="3"]');
  assert.ok(await laid() > lineLaid);
  await click('[data-lt="1"]');
  await click('[data-ls="ink"]'); assert.ok(await laid() > 0);
  await click('[data-ls="edge"]'); assert.ok(await laid() > 0);
  await click('[data-ls="auto"]');
  await click('#lineFillBtn');
  await click('#lineFillGrid [data-pid="path-maizeglow-brick"]');
  assert.equal(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`), 2);
  await click('#lineFillBtn');
  await click('#lineFillGrid [data-pid="grass"]');
  await click('[data-lstyle="field"]');
  assert.equal(await b.ev(`return document.getElementById('fieldCornerRow').hidden`), false);
  const ovCnt = await b.ev(`return +document.getElementById('stats').innerText.match(/含绿茵印花\\s*(\\d+)/)[1]`);
  assert.ok(ovCnt > 0);
  await click('[data-fc="corner"]');
  assert.ok(await b.ev(`return !!document.querySelector('#list [data-hl="print-field-corner"]')`));
  await click('[data-fc="arc"]');
  await click('[data-fb="color"]');
  assert.ok(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`) >= 3);
  await click('[data-v=plan]'); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0);
  await click('[data-v=tile]');
  await click('#list [data-hl="print-field-line"]');
  assert.equal(await b.ev(`return document.querySelectorAll('#list button.on').length`), 1);
  await click('#list [data-hl="print-field-line"]');
  await click('[data-fb="solid"]');
  await click('[data-lstyle="road"]');
  await click('[data-v=pix]'); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0);
  await click('[data-v=tile]');
  await click('[data-m=color]');
  assert.equal(await laid(), before); ok('线条画 / 线稿模式（路面块线条 + 绿茵白线印花）');

  // 种花花海 + 自定义颜色徽章 + 空地背景切换
  await tab('mat');
  await click('[data-mat="flower"]');
  assert.equal(await b.ev(`return document.getElementById('flowerTools').hidden`), false);
  assert.equal(await b.ev(`return document.querySelectorAll('#pal label').length`), 93);
  assert.ok((await b.ev(`return document.getElementById('stats').innerText`)).includes('要种'));
  await click('[data-ff="g"]');
  assert.equal(await b.ev(`return document.querySelectorAll('#pal label').length`), 7);
  await click('[data-ff="all"]');
  await click('#flBlue'); await click('#flHigh');
  assert.ok((await b.ev(`return +document.getElementById('stats').innerText.match(/要种\\s*(\\d+)/)[1]`)) > 0);
  await click('#flCore');
  await b.ev(`document.getElementById('customFold').open = true; document.getElementById('custName').value = '测试花色'; document.getElementById('custCol').value = '#ff3366'`);
  await click('#addCust');
  assert.equal(await b.ev(`return document.getElementById('custBadge').textContent`), '1');
  await click('#onlyCust');
  assert.ok((await b.ev(`return document.getElementById('list').innerText`)).includes('测试花色'));
  await click('#clearCust');
  assert.equal(await b.ev(`return document.getElementById('custBadge').hidden`), true);
  await click('[data-gr="snow"]');
  assert.ok((await b.ev(`return document.getElementById('list').innerText`)).includes('雪地'));
  await click('[data-gr="grass"]');
  await click('[data-mat="road"]');
  await click('#allRoad');
  assert.equal(await laid(), before); ok('种花花海（93种花）、自定义颜色徽章与空地背景切换');

  // 游戏视角
  const cssW = () => b.ev(`return parseFloat(document.getElementById('cv').style.width)`);
  assert.equal(await b.ev(`return document.getElementById('gvBox').hidden`), true);
  await click('#gameView');
  assert.equal(await b.ev(`return document.getElementById('gvBox').hidden`), false);
  const g40 = await cssW();
  const stageW = await b.ev(`return document.getElementById('stage').clientWidth`);
  assert.ok(Math.abs(g40 - stageW * 32 / 140) < 2);
  await click('#gvPlus'); assert.ok(await cssW() < g40);
  await click('#gvMinus'); assert.ok(Math.abs(await cssW() - g40) < 1);
  await set('zm', 8); assert.equal(await b.ev(`return document.getElementById('gameView').checked`), false);
  assert.equal(await cssW(), 32 * 8); ok('游戏视角');

  // 边框标记、网格线、材料高亮、主题切换
  assert.ok(await b.ev(`return !!document.querySelector('#pal [data-id="path-floral-brick"]').closest('label').querySelector('.tag.edge')`)); ok('边框路面标记');
  await click('#grid'); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0); await click('#grid'); ok('网格线');
  await click('#list button');
  assert.equal(await b.ev(`return document.querySelectorAll('#list button.on').length`), 1);
  await click('#list button');
  assert.equal(await b.ev(`return document.querySelectorAll('#list button.on').length`), 0); ok('材料清单点击高亮');
  await click('#themeBtn');
  assert.equal(await b.ev(`return document.documentElement.dataset.theme`), 'light');
  await click('#themeBtn');
  assert.equal(await b.ev(`return document.documentElement.dataset.theme`), 'dark');
  await click('#themeBtn');
  assert.equal(await b.ev(`return document.documentElement.dataset.theme || ''`), ''); ok('浅色/深色主题切换');

  // 互动施工图：全图总览打卡 + 🎯 专注单排施工模式（完全隐藏其他排、分段计数打卡、蛇形方向、淡显上一排、跳排）
  await click('[data-v=plan]');
  assert.equal(await b.ev(`return document.getElementById('planBar').hidden`), false);
  await click('#rowNext');
  assert.ok((await b.ev(`return document.getElementById('planProg').textContent`)).includes('当前第 1/32 排'));
  await click('#rowDone');
  const progAfter = await b.ev(`return document.getElementById('planProg').textContent`);
  assert.ok(progAfter.includes('已铺 1/32 排') && progAfter.includes('当前第 2/32 排'));
  await click('#planReset');
  assert.ok((await b.ev(`return document.getElementById('planProg').textContent`)).includes('已铺 0/32 排'));

  // 切换到「🎯 专注单排」
  await click('#planModeTabs [data-pm="focus"]');
  assert.equal(await b.ev(`return document.getElementById('stage').hidden`), true, '专注单排应完全隐藏整图画布');
  assert.equal(await b.ev(`return document.getElementById('focusStage').hidden`), false);
  const fH0 = await b.ev(`return document.getElementById('fcv').height`);
  assert.ok(fH0 > 40 && fH0 < 160, `单排画布应仅绘制一排: height=${fH0}`);
  const segCnt = await b.ev(`return document.querySelectorAll('#focusSegs .seg-chip').length`);
  assert.ok(segCnt >= 1, '应生成本排分段计数胶囊');
  // 点击第一个分段胶囊打勾
  await click('#focusSegs .seg-chip');
  assert.equal(await b.ev(`return document.querySelector('#focusSegs .seg-chip').classList.contains('is-done')`), true);
  // 开启「淡显上一排」后若非首排应增高画布
  await click('#fNext');
  const rowAfterNext = await b.ev(`return document.getElementById('focusTitle').textContent`);
  await click('#focusGhost');
  const fHGhost = await b.ev(`return document.getElementById('fcv').height`);
  assert.ok(fHGhost > fH0, '开启淡显上一排后画布应包含上一排参考条');
  await click('#focusGhost');
  // 切换蛇形方向验证方向标签切换
  await b.ev(`const s=document.getElementById('focusDir');s.value='snake';s.dispatchEvent(new Event('change'))`);
  await b.wait(300);
  const dir1 = await b.ev(`return document.getElementById('focusDirBadge').textContent`);
  await click('#fDoneNext');
  const dir2 = await b.ev(`return document.getElementById('focusDirBadge').textContent`);
  assert.notEqual(dir1, dir2, `蛇形方向翻排后应交替方向: ${dir1} vs ${dir2}`);
  assert.ok((await b.ev(`return document.getElementById('planProg').textContent`)).includes('已铺 1/32 排'));
  assert.notEqual(await b.ev(`return document.getElementById('focusTitle').textContent`), rowAfterNext);
  await click('#planReset');
  await click('#planModeTabs [data-pm="full"]');
  assert.equal(await b.ev(`return document.getElementById('stage').hidden`), false); ok('施工图全图打卡 + 🎯 专注单排模式（完全隐藏其他排、分段打卡、蛇形方向与参考排）');
  await click('[data-v=tile]');

  // 清空宽输入框不应触发 1x1 破坏状态
  await tab('gen');
  await b.ev(`const e=document.getElementById('w');e.value='';e.dispatchEvent(new Event('input'))`);
  await b.wait(300);
  assert.equal(await laid(), before);
  await b.ev(`const e=document.getElementById('w');e.value='32';e.dispatchEvent(new Event('change'))`);
  assert.equal(await b.ev(`return document.getElementById('w').value`), '32'); ok('清空尺寸输入不破坏画布');

  // 全 57 种路面性能 + 小/大尺寸施工图
  await tab('mat');
  await click('#addGacha'); await click('#withPrint');
  await tab('gen');
  const tStart = Date.now();
  await set('w', 12);
  await click('[data-v=plan]');
  const smallPlanW = await b.ev(`return document.getElementById('cv').width`);
  assert.ok(smallPlanW >= 560 + 88);
  const zBefore = await b.ev(`return parseFloat(document.getElementById('cv').style.width)`);
  await set('zm', 16);
  const zAfter = await b.ev(`return parseFloat(document.getElementById('cv').style.width)`);
  assert.ok(zAfter > zBefore);
  await set('w', 160);
  assert.ok(Date.now() - tStart < 15000);
  await click('[data-v=tile]');
  const bigTileW = await b.ev(`return document.getElementById('cv').width`);
  assert.equal(bigTileW, 160 * 16); ok('小/大尺寸施工图排版、缩放与移动端显存保护');

  // 分层导出菜单 + 导出弹窗 Esc 关闭
  await set('w', 32);
  await click('#moreExportBtn');
  assert.equal(await b.ev(`return document.getElementById('moreExportMenu').hidden`), false);
  await click('#dlTile');
  assert.equal(await b.ev(`return document.getElementById('moreExportMenu').hidden`), true);
  assert.equal(await b.ev(`return document.getElementById('modal').classList.contains('on')`), true);
  await b.ev(`dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))`);
  await b.wait(200);
  assert.equal(await b.ev(`return document.getElementById('modal').classList.contains('on')`), false); ok('分层导出菜单、保存弹窗与 Esc 关闭');

  // 智能自动调优回归测试
  await b.ev(`document.getElementById('advFold').open = true;`);
  assert.equal(await b.ev(`return document.getElementById('autoTune').checked`), true);
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), false);
  await click('#autoBarClose');
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), true);
  await b.ev(`
    const c = document.createElement('canvas'); c.width = 200; c.height = 150;
    const g = c.getContext('2d');
    const gr = g.createLinearGradient(0, 0, 0, 150);
    gr.addColorStop(0, '#ffffff'); gr.addColorStop(0.5, '#fefefe'); gr.addColorStop(1, '#d2dec0');
    g.fillStyle = gr; g.fillRect(0, 0, 200, 150);
    for (let y = 75; y < 150; y += 2) for (let x = 0; x < 200; x += 2) {
      g.fillStyle = 'rgb(' + Math.min(255, 200 + ((x * 23 + y * 11) % 35)) + ',' + Math.min(255, 205 + ((x + y) % 25)) + ',' + Math.min(255, 185 + ((x * 7) % 30)) + ')';
      g.fillRect(x, y, 2, 2);
    }
    g.fillStyle = '#e89b82'; g.fillRect(30, 85, 50, 45);
    g.fillStyle = '#9dbbe6'; g.fillRect(115, 80, 55, 50);
    const bin = atob(c.toDataURL('image/png').split(',')[1]);
    const u8 = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
    const dt = new DataTransfer(); dt.items.add(new File([u8], 'overexp.png', { type: 'image/png' }));
    const inp = document.getElementById('file'); inp.files = dt.files; inp.dispatchEvent(new Event('change'));
  `);
  await b.wait(1000);
  assert.equal(await b.ev(`return document.getElementById('bg').checked`), false);
  assert.ok(await b.ev(`return +document.getElementById('bri').value < 0`));
  assert.ok((await b.ev(`return document.getElementById('autoBarTxt').textContent`)).includes('过曝'));
  await b.ev(`
    const c = document.createElement('canvas'); c.width = 200; c.height = 160;
    const g = c.getContext('2d');
    g.fillStyle = '#ffffff'; g.fillRect(0, 0, 200, 160);
    g.strokeStyle = '#141414'; g.lineWidth = 3;
    g.beginPath(); g.arc(100, 85, 48, 0, Math.PI * 2); g.stroke();
    g.beginPath(); g.arc(82, 78, 5, 0, Math.PI * 2); g.fill();
    g.beginPath(); g.arc(118, 78, 5, 0, Math.PI * 2); g.fill();
    const bin = atob(c.toDataURL('image/png').split(',')[1]);
    const u8 = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
    const dt = new DataTransfer(); dt.items.add(new File([u8], 'sketch.png', { type: 'image/png' }));
    const inp = document.getElementById('file'); inp.files = dt.files; inp.dispatchEvent(new Event('change'));
  `);
  await b.wait(1000);
  assert.equal(await b.ev(`return document.querySelector('#modeTabs button.on').dataset.m`), 'line');
  await b.ev(`
    const c = document.createElement('canvas'); c.width = 200; c.height = 200;
    const g = c.getContext('2d');
    g.fillStyle = '#08080a'; g.fillRect(0, 0, 200, 200);
    // 模拟黑底白发红衣半身 Q 版小人（底部衣服紧贴底边）
    g.fillStyle = '#f2f4f8'; g.beginPath(); g.arc(100, 78, 52, 0, Math.PI * 2); g.fill();
    g.fillStyle = '#fde0cc'; g.beginPath(); g.arc(100, 92, 34, 0, Math.PI * 2); g.fill();
    g.fillStyle = '#c83a3a'; g.fillRect(58, 124, 84, 76);
    g.fillStyle = '#1e1a22'; g.fillRect(76, 134, 48, 66);
    const bin = atob(c.toDataURL('image/png').split(',')[1]);
    const u8 = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
    const dt = new DataTransfer(); dt.items.add(new File([u8], 'black_chibi.png', { type: 'image/png' }));
    const inp = document.getElementById('file'); inp.files = dt.files; inp.dispatchEvent(new Event('change'));
  `);
  await b.wait(1000);
  assert.equal(await b.ev(`return document.getElementById('bg').checked`), true, '黑底半身二次元图应自动开启去背景，不铺满黑柏油路');
  await click('#autoTune');
  await click('[data-m=color]');
  await b.upload('#file', at('sample.png')); await b.wait(900);
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), true);
  await click('#reTune');
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), false);

  await click('#autoTune');
  // 白底白发角色：不能当成过曝去压暗，也不能关掉去背景
  const put = draw => b.ev(`
    const c = document.createElement('canvas'); c.width = 240; c.height = 240; const g = c.getContext('2d'); ${draw}
    const bin = atob(c.toDataURL('image/png').split(',')[1]), u8 = Uint8Array.from(bin, x => x.charCodeAt(0));
    const dt = new DataTransfer(); dt.items.add(new File([u8], 'a.png', { type: 'image/png' }));
    const inp = document.getElementById('file'); inp.files = dt.files; inp.dispatchEvent(new Event('change'));`).then(() => b.wait(900));
  const cfg = () => b.ev(`const v = id => +document.getElementById(id).value, c = id => document.getElementById(id).checked; return { bg: c('bg'), bri: v('bri'), con: v('con'), k: v('k'), tol: v('tol'), long: Math.max(v('w'), v('h')), clean: c('clean'), mode: document.querySelector('#modeTabs .on').dataset.m }`);
  const white = `g.fillStyle='#fff';g.fillRect(0,0,240,240);g.lineWidth=5;g.strokeStyle='#3a3048';
    for(const [x,y,r,f] of [[120,95,70,'#f4f1f8'],[120,110,46,'#fdeee6'],[120,195,38,'#fafafc']]){g.beginPath();g.arc(x,y,r,0,7);g.fillStyle=f;g.fill();g.stroke()}
    g.fillStyle='#5a86d8';g.fillRect(96,104,12,18);g.fillRect(132,104,12,18);g.fillStyle='#e8637e';g.fillRect(108,170,24,14);`;
  await put(white);
  let t = await cfg(); assert.equal(t.bg, true); assert.equal(t.bri, 0); assert.equal(t.mode, 'color');
  // 中间亮四周暗的渐变底：抠不干净就不抠，不能留一圈脏底
  await put(`const r=g.createRadialGradient(120,120,10,120,120,170);r.addColorStop(0,'#3c3552');r.addColorStop(1,'#000');g.fillStyle=r;g.fillRect(0,0,240,240);g.fillStyle='#e8a33a';g.fillRect(95,95,50,50);`);
  t = await cfg(); assert.ok(!t.bg || t.tol > 13, '渐变底不该用默认容差硬抠');
  // 改过的习惯设置换图后保留；看得见改了什么；一键改回；认错可以换类型
  await b.ev(`const w = document.getElementById('w'); w.value = 50; w.dispatchEvent(new Event('input')); w.dispatchEvent(new Event('change')); const k = document.getElementById('k'); k.value = 7; k.dispatchEvent(new Event('input')); k.dispatchEvent(new Event('change'));`);
  await b.wait(400); const mine = await cfg();
  await put(white); t = await cfg();
  assert.equal(t.long, 50); assert.equal(t.k, 7); assert.equal(t.bg, true);
  assert.match(await b.ev(`return document.getElementById('autoBarTxt').textContent`), /你改过的.*颜色数.*没动/);
  await click('[data-kind=photo]'); await b.wait(500);
  assert.equal(await b.ev(`return document.querySelector('#autoKinds .on').dataset.kind`), 'photo'); assert.equal((await cfg()).k, 14);
  await click('#autoUndo'); await b.wait(500);
  assert.deepEqual(await cfg(), mine); assert.equal(await b.ev(`return document.getElementById('autoUndo').hidden`), true);
  await click('#flipX'); await b.wait(300); await click('#reTune'); await b.wait(500);
  assert.equal(await b.ev(`return document.getElementById('flipX').classList.contains('on')`), true, '重新调优不该把用户翻好的方向弄丢');
  ok('上传自动调好设置：黑底、白底、渐变底、过曝都判得对，能看到改动、换类型、一键改回，手动改过的保留');

  for (const v of ['orig', 'pix', 'tile', 'plan']) { await click(`[data-v=${v}]`); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0); }
  ok('四个视图');
  // 工程里带的颜色和设置只算那份工程的：换张图、关掉重开，都还是自己平时的
  const home = async () => { await b.send('Page.navigate', {url: pathToFileURL(at('../index.html')).href}); await b.wait(1200); };
  const saved = () => b.ev(`return [localStorage.getItem('pt_custom'), localStorage.getItem('pt_pal')]`);
  const now = async () => ({ ...await cfg(), list: await b.ev(`return document.getElementById('list').innerText + document.getElementById('custList').innerText + document.querySelector('#groundBtns .on').dataset.gr`) });
  const addColor = async name => { await b.ev(`document.getElementById('customFold').open = true; document.getElementById('custName').value = '${name}'; document.getElementById('custCol').value = '#ff3366'`); await click('#addCust'); };
  const layers = id => [0, 1, 2].map(i => ({ id: id + i, name: `第${i + 1}层`, rgb: [90 + i * 60, 150, 200 - i * 60], style: 'block' }));
  const openProj = async () => { await b.ev(`
    const custom = ${JSON.stringify(layers('lay-'))}, img = document.getElementById('sampleImg').textContent.trim();
    const dt = new DataTransfer(); dt.items.add(new File([JSON.stringify({ img, w: 20, h: 20, k: 24, matMode: 'mix', groundKey: 'snow', custom, on: custom.map(c => c.id) })], 'p.json'));
    const inp = document.getElementById('projFile'); inp.files = dt.files; inp.dispatchEvent(new Event('change'));`); await b.wait(1200); };
  await home(); await click('#addGacha'); await addColor('我的颜色');
  await b.upload('#file', at('sample.png')); await b.wait(1500);
  const usual = await now(), kept = await saved(); assert.match(usual.list, /我的颜色/);
  await openProj(); const inProj = await now();
  assert.match(inProj.list, /第2层[^]*snow$/); assert.doesNotMatch(inProj.list, /路 ×|我的颜色/); assert.equal(inProj.long, 20);
  assert.deepEqual(await saved(), kept, '打开工程不该改掉自己存的材料');
  await addColor('新加的'); assert.match((await saved())[0], /我的颜色.*新加的/); assert.doesNotMatch((await saved())[0], /第.层/);
  await b.ev(`document.querySelector('#custList .cust-item:last-child [data-del]').click()`); await b.wait(400); assert.deepEqual(await saved(), kept);
  await b.upload('#file', at('sample.png')); await b.wait(1500); assert.deepEqual(await now(), usual);
  await home(); await b.upload('#file', at('sample.png')); await b.wait(1500); assert.deepEqual(await now(), usual);
  // 旧版读过「地形蓝图」以后，存下来的全是「第几层」：打开就自己清掉，用回默认的免费路面
  await b.ev(`localStorage.clear()`); await home(); await b.upload('#file', at('sample.png')); await b.wait(1500); const fresh = await now();
  await b.ev(`const c = ${JSON.stringify(layers('terr-L'))}; localStorage.setItem('pt_custom', JSON.stringify(c)); localStorage.setItem('pt_pal', JSON.stringify(c.map(x => x.id)))`);
  await home(); await b.upload('#file', at('sample.png')); await b.wait(1500); assert.deepEqual(await now(), fresh); assert.match(fresh.list, /路 ×/);
  assert.doesNotMatch((await saved()).join(), /terr-/); assert.match((await saved())[1], /path-/);
  ok('打开别人的工程不会换掉自己平时用的材料，旧版留下的「第几层」会自己清掉');

  assert.deepEqual(b.errors, []); ok('没有脚本错误');
} finally { await b.close(); }
