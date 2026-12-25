// 三个悬浮窗共用：和主程序通信、矩阵、分块
(() => {
  'use strict';
  const T = window.__TAURI__ || null, I = window.__TAURI_INTERNALS__ || null;
  const invoke = (cmd, args) => {
    const f = T?.core?.invoke || I?.invoke;
    return f ? Promise.resolve(f(cmd, args || {})).catch(e => { console.warn(cmd, e); return null; }) : Promise.resolve(null);
  };
  const listen = (evt, cb) => T?.event?.listen ? T.event.listen(evt, e => cb(e.payload)) : null;
  const send = (evt, p) => T?.event?.emit ? T.event.emit(evt, p) : null;

  // 3×3 矩阵，按行存
  const mul = (a, b) => {
    const r = new Array(9);
    for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r[i * 3 + j] = a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j];
    return r;
  };
  const inv = m => {
    const [a, b, c, d, e, f, g, h, i] = m, A = e * i - f * h, B = f * g - d * i, C = d * h - e * g, t = a * A + b * B + c * C;
    if (!t || !isFinite(t)) return null;
    return [A / t, (c * h - b * i) / t, (b * f - c * e) / t, B / t, (a * i - c * g) / t, (c * d - a * f) / t, C / t, (b * g - a * h) / t, (a * e - b * d) / t];
  };
  const at = (m, x, y) => {
    const w = m[6] * x + m[7] * y + m[8];
    return { x: (m[0] * x + m[1] * y + m[2]) / w, y: (m[3] * x + m[4] * y + m[5]) / w, w };
  };
  const move = (x, y) => [1, 0, x, 0, 1, y, 0, 0, 1];
  const scale = k => [k, 0, 0, 0, k, 0, 0, 0, 1];
  // 四对点 -> 透视矩阵
  const fit4 = (src, dst) => {
    const M = [];
    src.forEach((s, i) => {
      const d = dst[i];
      M.push([s.x, s.y, 1, 0, 0, 0, -s.x * d.x, -s.y * d.x, d.x], [0, 0, 0, s.x, s.y, 1, -s.x * d.y, -s.y * d.y, d.y]);
    });
    for (let c = 0; c < 8; c++) {
      let p = c;
      for (let r = c + 1; r < 8; r++) if (Math.abs(M[r][c]) > Math.abs(M[p][c])) p = r;
      if (Math.abs(M[p][c]) < 1e-9) return null;
      [M[c], M[p]] = [M[p], M[c]];
      for (let r = 0; r < 8; r++) {
        if (r === c) continue;
        const k = M[r][c] / M[c][c];
        for (let j = c; j < 9; j++) M[r][j] -= k * M[c][j];
      }
    }
    return [...M.map((r, i) => r[8] / r[i]), 1];
  };

  // 分块：相邻两块重叠 1 排，方便对着上一块接着铺
  const slices = (h, size) => {
    const out = [], n = Math.max(4, size);
    for (let s = 0; ; s += n - 1) {
      out.push([s, Math.min(h, s + n)]);
      if (s + n >= h) return out;
    }
  };
  const rowsOf = (bp, v) => {
    if (!bp || !v.slice_on) return [0, bp ? bp.h : 0];
    const s = Math.min(v.slice_start, bp.h - 1);
    return [s, Math.min(bp.h, s + Math.max(4, v.slice_size))];
  };
  // 只比一块宽一点点就不切（和主程序的规则一致）
  const colsOf = (bp, v) => {
    const n = Math.max(4, v.slice_w || 26);
    if (!bp || !v.slice_on || bp.w <= n + 2) return [0, bp ? bp.w : 0];
    const s = Math.min(v.slice_col || 0, bp.w - 1);
    return [s, Math.min(bp.w, s + n)];
  };
  // 所有分块：ys/xs 是每行每列块的范围，i/j 是当前在第几行第几列
  const blocks = (bp, v) => {
    const n = Math.max(4, v.slice_w || 26);
    const ys = v.slice_on ? slices(bp.h, v.slice_size) : [[0, bp.h]], xs = v.slice_on && bp.w > n + 2 ? slices(bp.w, n) : [[0, bp.w]];
    const near = (l, s) => l.reduce((k, r, i) => Math.abs(r[0] - s) < Math.abs(l[k][0] - s) ? i : k, 0);
    return { ys, xs, i: near(ys, v.slice_start), j: near(xs, v.slice_col || 0) };
  };

  // 共用的状态：主程序发来什么就更新什么，然后通知界面
  const S = { bp: null, view: {}, pose: { m: null, st: 'ok', rev: 0 }, prog: { statuses: [], detected: [], other: [], left: [], total: 0, correct: 0, wrong: 0, unsure: 0 }, msg: { text: '', kind: 'info' }, cursor: null, rev: 0 };
  const start = on => {
    // 自己刚拖过、主程序还没跟上时发来的旧位置不要用
    const pose = q => { S.pose = q.rev >= S.rev ? q : { ...S.pose, st: q.st }; S.rev = Math.max(S.rev, q.rev); };
    const upd = (what, p) => {
      if (what === 'snapshot') { if (!p) return; S.bp = p.blueprint; S.view = p.view; pose(p.pose); S.prog = p.progress; S.msg = p.msg; S.cursor = null; }
      else if (what === 'view') { S.view = p.view; pose(p.pose); S.msg = p.msg; }
      else if (what === 'pose') pose(p);
      else if (what === 'progress') S.prog = p;
      else if (what === 'cursor') S.cursor = p;
      on(what, p);
    };
    for (const w of ['snapshot', 'view', 'pose', 'progress', 'cursor', 'flash', 'corners', 'mark']) listen('bp-' + w, p => upd(w, p));
    invoke('get_snapshot').then(p => { if (p && p.blueprint) upd('snapshot', p); });
    window.__PP_TEST = { S, upd };
  };
  // 窗口大小跟着内容走
  const autosize = (label, el) => {
    let last = '';
    const f = () => {
      // 屏幕太窄放不下，就整个缩小一点
      const room = (screen.availWidth || 9999) - 16, z = Math.min(1, room / (el.offsetWidth || 1));
      if (Math.abs(z - (+el.style.zoom || 1)) > 0.01) el.style.zoom = z;
      const r = el.getBoundingClientRect(), k = Math.ceil(r.width) + 'x' + Math.ceil(r.height) + '@' + devicePixelRatio;
      if (k === last || !r.width) return;
      last = k;
      // 换成屏幕像素再报：系统把文字调大时，页面里的 1 像素比显示器缩放算出来的大，按老办法报会切掉一截
      const d = devicePixelRatio || 1;
      invoke('resize_panel', { label, width: Math.ceil(r.width * d), height: Math.ceil(r.height * d) });
    };
    new ResizeObserver(f).observe(el);
    addEventListener('resize', f);
    f();
  };
  // 鼠标移开就缩小，移上来再展开。can 说现在能不能缩，cb 收到要不要缩
  const roll = (can, cb) => {
    let hot = true, inside = false, held = false, t = 0;
    const off = () => { try { return localStorage.getItem('pp_roll') === '0'; } catch { return false; } };
    const tell = () => cb(!hot && !off() && can());
    const go = (v, ms) => { clearTimeout(t); t = setTimeout(() => { if (!v && held) return go(v, ms); hot = v; tell(); }, ms); };
    const enter = () => { if (!inside) { inside = true; go(true, 120); } };
    addEventListener('mousemove', enter); document.documentElement.addEventListener('mouseenter', enter);
    document.documentElement.addEventListener('mouseleave', () => { inside = false; go(false, 600); });
    addEventListener('pointerdown', () => { held = true; }); addEventListener('pointerup', () => { held = false; }); addEventListener('pointercancel', () => { held = false; });
    addEventListener('storage', tell);
    // 展开给人看几秒再缩
    const show = () => { hot = true; tell(); if (!inside) go(false, 4000); };
    show();
    return { tell, show };
  };
  addEventListener('contextmenu', e => e.preventDefault());
  window.PP = { invoke, listen, send, mul, inv, at, move, scale, fit4, slices, rowsOf, colsOf, blocks, S, start, autosize, roll };
})();
