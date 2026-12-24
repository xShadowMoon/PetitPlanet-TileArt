// ---- 网页上试玩「照着蓝图铺」；site 标记之间是电脑版下载和 GitHub 入口，Toy 版会去掉 ----
(() => {
/*site*/
  const REPO = 'https://github.com/xShadowMoon/PetitPlanet-TileArt', EXE = 'PetitPlanet-TileArt.exe';
  if (window.__TAURI_INTERNALS__) { document.querySelectorAll('.web-only').forEach(e => { e.hidden = true; }); return; }
  // 主站自己存了一份，国内下载快；别的地方打开就去 GitHub 下最新版
  const dl = location.hostname === 'xbgd.shadowcary.com' ? EXE : `${REPO}/releases/latest/download/${EXE}`;
  document.querySelectorAll('[data-dl]').forEach(a => { a.href = dl; a.setAttribute('download', EXE); });
/*/site*/

  const ART = [
    '.K........K.',
    'KYK......KYK',
    'KYPK....KPYK',
    'KYYYKKKKYYYK',
    'KYYYYYYYYYYK',
    'KYYKYYYYKYYK',
    'KYYKYYYYKYYK',
    'KPPYYKKYYPPK',
    '.KYYYYYYYYK.',
    '..KKKKKKKK..'
  ];
  const KINDS = [['Y', 'path-yellow-board'], ['K', 'path-urban-asphalt'], ['P', 'path-pink-board']];
  const W = ART[0].length, H = ART.length, GW = 24, GH = 18, OX = 6, OY = 4, C = 40, R = 2, DIST = 1000;
  const goal = ART.flatMap(r => [...r].map(c => KINDS.findIndex(k => k[0] === c)));
  const pal = KINDS.map(([, id], i) => ({ ...BASE_PAL.find(p => p.id === id), code: 'ABC'[i] }));
  const total = goal.filter(t => t >= 0).length;
  const box = $('demo'), stage = $('demoStage'), cam = $('demoCam'), ground = $('demoGround'), blue = $('demoBlue');
  let laid, hand = 0, snapped = false, yaw, pitch, fit = 1, over = -1, auto = 0, timers = [], note = '';

  const img = p => [INNER[p.id], TEX[p.id]].find(i => i && i.complete && i.naturalWidth);
  const paint = (g, t, x, y) => { const p = pal[t], i = img(p); g.fillStyle = rgbHex(p.rgb); g.fillRect(x, y, C, C); if (i) g.drawImage(i, x, y, C, C); };

  function drawGround() {
    const g = ground.getContext('2d'); g.setTransform(R, 0, 0, R, 0, 0);
    for (let y = 0; y < GH; y++) for (let x = 0; x < GW; x++) {
      const n = (x * 73 + y * 151 + x * y * 7) % 11;
      g.fillStyle = `hsl(${88 + n % 3} ${42 + n % 4}% ${54 + n * 0.45}%)`; g.fillRect(x * C, y * C, C, C);
    }
    laid.forEach((t, i) => { if (t >= 0) paint(g, t, (OX + i % W) * C, (OY + (i / W | 0)) * C); });
    g.strokeStyle = 'rgba(255,255,255,.33)'; g.lineWidth = 1; g.beginPath();
    for (let x = 0; x <= GW; x++) { g.moveTo(x * C, 0); g.lineTo(x * C, GH * C); }
    for (let y = 0; y <= GH; y++) { g.moveTo(0, y * C); g.lineTo(GW * C, y * C); }
    g.stroke();
  }
  function drawBlue() {
    const g = blue.getContext('2d'), only = $('demoOnly').checked; g.setTransform(R, 0, 0, R, 0, 0); g.clearRect(0, 0, W * C, H * C);
    g.textAlign = 'center'; g.textBaseline = 'middle'; g.lineJoin = 'round';
    const code = (t, x, y) => { g.font = `800 ${C * 0.46}px system-ui,sans-serif`; g.lineWidth = 4; g.strokeStyle = 'rgba(0,0,0,.72)'; g.strokeText(pal[t].code, x + C / 2, y + C / 2 + 1); g.fillStyle = '#fff'; g.fillText(pal[t].code, x + C / 2, y + C / 2 + 1); };
    goal.forEach((t, i) => {
      if (t < 0) return;
      const x = i % W * C, y = (i / W | 0) * C, s = snapped ? laid[i] : -1;
      if (s === t) {
        g.lineWidth = 5; g.strokeStyle = 'rgba(0,0,0,.55)'; g.beginPath(); g.moveTo(x + C * .6, y + C * .76); g.lineTo(x + C * .72, y + C * .88); g.lineTo(x + C * .92, y + C * .62); g.stroke();
        g.lineWidth = 3; g.strokeStyle = '#52e07f'; g.stroke(); return;
      }
      g.globalAlpha = only && t !== hand && s < 0 ? 0.12 : 1;
      if (s < 0) { const a = g.globalAlpha; g.globalAlpha = a * 0.62; paint(g, t, x, y); g.globalAlpha = a; code(t, x, y); } else {
        g.fillStyle = 'rgba(255,45,34,.3)'; g.fillRect(x, y, C, C); g.lineWidth = 4; g.strokeStyle = '#ff2d22'; g.strokeRect(x + 2, y + 2, C - 4, C - 4); code(t, x, y);
      }
      g.globalAlpha = 1;
    });
    g.lineWidth = 2.5; g.strokeStyle = '#fff'; g.strokeRect(1, 1, W * C - 2, H * C - 2);
    if (over >= 0 && goal[over] >= 0) { g.lineWidth = 4; g.strokeStyle = '#ffd34d'; g.strokeRect(over % W * C + 2, (over / W | 0) * C + 2, C - 4, C - 4); }
  }
  function render() {
    const done = goal.filter((t, i) => t >= 0 && laid[i] === t).length, bad = goal.filter((t, i) => t >= 0 && laid[i] >= 0 && laid[i] !== t).length;
    $('demoScore').innerHTML = `<b class="g">✓ ${done}/${total}</b>${bad ? `<b class="r">✕ ${bad}</b>` : ''}`;
    $('demoKinds').innerHTML = pal.map((p, i) => {
      const left = goal.filter((t, k) => t === i && laid[k] !== i).length;
      return `<button type="button" data-k="${i}" class="${i === hand ? 'on' : ''}${over >= 0 && goal[over] === i ? ' at' : ''}" aria-pressed="${i === hand}"><img src="${p.tex}" alt=""><b>${p.code}</b><span>${p.name}<small>${left ? `还差 ${left} 块` : '铺完了 ✓'}</small></span></button>`;
    }).join('');
    $('demoAuto').textContent = auto ? '停一下' : '自动铺给我看'; $('demoAuto').disabled = !snapped || (!auto && !goal.some((t, i) => t >= 0 && laid[i] < 0));
    $('demoSnap').disabled = snapped;
    const at = over >= 0 && goal[over] >= 0 ? pal[goal[over]] : null;
    $('demoHint').textContent = !snapped ? '蓝图还没对上地面，正在自动找格子贴上去……'
      : done === total ? '全部铺对了，完工！在游戏里就是这样照着铺。'
      : note || (at && laid[over] !== goal[over] ? `这一格要铺 ${at.code}：${at.name}` : bad ? `有 ${bad} 块铺错了（红框）。选对的砖，点它就能改。` : '选一种砖，点地面照着编号铺。按住拖动可以转镜头。');
    drawGround(); drawBlue();
  }
  const turn = () => {
    pitch = Math.max(12, Math.min(62, pitch)); fit = Math.min(1.12, Math.max(0.4, Math.min(stage.clientWidth / (W * C * 1.3), stage.clientHeight / (H * C * 1.08))));
    cam.style.transform = `translate(-50%,-50%) rotateX(${pitch}deg) rotateZ(${yaw}deg) scale(${fit})`;
  };
  // 屏幕上的点落在地面哪一格（把上面那串旋转反着算回去）
  function cellAt(e) {
    const r = stage.getBoundingClientRect(), sx = e.clientX - r.left - r.width / 2, sy = e.clientY - r.top - r.height / 2, p = pitch * Math.PI / 180, a = yaw * Math.PI / 180;
    const y0 = sy * DIST / (Math.cos(p) * DIST + sy * Math.sin(p)), x0 = sx * (DIST - y0 * Math.sin(p)) / DIST;
    const u = (x0 * Math.cos(a) + y0 * Math.sin(a)) / fit, v = (-x0 * Math.sin(a) + y0 * Math.cos(a)) / fit;
    const x = Math.floor(u / C + GW / 2) - OX, y = Math.floor(v / C + GH / 2) - OY;
    return x >= 0 && y >= 0 && x < W && y < H ? y * W + x : -1;
  }
  const later = (f, ms) => timers.push(setTimeout(f, ms));
  const stop = () => { clearInterval(auto); auto = 0; };
  function snap() { if (snapped) return; blue.classList.remove('loose'); later(() => { snapped = true; note = '贴住格子了！镜头怎么转，蓝图都跟着地面走。'; render(); later(() => { note = ''; render(); }, 3500); }, 750); }
  function reset() {
    stop(); timers.forEach(clearTimeout); timers = []; laid = goal.map(() => -1); snapped = false; over = -1; hand = 0; note = ''; yaw = -8; pitch = 42;
    blue.classList.add('loose'); turn(); render(); later(snap, 1300);
  }
  function autoplay() {
    if (auto) { stop(); render(); return; }
    let n = 0; note = '';
    auto = setInterval(() => {
      const i = goal.findIndex((t, k) => t >= 0 && laid[k] < 0);
      if (i < 0) { stop(); render(); return; }
      // 故意放错一块，让人看到红框
      laid[i] = n++ === 7 ? (goal[i] + 1) % pal.length : goal[i];
      yaw += 0.18; turn(); render();
    }, 110);
  }
  function show() { box.classList.add('on'); const p = [...pal.map(img)].every(Boolean) ? null : Promise.all(pal.map(x => TEX[x.id].decode().catch(() => null))); reset(); p?.then(render); $('demoClose').focus(); }
  function hide() { stop(); timers.forEach(clearTimeout); timers = []; box.classList.remove('on'); }

  [ground.width, ground.height, blue.width, blue.height] = [GW * C * R, GH * C * R, W * C * R, H * C * R];
  Object.assign(cam.style, { width: GW * C + 'px', height: GH * C + 'px' }); stage.style.perspective = DIST + 'px';
  Object.assign(blue.style, { left: OX * C + 'px', top: OY * C + 'px', width: W * C + 'px', height: H * C + 'px' });
  let down = null;
  stage.onpointerdown = e => { if (e.target.closest('button')) return; down = { x: e.clientX, y: e.clientY, yaw, pitch, drag: false }; stage.setPointerCapture(e.pointerId); };
  stage.onpointermove = e => {
    if (down) {
      const dx = e.clientX - down.x, dy = e.clientY - down.y;
      if (Math.hypot(dx, dy) > 7) down.drag = true;
      if (down.drag) { yaw = down.yaw - dx * 0.25; pitch = down.pitch - dy * 0.15; turn(); }
      return;
    }
    const i = snapped ? cellAt(e) : -1; if (i !== over) { over = i; render(); }
  };
  stage.onpointerup = e => {
    const d = down; down = null; if (!d || d.drag || !snapped) return;
    const i = cellAt(e); if (i < 0 || goal[i] < 0) return;
    note = ''; laid[i] = laid[i] === hand ? -1 : hand; over = i; render();
  };
  stage.onpointercancel = () => { down = null; };
  stage.onpointerleave = () => { if (over >= 0 && !down) { over = -1; render(); } };
  $('demoKinds').onclick = e => { const b = e.target.closest('[data-k]'); if (b) { hand = +b.dataset.k; render(); $('demoKinds').children[hand].focus(); } };
  $('demoOnly').onchange = render; $('demoSnap').onclick = snap; $('demoAuto').onclick = autoplay; $('demoReset').onclick = reset; $('demoClose').onclick = hide;
  box.onclick = e => { if (e.target === box) hide(); };
  addEventListener('keydown', e => { if (e.key === 'Escape' && box.classList.contains('on')) { e.stopImmediatePropagation(); hide(); } }, true);
  addEventListener('resize', () => { if (box.classList.contains('on')) turn(); });
  document.querySelectorAll('[data-demo]').forEach(b => { b.onclick = show; });
})();
