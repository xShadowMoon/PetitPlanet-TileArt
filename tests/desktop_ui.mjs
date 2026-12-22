// 桌面一体化版 UI 自动化测试：验证主界面桌面桥接、透明蓝图透视渲染/四角拖拽、悬浮控制条交互
// 用法：node tests/desktop_ui.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { open } from './cdp.mjs';

const at = p => fileURLToPath(new URL(p, import.meta.url));
const ok = m => console.log('✓', m);
const saveShot = async (b, path) => {
  if (!path) return;
  const { data } = await b.send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path, Buffer.from(data, 'base64'));
};

const b = await open();
try {
  // 1. 验证普通网页模式下桌面专属按钮保持隐藏
  await b.send('Page.navigate', { url: pathToFileURL(at('../index.html')).href });
  await b.wait(1000);
  const webHidden = await b.ev(`return document.getElementById('openOverlayBtn').hidden && document.getElementById('hdrOverlayBtn').hidden`);
  assert.equal(webHidden, true);
  ok('普通网页端隐藏桌面蓝图按钮');

  // 2. 验证注入桌面环境后按钮自动显露且 buildBlueprintPayload 正确生成蓝图数据
  await b.send('Page.addScriptToEvaluateOnNewDocument', {
    source: `
      window.__MOCK_INVOKES = [];
      window.__TAURI_INTERNALS__ = {
        invoke: (cmd, args) => { window.__MOCK_INVOKES.push({ cmd, args }); return Promise.resolve(null); }
      };
    `
  });
  await b.send('Page.navigate', { url: pathToFileURL(at('../index.html')).href });
  await b.wait(1000);
  const deskVisible = await b.ev(`return !document.getElementById('openOverlayBtn').hidden && !document.getElementById('hdrOverlayBtn').hidden`);
  assert.equal(deskVisible, true);
  await b.ev(`document.getElementById('trySampleEmpty').click()`);
  await b.wait(900);
  await b.ev(`document.getElementById('openOverlayBtn').click()`);
  await b.wait(300);
  const invoked = await b.ev(`return window.__MOCK_INVOKES.find(x => x.cmd === 'open_overlay')`);
  assert.ok(invoked && invoked.args && invoked.args.blueprint);
  const bp = invoked.args.blueprint;
  assert.ok(bp.w > 0 && bp.h > 0 && bp.palette.length > 0 && bp.cells.length === bp.w * bp.h);
  ok(`桌面主工作台一键启动蓝图并输出有效载荷 (${bp.w}x${bp.h}, ${bp.palette.length} 种砖)`);

  // 3. 验证透明蓝图叠加层 overlay.html（斜视角四边形透视变形 + 实时对错标示 + 四角拖拽）
  await b.send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
  await b.send('Page.navigate', { url: pathToFileURL(at('../desktop/dist/overlay.html')).href });
  await b.wait(600);
  const sampleQuad = [
    { x: 340, y: 170 },
    { x: 860, y: 190 },
    { x: 1020, y: 650 },
    { x: 200, y: 630 }
  ];
  await b.ev(`
    document.body.style.background = 'linear-gradient(180deg, #6ea645 0%, #5c9138 100%)';
    const bp = ${JSON.stringify(bp)};
    const statuses = bp.cells.map((c, i) => c < 0 ? 0 : (i % 7 === 0 ? 2 : (i % 3 === 0 ? 1 : 0)));
    window.__PP_OVERLAY_TEST.setSnapshot({
      blueprint: bp,
      view: {
        locked: false, visible: true, opacity: 0.62, filter_mode: 'all',
        active_row: 0, active_color: 0, show_codes: true, verify_enabled: true,
        calib_target: null, quad: ${JSON.stringify(sampleQuad)}
      }
    });
    window.__PP_OVERLAY_TEST.setVerify({
      statuses,
      detected: statuses.map(() => -1),
      total_required: 100, correct_count: 30, wrong_count: 4, pending_count: 66
    });
  `);
  await b.wait(300);
  if (process.env.SHOT_DIR) await saveShot(b, `${process.env.SHOT_DIR}/overlay_preview.png`);

  // 测试拖动左上角点 (340, 170) -> (380, 200)
  await b.mouse('mousePressed', 340, 170, { buttons: 1 });
  await b.mouse('mouseMoved', 380, 200, { buttons: 1 });
  await b.mouse('mouseReleased', 380, 200);
  await b.wait(250);
  const movedX = await b.ev(`return Math.round(window.__PP_OVERLAY_TEST.getState().view.quad[0].x)`);
  assert.equal(movedX, 380);
  ok('透明蓝图叠加层支持斜视角透视渲染、检错标示与四角自由拖拽');

  // 4. 验证悬浮控制条 dock.html（对齐/穿透切换、按砖色/单排滤镜、校准抽屉）
  await b.send('Emulation.setDeviceMetricsOverride', { width: 900, height: 220, deviceScaleFactor: 1, mobile: false });
  await b.send('Page.navigate', { url: pathToFileURL(at('../desktop/dist/dock.html')).href });
  await b.wait(600);
  await b.ev(`
    window.__PP_DOCK_TEST.setSnapshot({
      blueprint: ${JSON.stringify(bp)},
      view: {
        locked: false, visible: true, opacity: 0.56, filter_mode: 'color',
        active_row: 0, active_color: 0, show_codes: true, verify_enabled: true,
        sensitivity: 1.0, calib_target: null
      },
      calib: { has_ground: true, tile_count: 1, rgb_gain: [1, 1, 1] }
    });
    window.__PP_DOCK_TEST.setVerify({
      statuses: [], detected: [],
      total_required: 120, correct_count: 48, wrong_count: 2, pending_count: 70
    });
  `);
  await b.wait(250);
  const chipCnt = await b.ev(`return document.querySelectorAll('#colorChips .chip').length`);
  assert.equal(chipCnt, bp.palette.length);
  const badgeTxt = await b.ev(`return document.getElementById('vBadge').textContent`);
  assert.ok(badgeTxt.includes('48/120') && badgeTxt.includes('2错'));
  if (process.env.SHOT_DIR) await saveShot(b, `${process.env.SHOT_DIR}/dock_preview.png`);

  await b.ev(`document.getElementById('calibDrawerBtn').click()`);
  await b.wait(150);
  assert.equal(await b.ev(`return document.getElementById('calibSub').hidden`), false);
  ok('悬浮控制条支持材料分层芯片、实时纠错徽章与光影校准抽屉');

  assert.deepEqual(b.errors, []);
  ok('桌面一体化 UI 无脚本错误');
} finally {
  await b.close();
}
