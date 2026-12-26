// 谷地工坊蓝图（地形 + 物品）：每格现在第几层、要改到第几层、物品分布、分步施工与 3D 投影画法。
// 每格一个字符：0~9 是第几层的地，a~j 是第几层的水；0 是岛上最低的地（游戏里叫第 1 层，所以给人看时都加 1）。
(root => {
  'use strict';
  const lv = c => c >= 97 ? c - 97 : c - 48, wet = c => c >= 97, land = l => 48 + l;
  const isObjPart = p => typeof p === 'string' && p.startsWith('obj:');

  const OBJ_GROUPS = [
    { key: 'road', id: 'obj:road', title: '铺路与印花', short: '路面' },
    { key: 'struct', id: 'obj:struct', title: '摆建筑 / 桥 / 斜坡', short: '建筑' },
    { key: 'decor', id: 'obj:decor', title: '摆家具与装饰', short: '装饰' },
    { key: 'plant', id: 'obj:plant', title: '种树 / 花 / 作物', short: '植物' },
  ];
  const GROUP_NAME = Object.fromEntries(OBJ_GROUPS.map(g => [g.key, g.short]));
  const OCOL = {
    struct: { top: 'rgba(245,158,11,.56)', side: ['rgba(180,83,9,.72)', 'rgba(217,119,6,.72)'], edge: '#fef08a', tag: '#78350f', dot: '#f59e0b', h: 0.78 },
    road:   { top: 'rgba(14,165,233,.46)', side: ['rgba(3,105,161,.62)', 'rgba(2,132,199,.62)'], edge: '#bae6fd', tag: '#0c4a6e', dot: '#0ea5e9', h: 0.04 },
    decor:  { top: 'rgba(168,85,247,.52)', side: ['rgba(107,33,168,.68)', 'rgba(126,34,206,.68)'], edge: '#f3e8ff', tag: '#581c87', dot: '#a855f7', h: 0.48 },
    plant:  { top: 'rgba(34,197,94,.52)',  side: ['rgba(21,128,61,.68)', 'rgba(22,163,74,.68)'], edge: '#dcfce7', tag: '#14532d', dot: '#22c55e', h: 0.42 },
  };
  const DIR_NAME = { 0: '朝南 ↓', 90: '朝西 ←', 180: '朝北 ↑', 270: '朝东 →' };

  // 蓝图和进度 -> 数组与物品状态
  const cache = {};
  function doneKey(arr, n) {
    if (!n || !arr || !arr.length) return '';
    let s = '';
    for (let i = 0; i < n; i++) s += arr[i] ? '1' : '0';
    return s;
  }
  function load(bp, ground, itemDone) {
    const t = bp.terrain, g = ground || t.now, items = Array.isArray(t.items) ? t.items : [];
    const dk = doneKey(itemDone, items.length);
    if (cache.t === t && cache.g === g && cache.dk === dk) return cache.v;
    const arr = s => { const a = new Uint8Array(s.length); for (let i = 0; i < a.length; i++) a[i] = s.charCodeAt(i); return a; };
    const idDone = new Uint8Array(items.length);
    if (Array.isArray(itemDone)) for (let i = 0; i < items.length; i++) idDone[i] = itemDone[i] ? 1 : 0;
    const pal = cache.t === t ? cache.v.pal : new Map((bp.palette || []).map(p => [p.id, p]));
    const v = {
      w: bp.w, h: bp.h,
      now: cache.t === t ? cache.v.now : arr(t.now),
      goal: cache.t === t ? cache.v.goal : arr(t.goal),
      cur: arr(g), area: t.area || null,
      items, itemDone: idDone, pal,
    };
    v.steps = steps(v); v.rim = cache.t === t ? cache.v.rim : rim(v);
    Object.assign(cache, { t, g, dk, v });
    return v;
  }

  // 游戏里那圈虚线：可改范围的边。每段记着它里面是哪一格，好知道画在多高；横竖各自连成长条，虚线才匀
  function rim(T) {
    const out = [], { w, h, area: a } = T;
    if (!a) return out;
    const on = (x, y) => x >= 0 && y >= 0 && x < w && y < h && a[y * w + x] === '1';
    for (let y = 0; y <= h; y++) for (let x = 0; x < w; x++) if (on(x, y) !== on(x, y - 1)) out.push([x, y, x + 1, y, (on(x, y) ? y : y - 1) * w + x]);
    for (let x = 0; x <= w; x++) for (let y = 0; y < h; y++) if (on(x, y) !== on(x - 1, y)) out.push([x, y, x, y + 1, y * w + (on(x, y) ? x : x - 1)]);
    return out;
  }

  // 这一格在某一步里要做什么。part：all 全部，fill 填水，downN 挖掉第 N 层，upN 垫到第 N 层，pour 放水，obj:* 摆物品
  function op(T, i, part) {
    if (isObjPart(part)) return null;
    const c = T.cur[i], g = T.goal[i];
    if (c === g) return null;
    const a = lv(c), b = lv(g), cw = wet(c), gw = wet(g);
    if (part === 'all') return a !== b ? { k: b > a ? 'up' : 'down', from: a, to: b } : { k: gw ? 'pour' : 'fill', from: a, to: a };
    if (part === 'fill') return cw && (!gw || a !== b) ? { k: 'fill', from: a, to: a } : null;
    if (part === 'pour') return gw ? { k: 'pour', from: a, to: b } : null;
    const n = +part.slice(-1);
    if (part.startsWith('up')) return a < n && n <= b ? { k: 'up', from: a, to: n } : null;
    return b < n && n <= a ? { k: 'down', from: a, to: n - 1 } : null;
  }
  // 做完这一步以后，这一格变成什么
  function done(T, i, part) {
    const o = op(T, i, part);
    if (!o) return T.cur[i];
    if (part === 'all' || part === 'pour') return T.goal[i];
    return land(o.to);
  }
  // 标错了，退回这一步之前；没标过就返回原样
  function undo(T, i, part) {
    if (isObjPart(part)) return T.cur[i];
    const c = T.cur[i], n0 = T.now[i], g = T.goal[i];
    if (n0 === g) return c;
    if (part === 'all') return c === g ? n0 : c;
    if (part === 'fill') return wet(n0) && !wet(c) && lv(c) === lv(n0) ? n0 : c;
    if (part === 'pour') return wet(g) && c === g ? land(lv(g)) : c;
    const n = +part.slice(-1), a = lv(c), o = lv(n0), b = lv(g);
    if (part.startsWith('up')) return o < n && n <= b && a === n ? land(n - 1) : c;
    return b < n && n <= o && a === n - 1 ? land(n) : c;
  }

  // 先改地形（填水 → 挖低 → 垫高 → 放水），再按类别摆物品（铺路 → 建筑 → 装饰 → 花树）。做完的步骤也留在表里方便回头看
  function steps(T) {
    const all = new Map(), add = (id, left) => { const s = all.get(id) || { id, total: 0, left: 0 }; s.total++; s.left += left; all.set(id, s); };
    for (let i = 0; i < T.cur.length; i++) {
      const n = T.now[i], g = T.goal[i], c = T.cur[i];
      if (n === g && c === g) continue;
      const a = lv(c), b = lv(g), o = lv(n);
      if (wet(n) && (!wet(g) || o !== b) || wet(c) && (!wet(g) || a !== b)) add('fill', op(T, i, 'fill') ? 1 : 0);
      for (let l = b + 1; l <= Math.max(o, a); l++) add('down' + l, a >= l ? 1 : 0);
      for (let l = Math.min(o, a) + 1; l <= b; l++) add('up' + l, a < l ? 1 : 0);
      if (wet(g)) add('pour', c === g ? 0 : 1);
    }
    const rank = s => s === 'fill' ? 0 : s === 'pour' ? 100 : s.startsWith('down') ? 20 - +s.slice(-1) : 30 + +s.slice(-1);
    const list = [...all.values()].sort((a, b) => rank(a.id) - rank(b.id));
    if (T.items && T.items.length) {
      const counts = new Map();
      for (let i = 0; i < T.items.length; i++) {
        const grp = OCOL[T.items[i].group] ? T.items[i].group : 'decor';
        const s = counts.get(grp) || { total: 0, left: 0 };
        s.total++;
        if (!T.itemDone[i]) s.left++;
        counts.set(grp, s);
      }
      for (const g of OBJ_GROUPS) {
        const s = counts.get(g.key);
        if (s && s.total) list.push({ id: g.id, total: s.total, left: s.left, obj: true, group: g.key });
      }
    }
    return list;
  }
  // auto：自动停在第一个没做完的步骤
  const part = (T, p) => p === 'auto' ? (T.steps.find(s => s.left) || T.steps.at(-1) || { id: 'all' }).id : p === 'all' || T.steps.some(s => s.id === p) ? p : 'all';
  const OBJ_TITLE = Object.fromEntries(OBJ_GROUPS.map(g => [g.id, g.title]));
  const title = id => OBJ_TITLE[id] || (id === 'all' ? '全部显示' : id === 'fill' ? '把水填平' : id === 'pour' ? '挖出水面' : id.startsWith('up') ? `垫高到第 ${+id.slice(-1) + 1} 层` : `挖低到第 ${+id.slice(-1)} 层`);

  // 和 i 挨着、要做一样的事的一整片
  function patch(T, i, same) {
    const out = [], seen = new Set([i]), q = [i];
    while (q.length) {
      const k = q.pop(), x = k % T.w, y = (k - x) / T.w;
      if (!same(k)) continue;
      out.push(k);
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const u = x + dx, v = y + dy, j = v * T.w + u;
        if (u >= 0 && v >= 0 && u < T.w && v < T.h && !seen.has(j)) { seen.add(j); q.push(j); }
      }
    }
    return out;
  }

  // ---- 物品显示筛选、命中与批量标记 ----
  function itemShown(T, idx, p, pick) {
    const it = T.items[idx];
    if (!it) return false;
    if (pick) return it.id === pick;
    if (p === 'all') return true;
    if (isObjPart(p)) return (OCOL[it.group] ? it.group : 'decor') === p.slice(4);
    return false;
  }
  function itemBox(it) {
    return [it.x + 0.5, it.y + 0.5, it.x + 0.5 + it.w, it.y + 0.5 + it.h];
  }
  // 找到鼠标所在地形格 (cx, cy) 命中的物品下标；优先未摆好、非路面、占地更小的物品
  function hitItem(T, cx, cy, p, pick) {
    if (!T.items || !T.items.length) return -1;
    const px = cx + 0.5, py = cy + 0.5;
    let best = -1, bestScore = -1e9;
    for (let i = 0; i < T.items.length; i++) {
      if (!itemShown(T, i, p, pick)) continue;
      const it = T.items[i], [x0, y0, x1, y1] = itemBox(it);
      if (px < x0 || px >= x1 || py < y0 || py >= y1) continue;
      const isDone = !!T.itemDone[i];
      const area = Math.max(0.25, it.w * it.h);
      const score = (isDone ? 0 : 1000) + (it.group === 'road' ? 0 : 200) + it.lv * 5 - area;
      if (score > bestScore) { bestScore = score; best = i; }
    }
    return best;
  }
  // Shift+F6：和目标同种类且挨在一起的一整片物品（比如一整条同款路面、一排围栏或花）
  function itemPatch(T, idx, wantDone) {
    const base = T.items[idx];
    if (!base) return [];
    const seen = new Set([idx]), q = [idx], out = [];
    while (q.length) {
      const k = q.pop();
      if (Boolean(T.itemDone[k]) === wantDone) continue;
      out.push(k);
      const a = T.items[k], [ax0, ay0, ax1, ay1] = itemBox(a);
      for (let j = 0; j < T.items.length; j++) {
        if (seen.has(j)) continue;
        const b = T.items[j];
        if (b.id !== base.id || b.lv !== base.lv || Boolean(T.itemDone[j]) === wantDone) continue;
        const [bx0, by0, bx1, by1] = itemBox(b);
        const dx = Math.max(0, Math.max(bx0 - ax1, ax0 - bx1));
        const dy = Math.max(0, Math.max(by0 - ay1, ay0 - by1));
        if (dx <= 0.15 && dy <= 0.15 && (dx < 0.01 || dy < 0.01)) { seen.add(j); q.push(j); }
      }
    }
    return out;
  }
  function tellItem(T, idx) {
    const it = T.items[idx];
    if (!it) return null;
    const isDone = !!T.itemDone[idx];
    let rem = 0;
    for (let i = 0; i < T.items.length; i++) if (T.items[i].id === it.id && !T.itemDone[i]) rem++;
    const sz = `${Number(it.w.toFixed(1))}×${Number(it.h.toFixed(1))}`;
    const dir = DIR_NAME[it.rot] || `${it.rot}°`;
    const grp = GROUP_NAME[it.group] || '装饰';
    if (isDone) {
      return { s: 1, t: `✓ 已摆好：<b>${it.name}</b><small>${grp} · ${sz} 格 · 第 ${it.lv + 1} 层 · 再按 F6 取消标记</small>` };
    }
    return { s: 2, t: `摆 <b>${it.name}</b><small>${grp} · ${sz} 格 · ${dir} · 第 ${it.lv + 1} 层 · 同类还差 ${rem} 个（F6 标好）</small>` };
  }

  // ---- 立体 ----
  // 位置矩阵只管得到贴着的那层地面；配上画面中心和焦距，就能算出「往上一格」在画面里往哪走
  function lens(pose) {
    const [cx, cy, f] = pose.eye;
    let m = pose.m;
    const [a, b, c, d, e, g, p, q, r] = m, A = e * r - g * q, B = g * p - d * r, C = d * q - e * p, t = a * A + b * B + c * C;
    // 画面中心那格要在镜头前面，不然整个反过来
    const I = [A, c * q - b * r, b * g - c * e, B, a * r - c * p, c * d - a * g, C, b * p - a * q, a * e - b * d].map(v => v / t);
    const w0 = I[6] * cx + I[7] * cy + I[8], gx = (I[0] * cx + I[1] * cy + I[2]) / w0, gy = (I[3] * cx + I[4] * cy + I[5]) / w0;
    if (p * gx + q * gy + r < 0) m = m.map(v => -v);
    const col = k => [(m[k] - cx * m[6 + k]) / f, (m[3 + k] - cy * m[6 + k]) / f, m[6 + k]];
    const u = col(0), v = col(1), o = col(2), s = Math.hypot(...u);
    const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(k => -k / s);
    const up = [f * n[0] + cx * n[2], f * n[1] + cy * n[2], n[2]];
    // 镜头在哪一格的正上方：用来分前后、看哪几面崖壁朝着镜头
    const dot = (x, y) => x[0] * y[0] + x[1] * y[1] + x[2] * y[2], ss = s * s;
    const eye = [-dot(u, o) / ss, -dot(v, o) / ss, -dot(n, o) / ss];
    return { m, up, eye, base: pose.base };
  }
  // (x, y, 第几层) -> 画面。w <= 0 是在镜头背后
  function put(L, x, y, l) {
    const { m, up } = L, z = l - L.base, w = m[6] * x + m[7] * y + up[2] * z + m[8];
    return [(m[0] * x + m[1] * y + up[0] * z + m[2]) / w, (m[3] * x + m[4] * y + up[1] * z + m[5]) / w, w];
  }
  // 画面上一点，落在第 l 层的哪里
  function back(L, X, Y, l) {
    const { m, up } = L, z = l - L.base, c = m[2] + up[0] * z, f = m[5] + up[1] * z, i = m[8] + up[2] * z;
    const a = m[0] - X * m[6], b = m[1] - X * m[7], d = m[3] - Y * m[6], e = m[4] - Y * m[7], p = X * i - c, q = Y * i - f, t = a * e - b * d;
    return [(p * e - b * q) / t, (a * q - d * p) / t];
  }
  // 画面里看得到的格子范围
  function range(L, T, W, H) {
    let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
    for (const l of [0, 9]) for (const [X, Y] of [[0, 0], [W, 0], [W, H], [0, H]]) {
      const [x, y] = back(L, X, Y, l);
      if (put(L, x, y, l)[2] <= 0) continue;
      x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
    }
    return [Math.max(0, Math.floor(x0) - 1), Math.max(0, Math.floor(y0) - 1), Math.min(T.w, Math.ceil(x1) + 1), Math.min(T.h, Math.ceil(y1) + 1)];
  }

  const COL = {
    up: { top: '#3f9dff', side: ['#1f5fb4', '#2a72cc'] },
    down: { top: '#ff7a5c', side: ['#b23a2c', '#c94a38'] },
    pour: { top: '#1fd0e0', side: ['#1193a3', '#15a5b6'] },
    fill: { top: '#e7bd62', side: ['#a9812f', '#b98f3b'] },
  };

  // 画地形。o：part 哪一步，edge 要不要画现在的崖边（摆位置时用来对），text 数字画在哪块画布上
  function draw(g, L, T, W, H, o) {
    const R = range(L, T, W, H), [x0, y0, x1, y1] = R, [ex, ey] = L.eye, w = T.w;
    const n = (x1 - x0) * (y1 - y0);
    const res = { n: 0, cells: n, range: R };
    if (n <= 0) return res;
    // 从远到近一格一格画，近的自然盖住远的；不用改的地面只负责把后面挡住的部分擦掉
    const far = (a, b, e) => Array.from({ length: b - a }, (_, i) => a + i).sort((p, q) => Math.abs(q + 0.5 - e) - Math.abs(p + 0.5 - e));
    const xs = far(x0, x1, ex), ys = far(y0, y1, ey);
    const P = (x, y, l) => put(L, x, y, l);
    const ops = new Map();
    const top = i => { const p = ops.get(i); return p ? p.to : lv(T.cur[i]); };
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) { const i = y * w + x, p = op(T, i, o.part); if (p) ops.set(i, p); }
    // 画过东西的范围；没碰到的地面不用擦
    let bx0 = 1e9, by0 = 1e9, bx1 = -1e9, by1 = -1e9;
    const poly = q => { g.beginPath(); g.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) g.lineTo(q[i][0], q[i][1]); g.closePath(); };
    const face = (q, fill) => {
      if (q.some(p => p[2] <= 0)) return;
      let a = 1e9, b = 1e9, c = -1e9, d = -1e9;
      for (const p of q) { a = Math.min(a, p[0]); b = Math.min(b, p[1]); c = Math.max(c, p[0]); d = Math.max(d, p[1]); }
      if (c < 0 || d < 0 || a > W || b > H) return;
      if (!fill) {
        if (a > bx1 || c < bx0 || b > by1 || d < by0) return;
        g.globalCompositeOperation = 'destination-out'; g.fillStyle = 'rgba(0,0,0,.86)'; poly(q); g.fill(); g.globalCompositeOperation = 'source-over';
        return;
      }
      bx0 = Math.min(bx0, a); by0 = Math.min(by0, b); bx1 = Math.max(bx1, c); by1 = Math.max(by1, d);
      poly(q); g.fillStyle = fill;
      // 摆位置时要透过去看崖边：先擦掉被它挡住的，再淡淡地填，不会叠出深色块
      if (o.edge) { g.globalCompositeOperation = 'destination-out'; g.fill(); g.globalCompositeOperation = 'source-over'; g.globalAlpha = 0.16; }
      g.fill(); g.globalAlpha = o.edge ? 0.4 : 1; g.stroke(); g.globalAlpha = 1;
    };
    g.lineJoin = 'round';
    const size = cellPx(L, W, H);
    const thin = Math.max(1, size * 0.03);
    const sides = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    if (ops.size || o.edge) {
      for (const y of ys) for (const x of xs) {
        const i = y * w + x, p = ops.get(i), t = top(i), c = lv(T.cur[i]);
        for (const [dx, dy] of sides) {
          // 背着镜头的面看不见
          if (dx > 0 && ex <= x + 1 || dx < 0 && ex >= x || dy > 0 && ey <= y + 1 || dy < 0 && ey >= y) continue;
          const u = x + dx, v = y + dy, out = u < 0 || v < 0 || u >= T.w || v >= T.h, j = v * w + u, nt = out ? 0 : top(j);
          if (nt >= t) continue;
          const a = dx > 0 ? [x + 1, y + 1, x + 1, y] : dx < 0 ? [x, y, x, y + 1] : dy > 0 ? [x, y + 1, x + 1, y + 1] : [x + 1, y, x, y];
          const wall = (lo, hi, fill) => hi > lo && face([P(a[0], a[1], lo), P(a[2], a[3], lo), P(a[2], a[3], hi), P(a[0], a[1], hi)], fill);
          const q = out ? null : ops.get(j), kind = dx ? 0 : 1;
          g.lineWidth = thin; g.strokeStyle = 'rgba(255,255,255,.75)';
          // 自己被垫高的那几层；邻居挖下去露出来的那几层；其余是本来就有的崖壁
          const mine = p && p.k === 'up' ? Math.max(nt, p.from) : t;
          const pit = q && q.k === 'down' ? Math.min(mine, q.from) : nt;
          wall(Math.max(nt, pit), mine, null);
          for (let l = nt; l < pit; l++) wall(l, l + 1, COL.down.side[kind]);
          for (let l = mine; l < t; l++) wall(l, l + 1, COL.up.side[kind]);
        }
        const q = [P(x, y, t), P(x + 1, y, t), P(x + 1, y + 1, t), P(x, y + 1, t)];
        g.lineWidth = thin; g.strokeStyle = 'rgba(255,255,255,.92)';
        if (p) { face(q, COL[p.k].top); res.n++; } else face(q, null);
        if (o.edge) {
          // 现在的崖边：高的那一侧的边沿，照着它就能把蓝图对准
          for (const [dx, dy] of sides) {
            const u = x + dx, v = y + dy;
            if (u < 0 || v < 0 || u >= T.w || v >= T.h || lv(T.cur[v * w + u]) >= c) continue;
            const a = dx > 0 ? [x + 1, y, x + 1, y + 1] : dx < 0 ? [x, y, x, y + 1] : dy > 0 ? [x, y + 1, x + 1, y + 1] : [x, y, x + 1, y];
            const s = P(a[0], a[1], c), e = P(a[2], a[3], c);
            if (s[2] <= 0 || e[2] <= 0) continue;
            for (const [lw, col] of [[thin * 4.2, 'rgba(20,20,30,.75)'], [thin * 2.2, '#fff']]) { g.lineWidth = lw; g.strokeStyle = col; g.lineCap = 'round'; g.beginPath(); g.moveTo(s[0], s[1]); g.lineTo(e[0], e[1]); g.stroke(); }
            bx0 = Math.min(bx0, s[0], e[0]); by0 = Math.min(by0, s[1], e[1]); bx1 = Math.max(bx1, s[0], e[0]); by1 = Math.max(by1, s[1], e[1]);
          }
        }
      }
      // 坑的近处会被地面挡住，在地面上把坑口描出来，才数得清挖哪几格
      g.lineWidth = thin * 1.8; g.strokeStyle = '#ff4a2e';
      for (const [i, p] of ops) {
        if (p.k !== 'down') continue;
        const x = i % w, y = (i - x) / w, q = [P(x, y, p.from), P(x + 1, y, p.from), P(x + 1, y + 1, p.from), P(x, y + 1, p.from)];
        if (q.some(c => c[2] <= 0) || hidden(L, T, top, P(x + 0.5, y + 0.5, p.from), p.from)) continue;
        poly(q); g.stroke();
      }
    }
    // 可改范围的虚线，和游戏里的画成一样；摆位置时照着它对，改的时候也留着，歪了一眼就看得出
    res.rim = 0;
    g.lineCap = 'butt';
    for (const [lw, col] of o.edge ? [[thin * 4.6, 'rgba(20,20,30,.7)'], [thin * 2.6, '#fff45c']] : [[thin * 1.8, 'rgba(255,244,92,.75)']]) {
      g.lineWidth = lw; g.strokeStyle = col; g.beginPath();
      for (const [ax, ay, bx, by, i] of T.rim) {
        if (ax < x0 - 1 || bx > x1 + 1 || ay < y0 - 1 || by > y1 + 1) continue;
        // 每格画两小段，接起来就是一条匀称的虚线
        const l = lv(T.cur[i]), at = k => P(ax + (bx - ax) * k, ay + (by - ay) * k, l);
        for (const [s, e] of [[0, 0.2], [0.42, 0.72], [0.92, 1]]) {
          const p = at(s), q = at(e);
          if (p[2] <= 0 || q[2] <= 0) continue;
          g.moveTo(p[0], p[1]); g.lineTo(q[0], q[1]);
        }
        res.rim++;
      }
      g.stroke();
    }
    if (o.text && size > 24 && ops.size) {
      for (const [i, p] of ops) {
        const at = p.k === 'down' ? p.from : p.to, x = i % w, y = (i - x) / w, c = P(x + 0.5, y + 0.5, at);
        if (c[2] <= 0 || c[0] < 0 || c[1] < 0 || c[0] > W || c[1] > H || hidden(L, T, top, c, at)) continue;
        const s = p.k === 'up' ? '+' + (p.to - p.from) : p.k === 'down' ? '挖' + (p.from - p.to) : p.k === 'pour' ? '水' : '填', im = label(s, Math.round(size * 0.36 / 3) * 3, p.k);
        o.text.drawImage(im, c[0] - im.width / 2, c[1] - im.height / 2);
      }
    }
    return res;
  }

  // 把 1×1 路面贴图近似仿射贴到透视四边形里
  function drawTileQuad(g, im, q, rot) {
    const turn = ((Math.round(rot / 90) % 4) + 4) % 4;
    const r = [q[turn], q[(turn + 1) % 4], q[(turn + 2) % 4], q[(turn + 3) % 4]];
    const w = im.naturalWidth || im.width, h = im.naturalHeight || im.height;
    if (!w || !h) return;
    g.save();
    g.beginPath(); g.moveTo(q[0][0], q[0][1]); g.lineTo(q[1][0], q[1][1]); g.lineTo(q[2][0], q[2][1]); g.lineTo(q[3][0], q[3][1]); g.closePath();
    g.clip();
    const a = (r[1][0] - r[0][0]) / w, b = (r[1][1] - r[0][1]) / w;
    const c = (r[3][0] - r[0][0]) / h, d = (r[3][1] - r[0][1]) / h;
    g.transform(a, b, c, d, r[0][0], r[0][1]);
    g.drawImage(im, 0, 0, w, h);
    g.restore();
  }

  // 画谷地工坊物品（路面贴图 + 建筑 / 装饰 / 花树的 3D 占位块 + 朝向箭头 + 中文名）
  function drawItems(g, textG, L, T, W, H, o) {
    if (!T.items || !T.items.length) return { n: 0 };
    const R = o.range || range(L, T, W, H), [x0, y0, x1, y1] = R, [ex, ey] = L.eye;
    const P = (x, y, l) => put(L, x, y, l);
    const size = cellPx(L, W, H), thin = Math.max(1, size * 0.032);
    const roads = [], boxes = [];
    for (let i = 0; i < T.items.length; i++) {
      if (T.itemDone[i] || !itemShown(T, i, o.part, o.pick)) continue;
      const it = T.items[i], [ox0, oy0, ox1, oy1] = itemBox(it);
      if (ox1 < x0 - 1 || ox0 > x1 + 1 || oy1 < y0 - 1 || oy0 > y1 + 1) continue;
      if (it.group === 'road') roads.push(i);
      else boxes.push(i);
    }
    if (!roads.length && !boxes.length) return { n: 0 };
    const dist = i => {
      const it = T.items[i], cx = it.x + 0.5 + it.w * 0.5, cy = it.y + 0.5 + it.h * 0.5;
      return (cx - ex) * (cx - ex) + (cy - ey) * (cy - ey);
    };
    boxes.sort((a, b) => dist(b) - dist(a));

    const poly = q => { g.beginPath(); g.moveTo(q[0][0], q[0][1]); for (let i = 1; i < q.length; i++) g.lineTo(q[i][0], q[i][1]); g.closePath(); };
    const onScreen = q => {
      if (q.some(p => p[2] <= 0)) return false;
      let a = 1e9, b = 1e9, c = -1e9, d = -1e9;
      for (const p of q) { a = Math.min(a, p[0]); b = Math.min(b, p[1]); c = Math.max(c, p[0]); d = Math.max(d, p[1]); }
      return c >= 0 && d >= 0 && a <= W && b <= H;
    };

    let drawn = 0;
    g.lineJoin = 'round';
    // 1. 先画铺在地面上的路面与印花
    for (const i of roads) {
      const it = T.items[i], [ox0, oy0, ox1, oy1] = itemBox(it), z = it.lv + 0.02;
      const q = [P(ox0, oy0, z), P(ox1, oy0, z), P(ox1, oy1, z), P(ox0, oy1, z)];
      if (!onScreen(q)) continue;
      const pal = it.tile && T.pal ? T.pal.get(it.tile) : null;
      const im = pal && o.imgFn ? o.imgFn(pal.tex) : null;
      if (im) {
        drawTileQuad(g, im, q, it.rot);
      } else {
        poly(q);
        g.fillStyle = pal ? `rgba(${pal.rgb[0]},${pal.rgb[1]},${pal.rgb[2]},.72)` : OCOL.road.top;
        g.fill();
      }
      poly(q);
      g.lineWidth = thin * (o.pick ? 1.8 : 1.0);
      g.strokeStyle = o.pick ? '#ffd23e' : 'rgba(255,255,255,.78)';
      g.stroke();
      drawn++;
    }

    // 2. 再从远到近画立体物品（建筑 / 装饰 / 植物）
    for (const i of boxes) {
      const it = T.items[i], [ox0, oy0, ox1, oy1] = itemBox(it);
      const col = OCOL[it.group] || OCOL.decor;
      const dh = it.group === 'struct' ? (it.w >= 3 || it.h >= 3 ? 1.05 : 0.62) : col.h;
      const z0 = it.lv, z1 = z0 + dh;
      const B = [P(ox0, oy0, z0), P(ox1, oy0, z0), P(ox1, oy1, z0), P(ox0, oy1, z0)];
      const U = [P(ox0, oy0, z1), P(ox1, oy0, z1), P(ox1, oy1, z1), P(ox0, oy1, z1)];
      if (!onScreen(B) && !onScreen(U)) continue;
      // 朝向镜头的侧面
      const faces = [
        { show: ex > ox1, q: [B[2], B[1], U[1], U[2]], fill: col.side[0] },
        { show: ex < ox0, q: [B[0], B[3], U[3], U[0]], fill: col.side[0] },
        { show: ey > oy1, q: [B[3], B[2], U[2], U[3]], fill: col.side[1] },
        { show: ey < oy0, q: [B[1], B[0], U[0], U[1]], fill: col.side[1] },
      ];
      g.lineWidth = thin * (o.pick ? 1.8 : 1.1);
      g.strokeStyle = o.pick ? '#ffd23e' : col.edge;
      for (const f of faces) {
        if (!f.show || f.q.some(p => p[2] <= 0)) continue;
        poly(f.q); g.fillStyle = f.fill; g.fill(); g.stroke();
      }
      if (!U.some(p => p[2] <= 0)) {
        poly(U); g.fillStyle = col.top; g.fill(); g.stroke();
        // 建筑和家具画一个简洁的正面朝向箭头（0=南/+y, 90=西/-x, 180=北/-y, 270=东/+x）
        if (it.group === 'struct' || it.group === 'decor') {
          const cx = (ox0 + ox1) * 0.5, cy = (oy0 + oy1) * 0.5;
          const rad = (it.rot || 0) * Math.PI / 180;
          const fx = -Math.sin(rad), fy = Math.cos(rad);
          const rx = -fy, ry = fx;
          const span = Math.min(it.w, it.h) * 0.28;
          const tip = P(cx + fx * span * 1.15, cy + fy * span * 1.15, z1);
          const a = P(cx - fx * span * 0.4 + rx * span * 0.65, cy - fy * span * 0.4 + ry * span * 0.65, z1);
          const b = P(cx - fx * span * 0.4 - rx * span * 0.65, cy - fy * span * 0.4 - ry * span * 0.65, z1);
          if (tip[2] > 0 && a[2] > 0 && b[2] > 0) {
            g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(tip[0], tip[1]); g.lineTo(b[0], b[1]);
            g.lineWidth = Math.max(1.6, thin * 1.6); g.strokeStyle = '#fff'; g.lineCap = 'round'; g.stroke();
          }
        }
        // 物品够大时在顶面标中文名
        if (textG && o.showLabels !== false) {
          const sw = Math.hypot(U[1][0] - U[0][0], U[1][1] - U[0][1]);
          const sh = Math.hypot(U[3][0] - U[0][0], U[3][1] - U[0][1]);
          const pxSpan = Math.max(sw, sh);
          if (pxSpan >= (o.pick ? 18 : 34)) {
            const center = P((ox0 + ox1) * 0.5, (oy0 + oy1) * 0.5, z1);
            if (center[2] > 0 && center[0] > 0 && center[1] > 0 && center[0] < W && center[1] < H) {
              const maxLen = it.w >= 3 || it.h >= 3 || o.pick ? 10 : 6;
              const txt = it.name.length > maxLen ? it.name.slice(0, maxLen) + '…' : it.name;
              const fpx = Math.max(11, Math.min(18, Math.round(size * 0.28 / 2) * 2));
              const im = itemLabel(txt, fpx, col.tag);
              textG.drawImage(im, center[0] - im.width / 2, center[1] - im.height / 2);
            }
          }
        }
      }
      drawn++;
    }
    return { n: drawn };
  }

  // 画面中间一格大约多少像素
  function cellPx(L, W, H) {
    const [x, y] = back(L, W / 2, H / 2, L.base), a = put(L, x - 0.5, y, L.base), b = put(L, x + 0.5, y, L.base);
    return Math.hypot(a[0] - b[0], a[1] - b[1]);
  }
  // 前面有更高的东西挡着
  function hidden(L, T, top, c, l) {
    for (let z = l + 1; z <= 9; z++) {
      const [x, y] = back(L, c[0], c[1], z), u = Math.floor(x), v = Math.floor(y);
      if (u >= 0 && v >= 0 && u < T.w && v < T.h && top(v * T.w + u) >= z) return true;
    }
    return false;
  }
  const labels = new Map();
  function label(s, px, k) {
    const key = s + px + k;
    if (!labels.has(key)) {
      const c = document.createElement('canvas'), f = `800 ${px}px "Microsoft YaHei",sans-serif`;
      let g = c.getContext('2d'); g.font = f;
      c.width = Math.ceil(g.measureText(s).width + px * 0.5); c.height = Math.ceil(px * 1.5);
      g = c.getContext('2d'); g.font = f; g.textAlign = 'center'; g.textBaseline = 'middle'; g.lineJoin = 'round';
      g.lineWidth = px * 0.26; g.strokeStyle = { up: '#0b2f63', down: '#6a1409', pour: '#064a53', fill: '#5a3d06' }[k]; g.strokeText(s, c.width / 2, c.height / 2);
      g.fillStyle = '#fff'; g.fillText(s, c.width / 2, c.height / 2);
      labels.set(key, c);
    }
    return labels.get(key);
  }
  function itemLabel(s, px, stroke) {
    const key = 'i|' + s + '|' + px + '|' + stroke;
    if (!labels.has(key)) {
      if (labels.size > 400) labels.clear();
      const c = document.createElement('canvas'), f = `700 ${px}px "Microsoft YaHei",sans-serif`;
      let g = c.getContext('2d'); g.font = f;
      c.width = Math.ceil(g.measureText(s).width + px * 0.7); c.height = Math.ceil(px * 1.55);
      g = c.getContext('2d'); g.font = f; g.textAlign = 'center'; g.textBaseline = 'middle'; g.lineJoin = 'round';
      g.lineWidth = Math.max(3, px * 0.28); g.strokeStyle = stroke; g.strokeText(s, c.width / 2, c.height / 2);
      g.fillStyle = '#fff'; g.fillText(s, c.width / 2, c.height / 2);
      labels.set(key, c);
    }
    return labels.get(key);
  }

  // 全图：灰绿是不用动的地，越高越亮；蓝要垫、红要挖、青是水、黄是要填的水；叠加未摆完的物品色块
  function map(g, T, k, id, pick) {
    for (let i = 0; i < T.cur.length; i++) {
      const x = i % T.w, y = (i - x) / T.w, c = T.cur[i], l = lv(c), p = op(T, i, 'all'), off = T.area && T.area[i] === '0', on = p && (id === 'all' || op(T, i, id));
      g.fillStyle = on ? COL[p.k].top : p ? '#8a7f9c' : T.now[i] !== T.goal[i] ? '#6fcf7c' : wet(c) ? `rgb(${50 + l * 6},${92 + l * 8},${120 + l * 8})` : off ? '#1a2024' : `rgb(${58 + l * 15},${74 + l * 15},${54 + l * 14})`;
      g.fillRect(x * k, y * k, k + 0.4, k + 0.4);
    }
    if (T.items && T.items.length && (id === 'all' || isObjPart(id) || pick)) {
      for (let i = 0; i < T.items.length; i++) {
        if (T.itemDone[i] || !itemShown(T, i, id, pick)) continue;
        const it = T.items[i], [x0, y0, x1, y1] = itemBox(it);
        g.fillStyle = pick ? '#ffd23e' : (OCOL[it.group] || OCOL.decor).dot;
        g.fillRect(x0 * k, y0 * k, Math.max(k, (x1 - x0) * k), Math.max(k, (y1 - y0) * k));
      }
    }
    g.strokeStyle = 'rgba(255,244,92,.8)'; g.lineWidth = Math.max(1, k * 0.45); g.beginPath();
    for (const [a, b, c, d] of T.rim) { g.moveTo(a * k, b * k); g.lineTo(c * k, d * k); }
    g.stroke();
  }
  // 画面四个角落在全图的哪里
  const view = (L, W, H) => [[0, 0], [W, 0], [W, H], [0, H]].map(([X, Y]) => back(L, X, Y, L.base));

  // 说清一格要做什么
  function tell(T, i, id) {
    const c = T.cur[i], g = T.goal[i], a = lv(c), b = lv(g), n = l => `第 ${l + 1} 层`;
    if (c === g) return T.now[i] === g ? { s: 0, t: `这格不用动<small>${wet(c) ? '水面' : '现在'}在${n(a)}</small>` } : { s: 1, t: `✓ 改好了<small>${wet(c) ? '水面' : '现在'}在${n(a)}</small>` };
    const d = a < b ? `再垫 <b>${b - a}</b> 层` : a > b ? `往下挖 <b>${a - b}</b> 层` : wet(g) ? '挖成<b>水</b>' : '把<b>水</b>填平';
    const o = id === 'all' ? null : op(T, i, id);
    if (o && (o.k === 'up' || o.k === 'down') && o.to !== b) return { s: 2, t: `这一步${o.k === 'up' ? '垫' : '挖'}到<b>第 ${o.to + 1} 层</b><small>现在${n(a)} → 最后要到${n(b)}</small>` };
    const more = a !== b && wet(g) ? '，再挖成水' : a !== b && wet(c) ? '（先把水填平）' : '';
    const wait = id !== 'all' && !op(T, i, id) ? ' · 这一步先不动它' : '';
    return { s: 2, t: `${d}${more}<small>现在${n(a)} → 要到${n(b)}${wait}</small>` };
  }

  const TR = { lv, wet, land, isObjPart, OBJ_GROUPS, OCOL, load, op, done, undo, steps, part, title, patch, itemShown, itemBox, hitItem, itemPatch, tellItem, lens, put, back, range, draw, drawItems, map, view, tell, cellPx, COL };
  if (typeof module !== 'undefined' && module.exports) module.exports = TR; else root.TR = TR;
})(typeof window !== 'undefined' ? window : globalThis);
