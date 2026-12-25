// ---- 电脑版：地形投影。读谷地工坊的两份存档，比出哪里要垫、哪里要挖 ----
// 存档里每格写成 t1:层数（地）、t2:层数（水）、_（最低的一层：草地、沙滩和海都是它）；带 P 的是崖角的斜切角，真正的地面看后面的 B 几
function parseLand(text) {
  let o; try { o = JSON.parse(text); } catch { throw new Error('这不是存档文件'); }
  if (!o || typeof o.cells !== 'string') throw new Error(o && typeof o.img === 'string' ? '这是地砖画工程，要选谷地工坊导出的存档' : '这不是谷地工坊的存档');
  let s = '';
  for (const run of o.cells.split(',')) {
    const m = run.match(/^(?:(\d+)\*)?(.*)$/), p = m[2].split(':');
    let l = 0, wet = false;
    if (p[0] !== '_') {
      const cut = p.includes('P'), b = p.find(x => /^B\d$/.test(x));
      l = cut ? (b ? +b[1] : 0) : +p[1]; wet = p[0] === 't2';
      if (!/^t\d$/.test(p[0]) || !(l >= 0 && l <= 9)) throw new Error('存档里有不认识的地形，可能是工坊更新了');
    }
    s += (wet ? String.fromCharCode(97 + l) : String(l)).repeat(Math.min(+(m[1] || 1), 1e6));
    if (s.length > 1e6) break;
  }
  if (s.length !== 169 * 140) throw new Error('这张岛的大小还不支持，目前只支持 169×140 格的岛');
  return { w: 169, h: 140, cells: s, at: o.metadata && Date.parse(o.metadata.savedAt) || 0, tpl: typeof o.templateId === 'string' ? o.templateId : '' };
}
// 豆豆星刚开局时的地形：没有「现在的地形」就从这份开始。A~J 是第几层的地，a~j 是水，前面的数字是连着几格
const HOME_LAND = '1724A18B148A23B8A6B19A7B14A4B14A11B62A11B6C11B3A8B16A10B13A6B12A12B57A11B27C4B3C5A5C2A14B10A7B11A14B55A11B28C4B21C13B3A29C12B48A10B100C11B47A9B102C12B46A8B8C2D5E89C12B45A7B5C6D18E77C12B44A7B3C5D24E3D45C8D19C11B44A6B3C5D25E5D42C10D4C9F6C10B44A5B4C4D26E7D5C5D19CD7FC13D2C10F2D5C10B43A5B3C3D33E4D3C6D16C2D6FG2F7E3D4E12F2D5C9B43A5B3C2D36E7D5E13C3D3F6GF13E13F4D4C8B42A5B4C39E5D6E13CD4F4H3G2F9E16F2E2D5C7B41A5B4C47E4F11C7F7H28F2E2D4C7B41A5B4C46E6F10C5F17H21F2E2D4C6B41A5B4C41E11F10C5F18H23F2D4C4B42A4B5C41E11F10C5F18HG22F2D4C4B42A4B6C37E14F11C6F16H2G22F5C4B42A4B6C37E13F14CD4F15H2G22F6C3B42A4B7C36E12F16C2D2F15H2G23F5C3B41A5B7C36E12F17CD3F10HF4G25F4C3B41A5B7C40E8F17C2D2F8H32F4C2B42A5B7C42E7F16C2D4F2H36F4C2B42A5B7C46E3F18CD13F7D21F4C2B42A5B6C42E5D3F20C11F9D3E17F4CB45A3B6C34E14D23C10F9D7E13F5C45A3B6C34E2C8D30C18D6E12F5C45A3B6C33E43C5D6C7D5E11F5C45A3B5C31E28C3D27C7D5E9F6C45A3B4C27E32C5D27C7D5E8F6C45A2B5C25E22C3D9C8D28C4D4E8F6C46AB5C24E22C5D7C14D24C7D4F4E6C46AB5C24E21C6D7C18D20C7D4F4E6C46AB5C23E22C6D8C18D19C12D3E6C46A6C21E26C3D11C2B6D2C6D21C12D7C46A6C13E48C8B2C6D24C9D8C44A7C12E48C9B4C4D25C7D9C44A7C12E34C6B5C8b5B4C3D27C5D9C42A2B7C12E32C8B14b6B2C4D5C6D29C41A2B8C12E28CB2b3B23b3B2C20D24C41A2B8C12E8C6D14C30b2B3C8D7F5D23C41A2B9C9ED8C2D3E2D13C31b2B3C4D2E11F4D22C42A2B9C8ED7C2D5ED12C15b10B7b3B2C3D2E14F3D21C43AB9C8ED7C2D5ED12C9b26B2C3DE6F5f6F2D20C43AB9C8E2D6CD6E2D10C8b28B4CDE5F8f4F3D19C44A9C3D5E2D4C3D6E2D7C3B5b31B4CD5F10f3F2E2D18CB43A9C3D5E2D4C3D6E3D6C2B5b32B4CD4F12f3FE3D15C3B43A9C3D4E2D5C4D3E5D5C7b34B4C4F12f3F2E2D15C3B43A9C3D4E2D5C13D3C8b35B3C3F14f3FE2D15C3B43A9C3D3E2D6C13DCB9b37B2C2F14f3FE2D15C3B43A9C8D5C14DCB7b39B2C2F14f5F2D13C5B42A8C10D4C15DB4b42B2C3F14f4F3D11C6B41A9C10D4C15D4b43B3C3F14f4F3D10C6B40AB9C9D7C4D2C6D5b44B2C5F6f2F4f4F3D10C6B39A2B10C8D13C6D5b45B2C5F3f5F3f4F3D10C6B38A2B12C6D14C6D5b46B3CD2F3f5F3f4F5D8C6B38A2B31C6D6b49B3D3dD3EF2f4FE5D8C6B38A2B29C5B8b52B5b4E3eE2FE5D8C6B39A2B27C2B11b54B5b2ED3dD4E4D9C5B39A2B26C2B11b55B5bC2D3dD5E4D9C4B40AB26C12b56B5bC2D3dD5E4D10C3B41A26C9b59B5bc5d3D3E4D10C3B42A24C9b60B5bc4d12D10C2B42A23C9b61B5bC4d12D10CB45A2C3A5B8C3B7b63B5bC16D10C51A5B7C4B6b64B5b3C15D9C51A6B4C7B5b63B5b4C18D6C51A6B3C76B5b4C18D6C51A85B5b5C17D6C51A17B4b64B5b5C17D7C51A16B4b64B5b5C17D7C52A15B4b64B6b3C18D7C53A14B4b64B6b3C18D7C54A13B4b64B5bB3C19D6C56A11B4b64B5bB2C21D3C62A7B4b64B5bB2C22D2B63A6B4b64B6b2C22D2B65A4B4b62B7b2C23D2B65A4B4b61B7b2C24D2B59A4a3A3B4b60B8bC25D2B58A7a2A2B4b59B9bC24D3B58A8aAB5b58B9b2C24D4B56A9aAB5b57B9b2C25D4B56A10a5b58B8b2C26D4B56A10a5b58B7b2C27D4B56A10a5b58B6b2C28D4B56A9aAB4b58B5bB2C27D5B57A7a2AB5b57B5bB2C27D4B58A7a2AB6b56B5b2BC26D5B59A5a2A2B6b56B6b2B26D5B65A3B6b56B6b3B25D4B63A6B6b65B25D4B62A8B5b65B25D4B62A78B25D4B63A78B23D4B65A78B21D70A17B20A6B10A25B21D72A10B51A19B16DB136A17B14D5B139A12B13D6B140A12B8D9B141A28B142A27B143A25B151A17B153A15B155A13B157A12B163A5B3241A';
// 豆豆星能改地形的范围，就是游戏里那圈虚线：交替写着「几格在外面、几格在里面」
// 和游戏截图核对过：虚线的每个拐角都对得上。地形格和放东西的格子错开半格，这里按错开以后的地形格写
const HOME_AREA = 'xj 3 a a a 4 7 1 9 2 w 5 f 1 1k 1s 8 6 e 14 10 3q y 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3s x 3s x 3s x 3s w 3t w 3t w 3t w 3t w 3t w 3u u 3v u 3v u 3u v 3u v 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t x 3t w 3t w 3t w 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3r x 3s x 3s w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t v 3u v 3u v 3v u 3v u 3v u 3v v 3u v 3u v 3u v 3u v 3u v 3u v 3v u 3v u 3v u 3v u 3v u 3u v 3u u 3v u 3v u 3v u 3v u 3v v 3u v 3u v 3u v 3u v 3u v 3u v 3v u 3v u 3v u 3v u 3v u 3v u 3v u 3u v 3u v 3u v 3u v 3u u 3v u 3v u 3v u 3v v 3u v 3u v 3u w 3t 12 2 8 4 5 34 1y 4 l 8 b 1j 3d 1b 3q 7 l 4 1pl';
const homeArea = () => HOME_AREA.split(' ').map((n, i) => String(i % 2).repeat(parseInt(n, 36))).join('');
const homeLand = () => ({ tpl: 'hexia', w: 169, h: 140, cells: HOME_LAND.replace(/(\d*)([A-Ja-j])/g, (_, n, c) => (c < 'a' ? String(c.charCodeAt(0) - 65) : c).repeat(+n || 1)), at: 0, name: '豆豆星原来的样子（自带）', rough: true });
// 整座岛铲平到第 l 层（0 是最低的那层）：虚线以内全是这一层，外面改不了
const flatLand = l => { const h = homeLand(); return { ...h, cells: homeArea().replace(/1/g, l), name: `全岛铲平，都是第 ${l + 1} 层`, flat: l }; };
// 知道可改范围的话，把外面那些改不了的从目标里去掉。返回 [目标, 范围, 去掉几格]
function fitLand(a, b) {
  if (a.tpl !== 'hexia' || b.tpl && b.tpl !== 'hexia') return [b.cells, null, 0];
  const area = homeArea(); let n = 0, s = '';
  for (let i = 0; i < area.length; i++) { const out = area[i] === '0'; if (out && a.cells[i] !== b.cells[i]) n++; s += out ? a.cells[i] : b.cells[i]; }
  return [s, area, n];
}
function diffLand(a, b) {
  const lv = c => c >= 'a' ? c.charCodeAt(0) - 97 : +c, n = { up: 0, down: 0, water: 0, all: 0 };
  for (let i = 0; i < a.length; i++) {
    if (a[i] === b[i]) continue;
    n.all++;
    const d = lv(b[i]) - lv(a[i]);
    if (d > 0) n.up++; else if (d < 0) n.down++;
    if (a[i] >= 'a' !== b[i] >= 'a') n.water++;
  }
  return n;
}
const landPayload = (a, b) => ({ v: 1, w: a.w, h: a.h, ground_rgb: S.groundRgb.map(v => Math.round(v)), palette: [], cells: new Array(a.w * a.h).fill(-1), stamps: null, others: [], terrain: (([goal, area]) => ({ now: a.cells, goal, ...(a.rough ? { rough: true } : {}), ...(area ? { area } : {}) }))(fitLand(a, b)) });
window.__PP_LAND = { parseLand, diffLand, landPayload, homeLand, flatLand, homeArea, fitLand };

if (IS_DESKTOP && $('landModal')) {
  const got = { now: null, goal: null }, key = 'pt_land';
  try { const o = JSON.parse(lsGet(key) || 'null'); if (o) for (const k of ['now', 'goal']) if (o[k] && o[k].cells && o[k].cells.length === o[k].w * o[k].h) got[k] = o[k]; } catch { /* 存坏了就当没有 */ }
  got.now = got.now || homeLand();
  // 以前的版本把「第 1 层」当成沙滩，存下来的铲平地形是错的，换成新的
  if (got.now.rough && !got.now.tpl) got.now = got.now.flat == null ? homeLand() : flatLand(0);
  const save = () => { try { localStorage.setItem(key, JSON.stringify(got)); } catch { /* 存不下也不影响用 */ } };
  const LAND = l => [96 + l * 14, 138 + l * 12, 72 + l * 14];
  function render() {
    for (const k of ['now', 'goal']) {
      const g = got[k];
      $('landName_' + k).textContent = g ? `${g.name}${g.at ? ` · ${new Date(g.at).toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })} 存的` : ''}` : '还没选';
      $('landPick_' + k).classList.toggle('has', !!g);
    }
    const { now: a, goal: b } = got, ready = a && b, other = a.rough && b && b.tpl && b.tpl !== 'hexia', [goal, zone, cut] = ready ? fitLand(a, b) : ['', null, 0], n = ready ? diffLand(a.cells, goal) : null, c = $('landMap');
    $('landSwap').hidden = !ready || !!a.rough; $('landRough').hidden = !a.rough;
    $('landHome').classList.toggle('on', !!a.rough && a.flat == null); $('landFlat').classList.toggle('on', a.flat != null); if (a.flat != null) $('landFlatTo').value = a.flat;
    $('landRough').textContent = a.flat != null ? `先在游戏里把水填平，再把虚线以内全部挖到第 ${a.flat + 1} 层${a.flat ? '' : '（最低，挖不动为止）'}。留着没铲的地方，进游戏后拿 1 格的地砖画笔指一下，会自动改成实际的层数。` : '先按豆豆星原来的样子算。你已经改过的地方，进游戏后拿 1 格的地砖画笔指一下，会自动改成实际的层数。'; c.hidden = !(a || b); $('landGo').disabled = !(n && n.all) || other;
    $('landSum').textContent = other ? '自带的原始地形只有豆豆星的。这张岛要自己选一份「现在的地形」。' : !ready ? '选好想改成的地形，就能看到哪里要改。' : !n.all ? '两份地形一模一样，没有要改的地方。是不是选了同一份？'
      : `一共要改 ${n.all} 格：垫高 ${n.up} 格（蓝），挖低 ${n.down} 格（红）${n.water ? `，水有变化 ${n.water} 格（青）` : ''}。${cut ? `另有 ${cut} 格在游戏的虚线外面，改不了，已经跳过。` : ''}`;
    if (c.hidden) return;
    const s = b || a, g = c.getContext('2d'), im = g.createImageData(s.w, s.h), lv = ch => ch >= 'a' ? ch.charCodeAt(0) - 97 : +ch;
    c.width = s.w; c.height = s.h;
    for (let i = 0; i < s.cells.length; i++) {
      const v = ready ? goal[i] : s.cells[i], o = ready ? a.cells[i] : v;
      const p = o !== v ? lv(v) > lv(o) ? [47, 140, 255] : lv(v) < lv(o) ? [240, 84, 60] : [22, 190, 210] : v >= 'a' ? [120, 170, 205] : zone && zone[i] === '0' ? [222, 206, 160] : LAND(+v);
      im.data.set([...p, 255], i * 4);
    }
    g.putImageData(im, 0, 0);
  }
  for (const k of ['now', 'goal']) {
    const f = $('landFile_' + k);
    $('landPick_' + k).onclick = () => f.click();
    f.onchange = async () => {
      const file = f.files[0]; f.value = '';
      if (!file) return;
      $('landErr').hidden = true;
      try { got[k] = { ...parseLand(await file.text()), name: file.name.replace(/\.json$/i, '') }; save(); }
      catch (e) { $('landErr').textContent = `「${file.name}」读不了：${e.message}`; $('landErr').hidden = false; }
      render();
    };
  }
  const flat = () => { got.now = flatLand(+$('landFlatTo').value); save(); render(); };
  $('landFlat').onclick = flat; $('landFlatTo').onchange = flat;
  $('landHome').onclick = () => { got.now = homeLand(); save(); render(); };
  $('landSwap').onclick = () => { [got.now, got.goal] = [got.goal, got.now]; save(); render(); };
  const open = () => { $('landErr').hidden = true; render(); $('landModal').classList.add('on'); };
  const shut = () => $('landModal').classList.remove('on');
  // 还在试，入口先不放出来
  let on = false; try { on = localStorage.getItem('pt_labs') === '1'; } catch { /* 当没开 */ }
  for (const id of ['hdrLandBtn', 'landEmptyBtn']) { $(id).hidden = !on; $(id).onclick = open; }
  $('landClose').onclick = shut;
  $('landModal').onclick = e => { if (e.target === $('landModal')) shut(); };
  addEventListener('keydown', e => { if (e.key === 'Escape') shut(); });
  $('landGo').onclick = async () => {
    // 换成改地形以后，主界面那张图不再同步过去
    desktopOverlayActive = false;
    try { await tauriInvoke('open_overlay', { blueprint: landPayload(got.now, got.goal) }); shut(); }
    catch (e) { $('landErr').textContent = '打开失败：' + (e && e.message ? e.message : String(e)); $('landErr').hidden = false; }
  };
}
