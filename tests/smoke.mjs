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
  // 内置示例图按钮可直接加载
  await click('#trySampleEmpty'); await b.wait(800);
  assert.ok(await laid() > 0); ok('内置示例图一键试用');

  await b.upload('#file', at('sample.png')); await b.wait(1500);
  assert.ok(await laid() > 0); ok('上传后生成地砖画');
  assert.equal(await b.ev(`return document.getElementById('grass').checked`), false); ok('草地默认不参与配色');

  // 兼容安卓/内置浏览器 file.type 为空的图片上传，以及坏图报错提示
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
  assert.equal(await b.ev(`return document.getElementById('upMsg').hidden`), true); ok('兼容空 MIME 图片上传');
  await b.upload('#file', at('sample.png')); await b.wait(1000);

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
  await click('#undo2'); assert.equal(await laid(), before);
  await click('#redo2'); assert.equal(await laid(), before - 1);
  await click('#undo2'); assert.equal(await laid(), before); ok('画笔、撤销和重做');

  // 笔刷大小 2x2 与左右对称画笔
  await click('[data-bs="2"]');
  await cell(.5, .45);
  assert.equal(await laid(), before - 4);
  await click('#undo2'); assert.equal(await laid(), before);
  await click('[data-bs="1"]');
  await click('#sym');
  await cell(.35, .45);
  assert.equal(await laid(), before - 2);
  await click('#undo2'); await click('#sym'); assert.equal(await laid(), before); ok('笔刷大小与左右对称画笔');

  // 像素图下选画笔应自动切回地砖效果，不会隐形修改
  await click('[data-v=pix]');
  await click('[data-t=brush]');
  await click('[data-t=brush]');
  assert.equal(await b.ev(`return document.querySelector('#tabs button.on').dataset.v`), 'tile'); ok('像素图切画笔自动切回地砖效果');

  // 焦点在复选框上时 Ctrl+Z 依然可用
  await cell(.5, .45); assert.equal(await laid(), before - 1);
  await b.ev(`document.getElementById('grid').focus(); dispatchEvent(new KeyboardEvent('keydown', {key: 'Z', ctrlKey: true, bubbles: true}))`);
  await b.wait(300);
  assert.equal(await laid(), before); ok('复选框聚焦与大写锁定时 Ctrl+Z 撤销');

  // 区域填充与同类全换
  await click('[data-t=pick]'); await cell(.5, .45);
  assert.equal(await b.ev(`return document.querySelector('.tools button.on').dataset.t`), 'brush'); ok('吸管');
  await click('[data-t=bucket]'); await click('#brush button'); await cell(.5, .45);
  const afterBucket = await laid(); assert.ok(afterBucket < before);
  await click('#undo2'); assert.equal(await laid(), before); ok('区域填充和撤销');
  await click('[data-t=fill]'); await click('#brush button'); await cell(.5, .45);
  assert.ok(await laid() < before - 1); await click('#clearOver'); assert.equal(await laid(), before); ok('同类全换和清掉手动修改');

  // 画面微调（亮度 / 翻转 / 旋转 / 重置）与远景缩略图
  assert.equal(await b.ev(`return document.getElementById('minimap').hidden`), false);
  assert.ok(await b.ev(`return document.getElementById('mcv').width`) > 0);
  await click('#mini');
  assert.equal(await b.ev(`return document.getElementById('minimap').hidden`), true);
  await click('#mini'); ok('远景缩略图');

  await set('bri', 15);
  await click('#flipX');
  await click('#rot90');
  assert.equal(await b.ev(`return document.getElementById('rot90').textContent`), '旋转 90°');
  await click('#resetAdj');
  assert.equal(await b.ev(`return document.getElementById('bri').value`), '0'); ok('画面微调与翻转旋转');

  // 抖动、色域适配、近似色拉开、细线稿增强、杂点清理、快捷尺寸、紧贴裁剪、网格线、材料高亮、主题切换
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

  // 近看也清楚：默认关闭以保细节，打开后路面种类不增反减，关掉恢复
  const kinds = () => b.ev(`return document.querySelectorAll('#list button').length`);
  await click('[data-v=tile]');
  assert.equal(await b.ev(`return document.getElementById('clear').checked`), false);
  const k0 = await kinds();
  await click('#clear'); assert.ok(await laid() > 0); const k1 = await kinds(); assert.ok(k1 <= k0);
  await click('#clear'); assert.equal(await kinds(), k0); ok('近看也清楚（默认关闭，可按需开启）');

  // 线条画 / 线稿模式：只用 1 种路面勾勒轮廓，支持灵敏度、粗细、提取方式、自定义底砖并可切回彩色模式
  await click('[data-m=line]');
  assert.equal(await b.ev(`return document.getElementById('lineOpts').hidden`), false);
  const lineLaid = await laid();
  assert.ok(lineLaid > 0 && lineLaid < before, `线条画应大幅省砖: ${lineLaid} < ${before}`);
  assert.equal(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`), 1);
  await click('[data-lt="3"]');
  assert.ok(await laid() > lineLaid, '加粗线条应增加铺砖数');
  await click('[data-lt="1"]');
  await click('[data-ls="ink"]'); assert.ok(await laid() > 0);
  await click('[data-ls="edge"]'); assert.ok(await laid() > 0);
  await click('[data-ls="auto"]');
  await click('#lineFillBtn');
  await click('#lineFillGrid [data-pid="path-maizeglow-brick"]');
  assert.equal(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`), 2);
  await click('#lineFillBtn');
  await click('#lineFillGrid [data-pid="grass"]');
  // 绿茵白线印花模式：自动拼接直线/弧线/倒角/T字/十字并叠铺在底砖上
  await click('[data-lstyle="field"]');
  assert.equal(await b.ev(`return document.getElementById('fieldCornerRow').hidden`), false);
  const ovCnt = await b.ev(`return +document.getElementById('stats').innerText.match(/含绿茵印花\\s*(\\d+)/)[1]`);
  assert.ok(ovCnt > 0, `绿茵白线印花数量应大于 0: ${ovCnt}`);
  await click('[data-fc="corner"]');
  assert.ok(await b.ev(`return !!document.querySelector('#list [data-hl="print-field-corner"]')`), '切直角风格应使用绿茵倒角印花');
  await click('[data-fc="arc"]');
  await click('[data-fb="color"]');
  assert.ok(await b.ev(`return +document.getElementById('stats').innerText.match(/用到\\s*(\\d+)/)[1]`) >= 3, '彩色原图底板应包含多色底砖和绿茵印花');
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
  assert.equal(await b.ev(`return document.getElementById('colorOpts').hidden`), false);
  assert.equal(await laid(), before); ok('线条画 / 线稿模式（路面块线条 + 绿茵白线印花自动拼接与底砖叠铺）');

  // 种花花海模式（93 种官方花卉、品质筛选与快捷预设）+ 自定义颜色 + 空地背景切换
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
  // 添加自定义颜色并切「仅用自定义色」，然后删除恢复
  await b.ev(`document.getElementById('customFold').open = true; document.getElementById('custName').value = '测试花色'; document.getElementById('custCol').value = '#ff3366'`);
  await click('#addCust');
  assert.equal(await b.ev(`return document.querySelectorAll('#custList .cust-item').length`), 1);
  await click('#onlyCust');
  assert.ok((await b.ev(`return document.getElementById('list').innerText`)).includes('测试花色'));
  await click('#clearCust');
  assert.equal(await b.ev(`return document.querySelectorAll('#custList .cust-item').length`), 0);
  // 空地背景切换（雪地 → 恢复草地）
  await click('[data-gr="snow"]');
  assert.ok((await b.ev(`return document.getElementById('list').innerText`)).includes('雪地'));
  await click('[data-gr="grass"]');
  // 切回地砖路面模式并恢复默认
  await click('[data-mat="road"]');
  await click('#allRoad');
  assert.equal(await laid(), before); ok('种花花海（93种花按品质筛选）、自定义颜色与空地背景切换');

  // 游戏视角：按「一屏几格」放大画布，改格数跟着变，拖缩放条自动退出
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

  // 有边框的路面在选路面里有标记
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

  // 互动施工打卡与逐行标尺
  await click('[data-v=plan]');
  assert.equal(await b.ev(`return document.getElementById('planBar').hidden`), false);
  await click('#rowNext');
  assert.ok((await b.ev(`return document.getElementById('planProg').textContent`)).includes('当前第 1/32 行'));
  await click('#rowDone');
  const progAfter = await b.ev(`return document.getElementById('planProg').textContent`);
  assert.ok(progAfter.includes('已铺 1/32 行') && progAfter.includes('当前第 2/32 行'));
  await click('#planReset');
  assert.ok((await b.ev(`return document.getElementById('planProg').textContent`)).includes('已铺 0/32 行')); ok('互动施工逐行标尺与打卡进度');
  await click('[data-v=tile]');

  // 清空宽输入框不应触发 1x1 破坏状态
  await b.ev(`const e=document.getElementById('w');e.value='';e.dispatchEvent(new Event('input'))`);
  await b.wait(300);
  assert.equal(await laid(), before);
  await b.ev(`const e=document.getElementById('w');e.dispatchEvent(new Event('change'))`);
  assert.equal(await b.ev(`return document.getElementById('w').value`), '32'); ok('清空尺寸输入不破坏画布');

  // 全 57 种路面性能 + 小尺寸/大尺寸施工图与缩放
  await click('#addGacha'); await click('#withPrint');
  const tStart = Date.now();
  await set('w', 12);
  await click('[data-v=plan]');
  const smallPlanW = await b.ev(`return document.getElementById('cv').width`);
  assert.ok(smallPlanW >= 560 + 88, `小尺寸施工图宽度应保证图例不重叠: ${smallPlanW}`);
  const zBefore = await b.ev(`return parseFloat(document.getElementById('cv').style.width)`);
  await set('zm', 16);
  const zAfter = await b.ev(`return parseFloat(document.getElementById('cv').style.width)`);
  assert.ok(zAfter > zBefore, '施工图视图缩放条应生效');
  await set('w', 160);
  assert.ok(Date.now() - tStart < 15000, '全量贴图与大尺寸重算性能正常');
  await click('[data-v=tile]');
  const bigTileW = await b.ev(`return document.getElementById('cv').width`);
  assert.equal(bigTileW, 160 * 16, '大尺寸地砖预览自动降到 16px 防移动端超限'); ok('小/大尺寸施工图排版、缩放与移动端显存保护');

  // 导出弹窗 Esc 关闭
  await set('w', 32);
  await click('#dlPlan');
  assert.equal(await b.ev(`return document.getElementById('modal').classList.contains('on')`), true);
  await b.ev(`dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))`);
  await b.wait(200);
  assert.equal(await b.ev(`return document.getElementById('modal').classList.contains('on')`), false); ok('保存弹窗与 Esc 关闭');

  // 智能自动调优：过曝图自动关去背+降亮度，黑白线稿自动切线条画，关闭开关后保留用户设置，点「智能调优」可重新匹配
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
  assert.equal(await b.ev(`return document.getElementById('bg').checked`), false, '过曝图应自动关闭自动去背景');
  assert.ok(await b.ev(`return +document.getElementById('bri').value < 0`), '过曝图应自动微降亮度');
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
  assert.equal(await b.ev(`return document.querySelector('#modeTabs button.on').dataset.m`), 'line', '黑白线稿应自动切到线条画模式');
  await click('#autoTune');
  await click('[data-m=color]');
  await b.upload('#file', at('sample.png')); await b.wait(900);
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), true, '关闭自动调优后上传不再覆盖提示条');
  await click('#reTune');
  assert.equal(await b.ev(`return document.getElementById('autoBar').hidden`), false, '点击智能调优可重新匹配参数');
  await click('#autoTune'); ok('上传自动识别图片类型并匹配最优参数（过曝图/线稿/开关控制）');

  for (const v of ['orig', 'pix', 'tile', 'plan']) { await click(`[data-v=${v}]`); assert.ok(await b.ev(`return document.getElementById('cv').width`) > 0); }
  ok('四个视图');
  assert.deepEqual(b.errors, []); ok('没有脚本错误');
} finally { await b.close(); }
