const $ = id => document.getElementById(id);
const _ico = document.querySelector('link[rel="icon"][type="image/png"]')?.href;
if (_ico) document.querySelectorAll('.site-logo,.hero-logo').forEach(img => { img.src = _ico; });
const BASE_PAL = JSON.parse($('palette').textContent);
const RAW_FLOWERS = JSON.parse($('flowers').textContent);
const PAL = BASE_PAL.slice();
const SAMPLE_URI = $('sampleImg').textContent.trim();
const MAX_DIM = 240;
const lsGet = k => { try { return localStorage.getItem(k); } catch { return null; } };
const lsSet = (k, v) => { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch {} };
const rgbHex = c => '#' + c.map(v => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
const hexRgb = h => {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(h || '').trim());
  return m ? [parseInt(m[1].slice(0, 2), 16), parseInt(m[1].slice(2, 4), 16), parseInt(m[1].slice(4, 6), 16)] : [255, 107, 157];
};

// ---- 主题切换（浅色/深色/自动）----
const THEMES = ['auto', 'light', 'dark'];
const THEME_TXT = { auto: '主题：自动', light: '主题：浅色', dark: '主题：深色' };
let theme = THEMES.includes(lsGet('pt_theme')) ? lsGet('pt_theme') : 'auto';
function applyTheme(t) {
  theme = t;
  if (t === 'auto') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
  $('themeBtn').textContent = THEME_TXT[t];
  lsSet('pt_theme', t === 'auto' ? null : t);
}
applyTheme(theme);
$('themeBtn').onclick = () => applyTheme(THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length]);

// ---- 程序化 SVG 贴图（花朵 / 自定义色块 / 自定义空地背景）----
const GROUNDS = {
  grass: { name: '草地（不铺）', rgb: [127, 191, 77] },
  snow: { name: '雪地（不铺）', rgb: [232, 239, 245] },
  sand: { name: '沙滩（不铺）', rgb: [226, 207, 155] },
  soil: { name: '泥土（不铺）', rgb: [157, 123, 82] }
};
const GRASS_BASE = BASE_PAL.find(p => p.kind === 'grass');
const ORIG_GRASS_TEX = GRASS_BASE.tex;
const ORIG_GRASS_RGB = GRASS_BASE.rgb.slice();

function makeFlowerTex(rgb, bi, gRgb) {
  const bg = rgbHex(gRgb || GRASS_BASE.rgb), c1 = rgbHex(rgb), c2 = bi ? rgbHex(bi) : c1;
  const lum = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
  const isYel = rgb[0] > 200 && rgb[1] > 160 && rgb[2] < 130;
  const ctr = isYel ? '#6e4722' : (lum < 70 ? '#e4c76b' : '#f4d24c');
  const stroke = lum > 215 ? 'rgba(60,80,55,0.38)' : 'rgba(255,255,255,0.22)';
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="${bg}"/><ellipse cx="11" cy="31" rx="7" ry="4" transform="rotate(-24 11 31)" fill="#3b7a34" opacity=".68"/><ellipse cx="29" cy="31" rx="7" ry="4" transform="rotate(24 29 31)" fill="#3b7a34" opacity=".68"/><g stroke="${stroke}" stroke-width="1"><circle cx="20" cy="11" r="7" fill="${c1}"/><circle cx="28.5" cy="17.2" r="7" fill="${c2}"/><circle cx="25.2" cy="27.2" r="7" fill="${c1}"/><circle cx="14.8" cy="27.2" r="7" fill="${c2}"/><circle cx="11.5" cy="17.2" r="7" fill="${c1}"/></g><circle cx="20" cy="19.5" r="4.6" fill="${ctr}"/></svg>`;
  return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
}
function makeBlockTex(rgb) {
  const c = rgbHex(rgb);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="${c}"/><rect x="1.5" y="1.5" width="37" height="37" rx="4" fill="none" stroke="rgba(255,255,255,0.32)" stroke-width="2"/><rect x="0.5" y="0.5" width="39" height="39" fill="none" stroke="rgba(0,0,0,0.16)" stroke-width="1"/></svg>`;
  return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
}
function makeGroundTex(rgb) {
  const c = rgbHex(rgb);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="${c}"/><circle cx="10" cy="12" r="1.4" fill="rgba(0,0,0,0.07)"/><circle cx="29" cy="26" r="1.6" fill="rgba(255,255,255,0.12)"/><circle cx="26" cy="9" r="1.1" fill="rgba(0,0,0,0.06)"/></svg>`;
  return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
}

// ---- 路面、花朵与自定义色板初始化 ----
const GACHA = new Set(['path-flower-meadow']);
PAL.forEach(p => { p.lab = lab(p.rgb); p.gacha = GACHA.has(p.id); });

const RAR_LABEL = { w: '白品', b: '蓝品杂交', p: '紫品杂交', g: '金品杂交' };
const RAR_TAG = {
  b: { txt: '蓝', cls: 't-blue' },
  p: { txt: '紫', cls: 't-purp' },
  g: { txt: '金', cls: 't-gold' }
};
const FLOWERS = RAW_FLOWERS.map(f => ({
  ...f, kind: 'flower', lab: lab(f.rgb), tex: makeFlowerTex(f.rgb, f.bi, ORIG_GRASS_RGB)
}));
FLOWERS.forEach(f => PAL.push(f));
const STATIC_PAL_LEN = PAL.length;

function loadCustomList() {
  try {
    const raw = lsGet('pt_custom');
    if (!raw) return [];
    const arr = JSON.parse(raw);
    if (!Array.isArray(arr)) return [];
    // terr- 开头的是「地形蓝图」那份工程带来的「第几层」，以前读过就会一直留着，拿它们画不了地砖画
    return arr.filter(x => x && typeof x.id === 'string' && !x.id.startsWith('terr-') && typeof x.name === 'string' && Array.isArray(x.rgb) && x.rgb.length === 3)
      .map(x => ({ id: x.id, name: x.name.slice(0, 16), rgb: x.rgb.map(Number), style: x.style === 'block' ? 'block' : 'flower' }));
  } catch { return []; }
}
const CUSTOM = loadCustomList();
function buildCustomEntry(item) {
  return {
    id: item.id, name: item.name, rgb: item.rgb.slice(), kind: 'custom',
    style: item.style, lab: lab(item.rgb),
    tex: item.style === 'block' ? makeBlockTex(item.rgb) : makeFlowerTex(item.rgb, null, GRASS_BASE.rgb)
  };
}
CUSTOM.forEach(item => PAL.push(buildCustomEntry(item)));
const saveCustom = () => { if (!S.own) lsSet('pt_custom', JSON.stringify(CUSTOM)); };

const isValidPalId = id => PAL.some(p => p.id === id && p.kind !== 'grass');
const freeRoads = () => new Set(PAL.filter(p => p.kind === 'road' && !p.gacha).map(p => p.id));
const coreFlowers = () => new Set(FLOWERS.filter(f => f.core).map(f => f.id));
const shopWhiteFlowers = () => new Set(FLOWERS.filter(f => f.rar === 'w' && (f.src === 'shop' || f.src === 'high' || f.src === 'quest')).map(f => f.id));

function loadSavedSet(key, fallbackFn, allowFn) {
  try {
    const raw = lsGet(key);
    if (!raw) return fallbackFn();
    const arr = JSON.parse(raw);
    if (!Array.isArray(arr)) return fallbackFn();
    const on = arr.filter(id => allowFn(id));
    return on.length || !arr.length ? new Set(on) : fallbackFn();
  } catch { return fallbackFn(); }
}
const isRoadOrPrintId = id => BASE_PAL.some(p => p.id === id && p.kind !== 'grass');
const isFlowerId = id => FLOWERS.some(f => f.id === id);

// ---- 应用状态 ----
const S = {
  img: null, imgId: 0, crop: null, view: 'tile',
  matMode: 'road', flFilter: 'all',
  roadOn: loadSavedSet('pt_pal', freeRoads, id => isRoadOrPrintId(id) || CUSTOM.some(c => c.id === id)),
  flowerOn: loadSavedSet('pt_fl_pal', coreFlowers, isFlowerId),
  on: null,
  groundKey: 'grass', groundRgb: ORIG_GRASS_RGB.slice(),
  pix: null, res: null, tool: null, hist: [], redo: [],
  hl: null, comparing: false, editCache: new Map(),
  flipX: false, rot: 0, brushSize: 1,
  panelTab: 'gen',
  guideRow: -1, doneRows: new Set(), planKey: null, planGeo: null,
  planMode: 'full', focusDir: 'ltr', focusOrder: 'top', focusSegDone: new Set(), focusHlSeg: -1, focusGeo: null,
  mode: 'color', lineSrc: 'auto', lineThick: 1,
  lineStyle: 'road', fieldCorner: 'arc', fieldBase: 'solid',
  lineTile: 'path-urban-asphalt', lineFill: 'grass', fieldFloor: 'path-urban-asphalt',
  lineKey: null, lineBase: null, lineMask: null, overlay: null,
  tuneBefore: null, tuneAuto: null, tuneKeep: {},
  own: null // 开着工程时，这里放自己平时用的材料和设置
};
S.on = new Set(S.roadOn);

function savePal() {
  const road = S.matMode !== 'flower', flower = S.matMode !== 'road';
  if (road) S.roadOn = new Set([...S.on].filter(id => !isFlowerId(id)));
  if (flower) S.flowerOn = new Set([...S.on].filter(isFlowerId));
  if (S.own) return; // 开着工程时选的，只算这份工程的
  if (road) lsSet('pt_pal', JSON.stringify([...S.roadOn]));
  if (flower) lsSet('pt_fl_pal', JSON.stringify([...S.flowerOn]));
}
if ((lsGet('pt_custom') || '').includes('"terr-')) { saveCustom(); savePal(); } // 存着的也清掉，换回旧版就不会再冒出来

// ---- 打开工程时，材料和设置照工程里的来；换一张新图片，就换回自己平时用的 ----
const OWN_CHK = ['outline', 'smallOpt'], OWN_S = ['matMode', 'fieldCorner', 'fieldBase', 'lineTile', 'lineFill', 'fieldFloor', 'tuneAuto', 'tuneKeep'];
function enterProject() {
  if (S.own) return;
  const o = { custom: CUSTOM.map(c => ({ ...c })), on: new Set(S.on), roadOn: new Set(S.roadOn), flowerOn: new Set(S.flowerOn), ground: [S.groundKey, S.groundRgb.slice()], tune: readTune(), chk: {}, s: {} };
  OWN_CHK.forEach(id => { o.chk[id] = $(id).checked; });
  OWN_S.forEach(k => { o.s[k] = S[k]; });
  S.own = o;
}
function leaveProject() {
  const o = S.own; if (!o) return;
  S.own = null;
  CUSTOM.splice(0, CUSTOM.length, ...o.custom);
  rebuildCustomPal();
  Object.assign(S, o.s, { on: o.on, roadOn: o.roadOn, flowerOn: o.flowerOn });
  OWN_CHK.forEach(id => { $(id).checked = o.chk[id]; });
  setGround(...o.ground, true);
  writeTune(o.tune);
}
/** 开着工程时自己动手加、改、删的颜色，也算自己的，要存下来 */
function alsoOwn(change) {
  const o = S.own; if (!o) return;
  change(o);
  lsSet('pt_custom', JSON.stringify(o.custom));
  lsSet('pt_pal', JSON.stringify([...o.roadOn]));
}
const dropOwn = ids => alsoOwn(o => { o.custom = o.custom.filter(c => !ids.includes(c.id)); ids.forEach(id => { o.on.delete(id); o.roadOn.delete(id); }); });

const TEX = {};
let texTimer;
const onTexLoad = () => {
  if (!S.img || (S.view !== 'tile' && S.view !== 'plan')) return;
  clearTimeout(texTimer);
  texTimer = setTimeout(draw, 30);
};
function loadTexEntry(p) {
  const i = new Image(); i.onload = onTexLoad; i.src = p.tex; TEX[p.id] = i;
}
PAL.forEach(loadTexEntry);
// 会「整片外圈长一条边」的路面（柏油路、花径砖路……）：格子中间铺 inner，外圈从 tex 上取边
const INNER = {};
BASE_PAL.forEach(p => { if (!p.inner) return; const i = new Image(); i.onload = onTexLoad; i.src = p.inner; INNER[p.id] = i; });
// 会「跨多格拼接循环」的路面（拼花砖、海浪路……）：按世界坐标 span×span 格平铺整张实拍循环贴图
const TILE_TEX = {};
BASE_PAL.forEach(p => { if (!p.tile) return; const i = new Image(); i.onload = onTexLoad; i.src = p.tile; TILE_TEX[p.id] = i; });

// ---- 路面 / 花朵 / 自定义色板渲染与交互 ----
function flowerMatchesFilter(f) {
  const ff = S.flFilter;
  if (ff === 'all') return true;
  if (ff === 'w-shop') return f.rar === 'w' && (f.src === 'shop' || f.src === 'high' || f.src === 'quest');
  if (ff === 'w-islet') return f.rar === 'w' && (f.src === 'islet' || f.src === 'season');
  return f.rar === ff;
}
function palBadge(p) {
  if (p.kind === 'custom') return '<em class="tag t-cust">自定</em>';
  if (p.kind === 'flower') {
    if (p.rar !== 'w') { const t = RAR_TAG[p.rar]; return `<em class="tag ${t.cls}">${t.txt}</em>`; }
    if (p.src === 'islet' || p.src === 'season') return '<em class="tag t-islet">星屿</em>';
    if (p.src === 'high') return '<em class="tag t-high">高山</em>';
    return '';
  }
  return `${p.gacha ? '<em class="tag">抽卡</em>' : ''}${p.edge ? '<em class="tag edge">边框</em>' : ''}${p.span ? '<em class="tag span">拼花</em>' : ''}`;
}
function palTip(p) {
  if (p.kind === 'custom') return `${p.name}（自定义颜色 ${rgbHex(p.rgb)}）`;
  if (p.kind === 'flower') return `${p.name}｜${RAR_LABEL[p.rar]}（${p.rec}）`;
  if (p.id === 'path-urban-asphalt') return `${p.name}（目前唯一偏黑地砖；单格勾边无白线，连成片时外圈会出白线，大面积纯黑可按需取消勾选）`;
  return `${p.name}${p.gacha ? '（要抽卡）' : ''}${p.edge ? '（连成片时游戏会在外圈自动加一圈边）' : ''}${p.span ? '（跨格连续拼花路面，预览已按游戏内 2.5×2.5 格实铺拼接还原；单格铺设仅显示局部纹理）' : ''}`;
}
function drawCustomList() {
  const el = $('custList'), bd = $('custBadge');
  if (bd) { bd.textContent = String(CUSTOM.length); bd.hidden = !CUSTOM.length; }
  if (!CUSTOM.length) { el.innerHTML = ''; return; }
  el.innerHTML = CUSTOM.map(c => `<div class="cust-item" data-cid="${c.id}"><input type="color" value="${rgbHex(c.rgb)}" aria-label="修改 ${c.name} 颜色"><span>${c.name}</span><button type="button" class="sm" data-del="${c.id}" title="删除">×</button></div>`).join('');
}
function drawPal() {
  [...$('matTabs').children].forEach(el => el.classList.toggle('on', el.dataset.mat === S.matMode));
  $('roadBtns').hidden = S.matMode === 'flower';
  $('flowerTools').hidden = S.matMode === 'road';
  [...$('flFilter').children].forEach(el => el.classList.toggle('on', el.dataset.ff === S.flFilter));
  const roads = [...BASE_PAL.filter(p => p.kind === 'road' && !p.gacha), ...BASE_PAL.filter(p => p.gacha), ...BASE_PAL.filter(p => p.kind === 'print')];
  const flowers = FLOWERS.filter(flowerMatchesFilter);
  const customs = PAL.slice(STATIC_PAL_LEN);
  let order;
  if (S.matMode === 'road') order = [...customs, ...roads];
  else if (S.matMode === 'flower') order = [...customs, ...flowers];
  else order = [...customs, ...roads, ...flowers];
  $('pal').innerHTML = order.map(p => `<label class="${S.on.has(p.id) ? 'sel' : ''}" title="${palTip(p)}"><input type="checkbox" data-id="${p.id}" ${S.on.has(p.id) ? 'checked' : ''}>${palBadge(p)}<img src="${p.tex}" alt="">${p.kind === 'road' || p.kind === 'print' ? p.name.replace(/路$|印花$/, '') : p.name}</label>`).join('');
  $('palHint').textContent = S.matMode === 'flower'
    ? '默认选 11 色商店白花；悬停花朵可看来源与配方'
    : '抽卡路面与印花默认不选，按需勾选';
  drawCustomList();
}
function refreshPalettePickers() {
  drawPal();
  if (typeof drawBrush === 'function') drawBrush();
  if (typeof syncLineUI === 'function') syncLineUI();
}
function setMatMode(m) {
  if (m === S.matMode) return;
  savePal();
  S.matMode = m;
  const custOn = [...S.on].filter(id => CUSTOM.some(c => c.id === id));
  if (m === 'road') {
    S.on = new Set([...S.roadOn, ...custOn]);
  } else if (m === 'flower') {
    if (!S.flowerOn.size) S.flowerOn = coreFlowers();
    S.on = new Set([...S.flowerOn, ...custOn]);
  } else {
    if (!S.flowerOn.size) S.flowerOn = coreFlowers();
    S.on = new Set([...S.roadOn, ...S.flowerOn, ...custOn]);
  }
  refreshPalettePickers();
  run();
}
$('matTabs').onclick = e => { const b = e.target.closest('button[data-mat]'); if (b) setMatMode(b.dataset.mat); };
$('pal').addEventListener('change', e => { const id = e.target.dataset.id; if (!id) return; e.target.checked ? S.on.add(id) : S.on.delete(id); savePal(); drawPal(); run(); });
$('allRoad').onclick = () => {
  if (S.matMode === 'mix') { BASE_PAL.forEach(p => { if (p.kind !== 'grass') S.on.delete(p.id); }); freeRoads().forEach(id => S.on.add(id)); }
  else S.on = freeRoads();
  savePal(); drawPal(); run();
};
$('addGacha').onclick = () => { GACHA.forEach(id => S.on.add(id)); savePal(); drawPal(); run(); };
$('noRoad').onclick = () => { S.on.clear(); savePal(); drawPal(); run(); };
$('withPrint').onclick = () => { BASE_PAL.filter(p => p.kind === 'print').forEach(p => S.on.add(p.id)); savePal(); drawPal(); run(); };
$('flCore').onclick = () => {
  FLOWERS.forEach(f => S.on.delete(f.id));
  coreFlowers().forEach(id => S.on.add(id));
  savePal(); drawPal(); run();
};
$('flShop').onclick = () => {
  FLOWERS.forEach(f => S.on.delete(f.id));
  shopWhiteFlowers().forEach(id => S.on.add(id));
  savePal(); drawPal(); run();
};
$('flIslet').onclick = () => {
  FLOWERS.filter(f => f.rar === 'w' && (f.src === 'islet' || f.src === 'season')).forEach(f => S.on.add(f.id));
  savePal(); drawPal(); run();
};
$('flBlue').onclick = () => {
  FLOWERS.filter(f => f.rar === 'b').forEach(f => S.on.add(f.id));
  savePal(); drawPal(); run();
};
$('flHigh').onclick = () => {
  FLOWERS.filter(f => f.rar === 'p' || f.rar === 'g').forEach(f => S.on.add(f.id));
  savePal(); drawPal(); run();
};
$('flNone').onclick = () => {
  FLOWERS.forEach(f => S.on.delete(f.id));
  savePal(); drawPal(); run();
};
$('flFilter').onclick = e => {
  const b = e.target.closest('button[data-ff]'); if (!b) return;
  S.flFilter = b.dataset.ff; drawPal();
};

// ---- 自定义颜色增删改 ----
function rebuildCustomPal() {
  PAL.length = STATIC_PAL_LEN;
  CUSTOM.forEach(item => {
    const entry = buildCustomEntry(item);
    PAL.push(entry);
    loadTexEntry(entry);
  });
  if (S.brush >= PAL.length) S.brush = PAL.findIndex(p => p.kind === 'road');
  if (S.over) {
    for (let i = 0; i < S.over.length; i++) if (S.over[i] >= PAL.length) S.over[i] = -1;
  }
}
$('addCust').onclick = () => {
  const rgb = hexRgb($('custCol').value);
  const rawName = $('custName').value.trim();
  const name = rawName || `自定色 ${CUSTOM.length + 1}`;
  const style = $('custStyle').value === 'block' ? 'block' : 'flower';
  const id = 'cust-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 5);
  CUSTOM.push({ id, name, rgb, style });
  alsoOwn(o => { o.custom.push({ id, name, rgb, style }); o.on.add(id); o.roadOn.add(id); });
  saveCustom();
  rebuildCustomPal();
  S.on.add(id);
  $('custName').value = '';
  savePal();
  refreshPalettePickers();
  run();
};
$('custName').addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); $('addCust').click(); } });
$('custList').addEventListener('input', e => {
  if (e.target.type !== 'color') return;
  const row = e.target.closest('[data-cid]'); if (!row) return;
  const item = CUSTOM.find(c => c.id === row.dataset.cid); if (!item) return;
  item.rgb = hexRgb(e.target.value);
  alsoOwn(o => { const c = o.custom.find(c => c.id === item.id); if (c) c.rgb = item.rgb.slice(); });
  saveCustom();
  rebuildCustomPal();
  refreshPalettePickers();
  later(run);
});
$('custList').addEventListener('click', e => {
  const del = e.target.closest('button[data-del]'); if (!del) return;
  const id = del.dataset.del;
  const idx = CUSTOM.findIndex(c => c.id === id);
  if (idx < 0) return;
  CUSTOM.splice(idx, 1);
  S.on.delete(id); S.roadOn.delete(id);
  dropOwn([id]);
  saveCustom();
  rebuildCustomPal();
  savePal();
  refreshPalettePickers();
  run();
});
$('onlyCust').onclick = () => {
  if (!CUSTOM.length) { $('hov').textContent = '请先添加至少 1 个自定义颜色'; return; }
  S.on = new Set(CUSTOM.map(c => c.id));
  savePal(); drawPal(); run();
};
$('clearCust').onclick = () => {
  if (!CUSTOM.length) return;
  CUSTOM.forEach(c => { S.on.delete(c.id); S.roadOn.delete(c.id); });
  dropOwn(CUSTOM.map(c => c.id));
  CUSTOM.length = 0;
  saveCustom();
  rebuildCustomPal();
  savePal();
  refreshPalettePickers();
  run();
};

// ---- 空地背景切换（草地 / 雪地 / 沙滩 / 泥土 / 自定义）----
function setGround(key, customRgb, quiet) {
  S.groundKey = key;
  const preset = GROUNDS[key];
  const rgb = preset ? preset.rgb.slice() : (customRgb ? customRgb.slice() : ORIG_GRASS_RGB.slice());
  S.groundRgb = rgb;
  GRASS_BASE.rgb = rgb.slice();
  GRASS_BASE.lab = lab(rgb);
  GRASS_BASE.name = preset ? preset.name : '自定义空地（不铺）';
  GRASS_BASE.tex = key === 'grass' ? ORIG_GRASS_TEX : makeGroundTex(rgb);
  loadTexEntry(GRASS_BASE);
  // 同步更新所有花朵贴图的底色，使其与当前地面自然融合
  FLOWERS.forEach(f => { f.tex = makeFlowerTex(f.rgb, f.bi, rgb); loadTexEntry(f); });
  PAL.slice(STATIC_PAL_LEN).forEach(c => {
    if (c.style !== 'block') { c.tex = makeFlowerTex(c.rgb, null, rgb); loadTexEntry(c); }
  });
  [...$('groundBtns').querySelectorAll('button[data-gr]')].forEach(b => b.classList.toggle('on', b.dataset.gr === key));
  $('groundCol').value = rgbHex(rgb);
  refreshPalettePickers();
  if (!quiet) run();
}
$('groundBtns').addEventListener('click', e => {
  const b = e.target.closest('button[data-gr]'); if (!b) return;
  setGround(b.dataset.gr);
});
$('groundCol').addEventListener('input', e => {
  setGround('custom', hexRgb(e.target.value));
});
drawPal();

// ---- 自动检测主体裁切框（裁掉黑边/信箱边与大面积纯色留白）----
function detectSubjectCrop(im, forceTight) {
  const W = im.naturalWidth, H = im.naturalHeight;
  if (W < 24 || H < 24) return null;
  const sc = Math.min(1, 256 / Math.max(W, H));
  const sw = Math.max(1, Math.round(W * sc)), sh = Math.max(1, Math.round(H * sc));
  const c = document.createElement('canvas'); c.width = sw; c.height = sh;
  const g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(im, 0, 0, sw, sh);
  const d = g.getImageData(0, 0, sw, sh).data;
  const isStripUniform = (isCol, idx, a0, a1) => {
    let transp = 0, n = a1 - a0, sr = 0, sg = 0, sb = 0, op = 0;
    for (let t = a0; t < a1; t++) {
      const p = (isCol ? (t * sw + idx) : (idx * sw + t)) * 4;
      if (d[p + 3] < 128) transp++;
      else { sr += d[p]; sg += d[p + 1]; sb += d[p + 2]; op++; }
    }
    if (transp > n * 0.9 || op === 0) return true;
    const mr = sr / op, mg = sg / op, mb = sb / op;
    const lim = forceTight ? 22 : 10;
    for (let t = a0; t < a1; t++) {
      const p = (isCol ? (t * sw + idx) : (idx * sw + t)) * 4;
      if (d[p + 3] < 128) continue;
      if (Math.abs(d[p] - mr) > lim || Math.abs(d[p + 1] - mg) > lim || Math.abs(d[p + 2] - mb) > lim) return false;
    }
    return true;
  };
  let x0 = 0, y0 = 0, x1 = sw, y1 = sh;
  while (x1 - x0 > 16 && isStripUniform(true, x0, y0, y1)) x0++;
  while (x1 - x0 > 16 && isStripUniform(true, x1 - 1, y0, y1)) x1--;
  while (y1 - y0 > 16 && isStripUniform(false, y0, x0, x1)) y0++;
  while (y1 - y0 > 16 && isStripUniform(false, y1 - 1, x0, x1)) y1--;
  const hadBars = (x0 > sw * 0.12 && (sw - x1) > sw * 0.12) || (y0 > sh * 0.12 && (sh - y1) > sh * 0.12);

  // 在去掉信箱边后的区域内，用外围泛洪找到前景主体包围盒
  const bw = x1 - x0, bh = y1 - y0;
  const edge = [];
  for (let x = 0; x < bw; x++) { edge.push(x); if (bh > 1) edge.push((bh - 1) * bw + x); }
  for (let y = 1; y < bh - 1; y++) { edge.push(y * bw); if (bw > 1) edge.push(y * bw + bw - 1); }
  const bg = new Uint8Array(bw * bh);
  let opCnt = 0;
  const buckets = new Map();
  for (const idx of edge) {
    const x = idx % bw, y = (idx / bw) | 0, p = ((y0 + y) * sw + (x0 + x)) * 4;
    if (d[p + 3] < 128) continue;
    opCnt++;
    const k = `${d[p] >> 4},${d[p + 1] >> 4},${d[p + 2] >> 4}`;
    let bk = buckets.get(k); if (!bk) { bk = [0, 0, 0, 0]; buckets.set(k, bk); }
    bk[0] += d[p]; bk[1] += d[p + 1]; bk[2] += d[p + 2]; bk[3]++;
  }
  if (opCnt < edge.length * 0.35) {
    for (let y = 0; y < bh; y++) for (let x = 0; x < bw; x++) {
      if (d[((y0 + y) * sw + (x0 + x)) * 4 + 3] < 128) bg[y * bw + x] = 1;
    }
  } else {
    let top = null;
    for (const bk of buckets.values()) if (!top || bk[3] > top[3]) top = bk;
    if (top && top[3] > edge.length * 0.35) {
      const mr = top[0] / top[3], mg = top[1] / top[3], mb = top[2] / top[3];
      const dLim2 = forceTight ? 784 : 256;
      const matchPx = (pxX, pxY) => {
        const p = ((y0 + pxY) * sw + (x0 + pxX)) * 4;
        if (d[p + 3] < 128) return true;
        const dr = d[p] - mr, dg = d[p + 1] - mg, db = d[p + 2] - mb;
        return dr * dr + dg * dg + db * db < dLim2;
      };
      // 非紧贴裁剪时，只对至少包住 3 个角（或左/上/右三边）的纯色底做主体泛洪，避免把风景照顶部的过曝天空裁掉
      let allowFlood = !!forceTight;
      if (!allowFlood) {
        let cHit = 0;
        for (const [cx, cy] of [[0, 0], [bw - 1, 0], [0, bh - 1], [bw - 1, bh - 1]]) if (matchPx(cx, cy)) cHit++;
        let tHit = 0, lHit = 0, rHit = 0;
        for (let x = 0; x < bw; x++) if (matchPx(x, 0)) tHit++;
        for (let y = 0; y < bh; y++) { if (matchPx(0, y)) lHit++; if (matchPx(bw - 1, y)) rHit++; }
        allowFlood = cHit >= 3 || (tHit / bw > 0.7 && lHit / bh > 0.55 && rHit / bh > 0.55);
      }
      if (allowFlood) {
        const isBg = idx => matchPx(idx % bw, (idx / bw) | 0);
        const st = [];
        for (const idx of edge) if (!bg[idx] && isBg(idx)) { bg[idx] = 1; st.push(idx); }
        while (st.length) {
          const i = st.pop(), cx = i % bw, cy = (i / bw) | 0;
          for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const nx = cx + dx, ny = cy + dy; if (nx < 0 || ny < 0 || nx >= bw || ny >= bh) continue;
            const j = ny * bw + nx; if (bg[j]) continue;
            if (isBg(j)) { bg[j] = 1; st.push(j); }
          }
        }
      }
    }
  }
  let mnx = bw, mxx = -1, mny = bh, mxy = -1;
  for (let y = 0; y < bh; y++) for (let x = 0; x < bw; x++) {
    if (!bg[y * bw + x]) {
      if (x < mnx) mnx = x; if (x > mxx) mxx = x;
      if (y < mny) mny = y; if (y > mxy) mxy = y;
    }
  }
  if (mxx < mnx || mxy < mny) return null;
  const padX = Math.max(1, Math.round((mxx - mnx + 1) * 0.03));
  const padY = Math.max(1, Math.round((mxy - mny + 1) * 0.03));
  const fx0 = Math.max(0, x0 + mnx - padX), fy0 = Math.max(0, y0 + mny - padY);
  const fx1 = Math.min(sw, x0 + mxx + 1 + padX), fy1 = Math.min(sh, y0 + mxy + 1 + padY);
  const areaRatio = ((fx1 - fx0) * (fy1 - fy0)) / (sw * sh);
  if (!forceTight && !hadBars && areaRatio >= 0.72) return null;
  // 非紧贴裁剪且仅单边被削（如照片顶部纯白天空），不误裁画面主体
  const trimmedSides = (fx0 > 2 ? 1 : 0) + (sw - fx1 > 2 ? 1 : 0) + (fy0 > 2 ? 1 : 0) + (sh - fy1 > 2 ? 1 : 0);
  if (!forceTight && !hadBars && trimmedSides <= 1) return null;
  if (forceTight && areaRatio >= 0.96) return null;
  const rx = Math.floor(fx0 / sc), ry = Math.floor(fy0 / sc);
  return { x: rx, y: ry, w: Math.min(W - rx, Math.ceil((fx1 - fx0) / sc)), h: Math.min(H - ry, Math.ceil((fy1 - fy0) / sc)) };
}

// ---- 智能图片识别与自动匹配最优参数（纯本地 ~15ms）----
function analyzeImage(im, force) {
  const c = cropBox() || { x: 0, y: 0, w: im.naturalWidth, h: im.naturalHeight };
  const sc = Math.min(1, 128 / Math.max(1, c.w, c.h));
  const sw = Math.max(8, Math.round(c.w * sc)), sh = Math.max(8, Math.round(c.h * sc));
  const cvA = document.createElement('canvas'); cvA.width = sw; cvA.height = sh;
  const g = cvA.getContext('2d', { willReadFrequently: true });
  g.drawImage(im, c.x, c.y, c.w, c.h, 0, 0, sw, sh);
  const d = g.getImageData(0, 0, sw, sh).data;
  const N = sw * sh;

  // 1. 边缘透明与纯色背景检测（按顺时针绕外圈顺序，保证相邻像素比较准确）
  const edge = [];
  for (let x = 0; x < sw; x++) edge.push(x);
  for (let y = 1; y < sh; y++) edge.push(y * sw + sw - 1);
  if (sh > 1) for (let x = sw - 2; x >= 0; x--) edge.push((sh - 1) * sw + x);
  if (sw > 1) for (let y = sh - 2; y >= 1; y--) edge.push(y * sw);
  let edgeTransp = 0;
  for (const idx of edge) if (d[idx * 4 + 3] < 128) edgeTransp++;
  const isTranspPng = edgeTransp / edge.length > 0.35;

  let hasCleanSolidBg = false, bgRefLab = null;
  if (!isTranspPng) {
    let best = null;
    for (const shift of [0, 8]) {
      const cnt = new Map();
      for (const idx of edge) {
        const p = idx * 4; if (d[p + 3] < 128) continue;
        const k = `${Math.min(255, d[p] + shift) >> 4},${Math.min(255, d[p + 1] + shift) >> 4},${Math.min(255, d[p + 2] + shift) >> 4}`;
        let bk = cnt.get(k); if (!bk) { bk = [0, 0, 0, 0]; cnt.set(k, bk); }
        bk[0] += d[p]; bk[1] += d[p + 1]; bk[2] += d[p + 2]; bk[3]++;
      }
      for (const bk of cnt.values()) if (!best || bk[3] > best[3]) best = bk;
    }
    if (best && best[3] > edge.length * 0.35) {
      const mr = best[0] / best[3], mg = best[1] / best[3], mb = best[2] / best[3];
      bgRefLab = lab([mr, mg, mb]);
      const dist2 = idx => {
        const p = idx * 4; if (d[p + 3] < 128) return 0;
        const dr = d[p] - mr, dg = d[p + 1] - mg, db = d[p + 2] - mb;
        return dr * dr + dg * dg + db * db;
      };
      let edgeTight = 0, edgeSmooth = 0;
      for (let ei = 0; ei < edge.length; ei++) {
        const idx = edge[ei];
        if (dist2(idx) < 400) edgeTight++;
        const nx = edge[(ei + 1) % edge.length], p1 = idx * 4, p2 = nx * 4;
        if (Math.abs(d[p1] - d[p2]) + Math.abs(d[p1 + 1] - d[p2 + 1]) + Math.abs(d[p1 + 2] - d[p2 + 2]) <= 10) edgeSmooth++;
      }
      const cornerPatchOk = (x0, y0) => {
        let sr = 0, sg = 0, sb = 0, n = 0;
        for (let dy = 0; dy < 3; dy++) for (let dx = 0; dx < 3; dx++) {
          const x = Math.min(sw - 1, Math.max(0, x0 + dx)), y = Math.min(sh - 1, Math.max(0, y0 + dy));
          const p = (y * sw + x) * 4; if (d[p + 3] < 128) continue;
          sr += d[p]; sg += d[p + 1]; sb += d[p + 2]; n++;
        }
        if (!n) return true;
        const dr = sr / n - mr, dg = sg / n - mg, db = sb / n - mb;
        return dr * dr + dg * dg + db * db < 676;
      };
      let corners = 0;
      if (cornerPatchOk(0, 0)) corners++;
      if (cornerPatchOk(sw - 3, 0)) corners++;
      if (cornerPatchOk(0, sh - 3)) corners++;
      if (cornerPatchOk(sw - 3, sh - 3)) corners++;
      let topM = 0, leftM = 0, rightM = 0;
      for (let x = 0; x < sw; x++) if (dist2(x) < 676) topM++;
      for (let y = 0; y < sh; y++) { if (dist2(y * sw) < 676) leftM++; if (dist2(y * sw + sw - 1) < 676) rightM++; }
      const tightFrac = edgeTight / edge.length, smoothFrac = edgeSmooth / edge.length;
      // 需要包住至少 3 个角或左/上/右三边，且边缘本身平滑（排除暗色噪点夜景和仅顶部过曝天空）
      hasCleanSolidBg = smoothFrac >= 0.55 && (
        (tightFrac >= 0.48 && corners >= 3) ||
        (tightFrac >= 0.60 && topM / sw > 0.70 && leftM / sh > 0.52 && rightM / sh > 0.52)
      );
    }
  }

  // 2. 在 128px 上快速模拟去背泛洪，检测是否会吃进主体中心（如白发/白衣/黑底黑衣）
  const simFlood = tolVal => {
    const T2 = tolVal * tolVal, bgM = new Uint8Array(N), q = new Int32Array(N);
    let head = 0, tail = 0;
    const match = idx => {
      const p = idx * 4;
      if (d[p + 3] < 128) return true;
      return d2(labI(d[p], d[p + 1], d[p + 2]), bgRefLab) < T2;
    };
    for (const idx of edge) if (!bgM[idx] && match(idx)) { bgM[idx] = 1; q[tail++] = idx; }
    while (head < tail) {
      const i = q[head++], x = i % sw, y = (i / sw) | 0;
      if (x > 0 && !bgM[i - 1] && match(i - 1)) { bgM[i - 1] = 1; q[tail++] = i - 1; }
      if (x + 1 < sw && !bgM[i + 1] && match(i + 1)) { bgM[i + 1] = 1; q[tail++] = i + 1; }
      if (y > 0 && !bgM[i - sw] && match(i - sw)) { bgM[i - sw] = 1; q[tail++] = i - sw; }
      if (y + 1 < sh && !bgM[i + sw] && match(i + sw)) { bgM[i + sw] = 1; q[tail++] = i + sw; }
    }
    let cTot = 0, cEat = 0;
    const cx0 = Math.floor(sw * 0.3), cx1 = Math.ceil(sw * 0.7);
    const cy0 = Math.floor(sh * 0.3), cy1 = Math.ceil(sh * 0.7);
    for (let y = cy0; y < cy1; y++) for (let x = cx0; x < cx1; x++) {
      cTot++; if (bgM[y * sw + x]) cEat++;
    }
    // 抠图边界有多少是「糊」的：两边颜色几乎一样，说明断在渐变里（光晕、暗角），不是断在主体轮廓上
    let rim = 0, soft = 0;
    const px = i => labI(d[i * 4], d[i * 4 + 1], d[i * 4 + 2]);
    for (let y = 1; y < sh - 1; y++) for (let x = 1; x < sw - 1; x++) {
      const i = y * sw + x; if (bgM[i]) continue;
      for (const j of [i - 1, i + 1, i - sw, i + sw]) if (bgM[j]) { rim++; if (d2(px(i), px(j)) < 20) soft++; break; }
    }
    return { bgM, floodRatio: tail / N, centerEaten: cTot ? cEat / cTot : 0, soft: rim ? soft / rim : 0 };
  };

  let bgMode = 'off', bgTol = 13, solidBgMask = null;
  if (isTranspPng) {
    bgMode = 'transp'; bgTol = 13;
  } else if (hasCleanSolidBg && bgRefLab) {
    const f13 = simFlood(13);
    // 断在渐变里就放宽容差再试；还是不行就别抠，免得留下一大块脏底
    const wide = f13.soft > 0.2 && [20, 26].map(t => ({ t, f: simFlood(t) }))
      .find(({ f }) => f.soft < 0.12 && f.floodRatio <= 0.76 && f.centerEaten <= Math.max(0.2, f13.centerEaten + 0.06));
    if (wide) {
      bgMode = 'solid'; bgTol = wide.t; solidBgMask = wide.f.bgM;
    } else if (f13.soft > 0.2) {
      bgMode = 'bleed';
    } else if (f13.floodRatio <= 0.76 && f13.centerEaten <= 0.45) {
      bgMode = 'solid'; bgTol = 13; solidBgMask = f13.bgM;
    } else {
      const f7 = simFlood(7);
      if (f7.floodRatio <= 0.74 && f7.centerEaten <= 0.28) {
        bgMode = 'tight'; bgTol = 7; solidBgMask = f7.bgM;
      } else if (bgRefLab[0] < 14) {
        // 常见于透明 PNG 存手机后变纯黑底，且角色穿深色衣服：用极小容差 5 只抠纯黑底
        const f5 = simFlood(5);
        if (f5.floodRatio <= 0.74 && f5.centerEaten <= 0.25) {
          bgMode = 'tight'; bgTol = 5; solidBgMask = f5.bgM;
        } else {
          bgMode = 'bleed';
        }
      } else {
        bgMode = 'bleed';
      }
    }
  }

  // 3. 统计全图线稿特征与前景曝光/色彩/纹理特征
  let opaqueN = 0, allChromaLow = 0, paperCnt = 0, inkCnt = 0, midGrayCnt = 0;
  const fgMask = new Uint8Array(N);
  let fgN = 0;
  for (let i = 0; i < N; i++) {
    const p = i * 4; if (d[p + 3] < 128) continue;
    const r = d[p], gg = d[p + 1], b = d[p + 2];
    const mx = Math.max(r, gg, b), mn = Math.min(r, gg, b), ch = mx - mn;
    const L = labI(r, gg, b)[0];
    opaqueN++;
    if (ch < 22) allChromaLow++;
    if (L > 82 && ch < 22) paperCnt++;
    else if (L < 55 && ch < 32) inkCnt++;
    else if (L >= 55 && L <= 82 && ch < 22) midGrayCnt++;
    if (!solidBgMask || !solidBgMask[i]) { fgMask[i] = 1; fgN++; }
  }
  if (fgN < N * 0.04) {
    fgN = 0;
    for (let i = 0; i < N; i++) if (d[i * 4 + 3] >= 128) { fgMask[i] = 1; fgN++; }
  }
  const safeOp = Math.max(1, opaqueN), safeFg = Math.max(1, fgN);

  const lHist = new Int32Array(101);
  const rgbBins = new Int32Array(512);
  let sumL = 0, overexpCnt = 0, nearWhiteCnt = 0, underexpCnt = 0, satHighCnt = 0;
  for (let i = 0; i < N; i++) {
    if (!fgMask[i]) continue;
    const p = i * 4, r = d[p], gg = d[p + 1], b = d[p + 2];
    const mx = Math.max(r, gg, b), mn = Math.min(r, gg, b);
    const L = labI(r, gg, b)[0];
    sumL += L;
    lHist[Math.max(0, Math.min(100, Math.round(L)))]++;
    if ((r >= 240 && gg >= 240 && b >= 240) || L > 94) overexpCnt++;
    if (L > 88) nearWhiteCnt++;
    if (L < 14) underexpCnt++;
    if (mx > 55 && (mx - mn) / mx > 0.32) satHighCnt++;
    rgbBins[((r >> 5) << 6) | ((gg >> 5) << 3) | (b >> 5)]++;
  }
  const pctL = q => {
    const target = safeFg * q; let acc = 0;
    for (let v = 0; v <= 100; v++) { acc += lHist[v]; if (acc >= target) return v; }
    return 100;
  };
  const meanL = sumL / safeFg, p95L = pctL(0.95);
  const overexpFrac = overexpCnt / safeFg, nearWhiteFrac = nearWhiteCnt / safeFg, underexpFrac = underexpCnt / safeFg;
  const satRatio = satHighCnt / safeFg;

  const binThresh = Math.max(4, safeFg * 0.004);
  let majorBins = 0;
  const binCounts = [];
  for (let i = 0; i < 512; i++) {
    if (rgbBins[i] >= binThresh) majorBins++;
    if (rgbBins[i] > 0) binCounts.push(rgbBins[i]);
  }
  binCounts.sort((a, b) => b - a);
  let top6Sum = 0;
  for (let i = 0; i < Math.min(6, binCounts.length); i++) top6Sum += binCounts[i];
  const top6Cover = top6Sum / safeFg;

  let flatCnt = 0, edgeCnt = 0, innerN = 0;
  for (let y = 1; y < sh - 1; y++) {
    for (let x = 1; x < sw - 1; x++) {
      const i = y * sw + x;
      if (!fgMask[i] || !fgMask[i - 1] || !fgMask[i + 1] || !fgMask[i - sw] || !fgMask[i + sw]) continue;
      innerN++;
      const p = i * 4, r = d[p], gg = d[p + 1], b = d[p + 2];
      let md = 0;
      for (const j of [i - 1, i + 1, i - sw, i + sw]) {
        const q = j * 4;
        const dd = Math.abs(r - d[q]) + Math.abs(gg - d[q + 1]) + Math.abs(b - d[q + 2]);
        if (dd > md) md = dd;
      }
      if (md < 12) flatCnt++;
      else if (md > 75) edgeCnt++;
    }
  }
  const safeIn = Math.max(1, innerN);
  const flatRatio = flatCnt / safeIn, edgeRatio = edgeCnt / safeIn;

  // 细深色线条（两侧都比自己亮）：手绘勾线多，照片里很少
  let ridge = 0;
  const LL = new Float32Array(N);
  for (let i = 0; i < N; i++) LL[i] = labI(d[i * 4], d[i * 4 + 1], d[i * 4 + 2])[0];
  for (let y = 2; y < sh - 2; y++) for (let x = 2; x < sw - 2; x++) {
    const i = y * sw + x; if (!fgMask[i]) continue;
    const l = LL[i] + 14;
    if ((LL[i - 2] > l && LL[i + 2] > l) || (LL[i - 2 * sw] > l && LL[i + 2 * sw] > l)) ridge++;
  }
  const ridgeRatio = ridge / safeFg;
  // 除去接近纯白的部分，剩下的画面最暗的一成有多亮：真过曝的图整张都发白，几乎没有深色
  let contN = 0, inkN = 0; for (let v = 0; v <= 92; v++) { contN += lHist[v]; if (v < 35) inkN += lHist[v]; }
  let darkL = 92;
  for (let v = 0, acc = 0; v <= 92; v++) { acc += lHist[v]; if (acc >= contN * 0.1) { darkL = v; break; } }

  // 4. 综合决策出最优推荐方案
  const isLineArt = (allChromaLow / safeOp >= 0.88) && (paperCnt / safeOp >= 0.52) &&
    (inkCnt / safeOp >= 0.012) && (inkCnt / safeOp <= 0.42) && (midGrayCnt / safeOp < 0.20);

  if (force ? force === 'lineart' : isLineArt) {
    return {
      kind: 'lineart', label: '黑白线稿',
      mode: 'line', lineSrc: isLineArt ? 'ink' : 'auto', lineSens: 50, lineThick: 1,
      size: (inkCnt / safeOp > 0.06 || edgeRatio > 0.12) ? 64 : 56,
      bg: isTranspPng || hasCleanSolidBg, tol: 13,
      bri: 0, con: 0, sat: 0,
      reasons: ['切到线条画模式']
    };
  }

  const hasSolid = bgMode === 'solid' || bgMode === 'tight';
  const cut = isTranspPng || hasSolid;
  let style = 'photo';
  if (force) style = force;
  else if (cut && majorBins <= 16 && top6Cover >= 0.72 && flatRatio >= 0.50) style = 'sticker';
  // 抠好底的角色图、有勾线的图按插画处理；没有勾线的大片渐变多半是照片或壁纸
  else if (cut || ridgeRatio >= 0.07 || (flatRatio >= 0.5 && majorBins <= 24 && ridgeRatio >= 0.03)) style = 'anime';
  const baseLabel = { photo: '照片 / 场景', anime: '插画 / 角色', sticker: '简单图案' }[style];

  let k = 12, det = 55, size = 64, lineart = true;
  if (style === 'sticker') {
    k = Math.max(6, Math.min(10, majorBins + 1)); det = 55; size = 48; lineart = true;
  } else if (style === 'anime') {
    k = 12; det = 60; size = (edgeRatio > 0.16 || majorBins > 22) ? 72 : 64; lineart = true;
  } else {
    k = 14; det = 45; size = edgeRatio > 0.16 ? 80 : 64; lineart = false;
  }

  let bg = false, tol = 13;
  if (isTranspPng) { bg = true; tol = 13; }
  else if (hasSolid) { bg = true; tol = bgTol; }

  let bri = 0, con = 0, label = baseLabel;
  const reasons = [];
  // 白发、白衣、白底都不算过曝：要整张发白、几乎没有深色才压暗
  const isOverexp = style !== 'sticker' && !cut && majorBins >= 10 && darkL >= 52 && inkN < safeFg * 0.008 && (
    (overexpFrac >= 0.15 && meanL >= 70 && p95L >= 94) ||
    (overexpFrac >= 0.26 && nearWhiteFrac >= 0.38)
  );
  const isUnderexp = !isOverexp && style !== 'sticker' && meanL < 30 && underexpFrac >= 0.30 && p95L < 72;

  if (isOverexp) {
    bri = -Math.round(Math.min(18, Math.max(8, (meanL - 66) * 0.6 + overexpFrac * 14)));
    con = Math.round(Math.min(16, Math.max(8, 6 + overexpFrac * 22)));
    label += '（过曝）';
    reasons.push('原图发白，压暗一点');
  } else if (isUnderexp) {
    bri = Math.round(Math.min(20, Math.max(10, (36 - meanL) * 0.85)));
    con = 8;
    label += '（偏暗）';
    reasons.push('原图偏暗，提亮一点');
  }

  return {
    kind: style, label, mode: 'color', size, k, det, bg, tol,
    gamut: true, sepTone: true, lineart, clean: true, dither: false, grass: false, clear: false,
    bri, con, sat: 0, reasons
  };
}

function showAutoBar(text, kind) {
  const bar = $('autoBar');
  bar.hidden = !text;
  $('autoBarTxt').textContent = text || '';
  $('autoUndo').hidden = !text || !S.tuneBefore;
  [...$('autoKinds').children].forEach(b => b.classList.toggle('on', b.dataset.kind === kind));
}

// 智能调参会动到的所有设置。long 是长边格数：换了图比例会变，按长边记才还原得回来
const TUNE_VAL = { k: '颜色数', det: '细节保留', tol: '去背容差', bri: '亮度', con: '对比度', sat: '饱和度', lineSens: '线条灵敏度' };
const TUNE_CHK = { bg: '去背景', grass: '草地算颜色', clear: '近看也清楚', gamut: '色域适配', sepTone: '近似色拉开', lineart: '细线稿增强', clean: '清理杂点', dither: '抖动', lineClean: '清理散点' };
const TUNE_S = ['mode', 'lineStyle', 'lineSrc', 'lineThick'];
// 这几项是个人习惯，不随图变：手动改过就一直沿用，换图也不覆盖
const TUNE_KEEP = ['long', 'k', 'det', 'clear', 'gamut', 'sepTone', 'lineart', 'clean', 'dither', 'grass'];
function readTune() {
  const o = { long: Math.max(+$('w').value || 48, +$('h').value || 48) };
  for (const id in TUNE_VAL) o[id] = +$(id).value;
  for (const id in TUNE_CHK) o[id] = $(id).checked;
  for (const id of TUNE_S) o[id] = S[id];
  return o;
}
function writeTune(o) {
  const VAL_TXT = { k: 'kv', det: 'detv', tol: 'tolv', bri: 'briv', con: 'conv', sat: 'satv', lineSens: 'lineSensV' };
  for (const id in TUNE_VAL) if (id in o) { $(id).value = o[id]; $(VAL_TXT[id]).textContent = $(id).value; }
  if ('tol' in o) { $('wandTol').value = o.tol; $('wandTolV').textContent = $('wandTol').value; }
  for (const id in TUNE_CHK) if (id in o) $(id).checked = o[id];
  for (const id of TUNE_S) if (id in o) S[id] = o[id];
  if ('long' in o) { const side = effRatio() <= 1 ? 'w' : 'h'; $(side).value = o.long; sizeFromRatio(side); }
  syncBgTolUI(); syncLineUI();
}

// again：用户主动点「智能调优」或换识别类型，全部重算；否则是刚上传，沿用手动改过的习惯设置
function applyAutoTune(kind, again) {
  if (!S.img) return null;
  const p = analyzeImage(S.img, kind), now = readTune();
  if (!S.tuneBefore) S.tuneBefore = now;
  const kept = {};
  if (again) S.tuneKeep = {};
  else if (S.tuneAuto) {
    for (const id of TUNE_KEEP) if (S.tuneBefore[id] !== S.tuneAuto[id]) S.tuneKeep[id] = S.tuneBefore[id];
    Object.assign(kept, S.tuneKeep);
  }
  const want = { long: p.size, tol: p.tol ?? 13, bri: p.bri, con: p.con, sat: p.sat, bg: !!p.bg, grass: false };
  if (p.mode === 'line') Object.assign(want, { mode: 'line', lineStyle: 'road', lineSrc: p.lineSrc, lineThick: p.lineThick, lineSens: p.lineSens, lineClean: true });
  else Object.assign(want, { mode: 'color', k: p.k, det: p.det, clear: p.clear, gamut: p.gamut, sepTone: p.sepTone, lineart: p.lineart, clean: p.clean, dither: p.dither });
  writeTune({ ...S.tuneBefore, ...want, ...kept });
  const after = readTune();
  S.tuneAuto = { ...S.tuneBefore, ...want };
  // 一句话说清改了什么
  const was = S.tuneBefore, diff = [];
  if (was.mode !== after.mode) diff.push(after.mode === 'line' ? '改用线条画' : '改用彩色像素画');
  diff.push(`大小 ${$('w').value}×${$('h').value}`);
  const useful = after.mode === 'line' ? ['lineSens', 'lineClean', 'bg'] : Object.keys({ ...TUNE_VAL, ...TUNE_CHK }).filter(id => !id.startsWith('line') || id === 'lineart');
  for (const id of useful) {
    if (was[id] === after[id] || (id === 'tol' && !after.bg)) continue;
    diff.push(id in TUNE_CHK ? `${after[id] ? '开' : '关'}${TUNE_CHK[id]}` : `${TUNE_VAL[id]} ${was[id]}→${after[id]}`);
  }
  const keepTxt = Object.keys(kept).map(id => id === 'long' ? '大小' : TUNE_VAL[id] || TUNE_CHK[id]);
  const why = p.reasons.length ? `（${p.reasons.join('，')}）` : '';
  showAutoBar(`看着像「${p.label}」${why}，已调好：${diff.join('、')}。${keepTxt.length ? `你改过的${keepTxt.join('、')}没动。` : ''}`, p.kind);
  return p;
}
function undoAutoTune() {
  if (!S.tuneBefore) return;
  const old = S.tuneBefore;
  writeTune(old);
  S.tuneBefore = null;
  showAutoBar('已改回调整之前的设置。认错类型的话，点左边换一个再试。', '');
  run();
}

// ---- 左侧 3 标签检查器与条件显隐 ----
function syncBgTolUI() {
  if ($('tolBox')) $('tolBox').hidden = !$('bg').checked;
}
syncBgTolUI();
function setPanelTab(tab) {
  S.panelTab = tab;
  if ($('panelTabs')) {
    [...$('panelTabs').children].forEach(b => {
      const on = b.dataset.pt === tab;
      b.classList.toggle('on', on);
      b.setAttribute('aria-selected', String(on));
    });
  }
  $('paneGen').hidden = tab !== 'gen';
  $('paneMat').hidden = tab !== 'mat';
  $('paneEdit').hidden = tab !== 'edit';
}
if ($('panelTabs')) {
  $('panelTabs').onclick = e => {
    const b = e.target.closest('button[data-pt]');
    if (b) setPanelTab(b.dataset.pt);
  };
}

// ---- 上传与示例图 ----
function resetAdjState() {
  $('bri').value = 0; $('briv').textContent = '0';
  $('con').value = 0; $('conv').textContent = '0';
  $('sat').value = 0; $('satv').textContent = '0';
  S.flipX = false; S.rot = 0;
  $('flipX').classList.remove('on');
  $('rot90').textContent = '旋转 90°';
}
function showUpMsg(text, ok) {
  const els = [$('upMsg'), $('upMsgSide')].filter(Boolean), hv = $('hov');
  if (!text) {
    els.forEach(el => { el.hidden = true; el.textContent = ''; el.classList.remove('ok'); });
    hv.classList.remove('err');
    return;
  }
  els.forEach(el => { el.textContent = text; el.classList.toggle('ok', !!ok); el.hidden = false; });
  if (!ok) { hv.textContent = text; hv.classList.add('err'); }
}
function loadImageUrl(url, revokeAfter, onDone, onFail) {
  const im = new Image();
  im.onload = () => {
    if (revokeAfter) URL.revokeObjectURL(url);
    showUpMsg('');
    S.img = im; S.imgId = Date.now(); S.crop = null; S.hl = null; S.editCache.clear();
    S.guideRow = -1; S.doneRows = new Set(); S.planKey = null; S.focusSegDone = new Set(); S.focusHlSeg = -1;
    $('workspace').classList.remove('is-empty');
    if (onDone) { showAutoBar(''); onDone(im); }
    else {
      leaveProject();
      S.tuneBefore = readTune();
      resetAdjState();
      const auto = $('autoCrop').checked ? detectSubjectCrop(im, false) : null;
      S.crop = auto;
      $('cropHint').textContent = auto ? '已自动裁掉周围留白（点「不裁剪」恢复）' : '可在「原图」里拖框手动裁剪';
      if ($('autoTune') && $('autoTune').checked) {
        applyAutoTune();
      } else {
        showAutoBar('');
        sizeFromRatio('w');
      }
      // 手机竖屏首次加载自动适配缩放，确保整张效果图完整显示在首屏内
      if (window.innerWidth <= 860 && !$('gameView').checked) {
        const sw = Math.max(240, ($('stage').clientWidth || (window.innerWidth - 36)) - 20);
        const W = Math.max(1, +$('w').value | 0 || 48);
        $('zm').value = Math.max(2, Math.min(8, Math.floor(sw / W)));
      }
      run();
      if (window.innerWidth <= 860 && window.scrollY > 120) {
        $('viewBox').scrollIntoView({ behavior: 'smooth', block: 'start' });
      }
    }
  };
  im.onerror = () => {
    if (revokeAfter) URL.revokeObjectURL(url);
    if (onFail) onFail();
    else {
      const msg = '无法读取该图片（苹果 HEIC 格式或 App 内置浏览器受限时常见）。建议把图截个图再上传，或点右上角用系统浏览器打开。';
      showUpMsg(msg, false);
      $('hov').textContent = msg;
    }
  };
  im.src = url;
}
function load(file) {
  if (!file) return;
  const tp = (file.type || '').toLowerCase();
  const nm = (file.name || '').toLowerCase();
  // 兼容安卓相册/微信/B站内置浏览器 file.type 为空或 octet-stream 的情况，不静默拦截
  if (tp && !tp.startsWith('image/') && tp !== 'application/octet-stream') {
    showUpMsg('请选择图片文件（JPG / PNG / WebP 等）', false);
    return;
  }
  const failMsg = () => {
    const isHeic = /\.heic$|\.heif$/.test(nm) || tp.includes('heic') || tp.includes('heif');
    const msg = isHeic
      ? '暂不支持直接解析苹果 HEIC 原图：请把图片截个图再上传截屏即可！'
      : '图片读取失败（可能是 HEIC 格式或 App 内置浏览器受限）。建议截个图再传，或点右上角「用浏览器打开」。';
    showUpMsg(msg, false);
    $('hov').textContent = msg;
  };
  const fallbackReader = () => {
    try {
      const fr = new FileReader();
      fr.onload = () => typeof fr.result === 'string' ? loadImageUrl(fr.result, false, null, failMsg) : failMsg();
      fr.onerror = failMsg;
      fr.readAsDataURL(file);
    } catch { failMsg(); }
  };
  try {
    if (typeof URL !== 'undefined' && URL.createObjectURL) {
      loadImageUrl(URL.createObjectURL(file), true, null, fallbackReader);
    } else {
      fallbackReader();
    }
  } catch {
    fallbackReader();
  }
}
$('drop').onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); $('file').click(); } };
if ($('changeImgBtn')) $('changeImgBtn').onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); $('file').click(); } };
$('file').onchange = e => { const f = e.target.files && e.target.files[0]; if (f) load(f); e.target.value = ''; };
function hasUnsavedEdits() {
  return !!((S.mask && S.mask.some(Boolean)) || (S.over && S.over.some(v => v >= 0)) || S.editCache.size > 0);
}
function loadDroppedOrPasted(file) {
  if (!file) return;
  if (S.img) {
    const msg = hasUnsavedEdits()
      ? '当前画布有手动修图内容，确定替换为新图片吗？（未保存的修改会丢失）'
      : '确定替换为新图片吗？';
    if (!confirm(msg)) return;
  }
  load(file);
}
let internalDrag = false;
addEventListener('dragstart', e => {
  internalDrag = true;
  e.preventDefault();
}, true);
['dragend', 'pointerup', 'pointercancel', 'blur'].forEach(t => addEventListener(t, () => { internalDrag = false; }, true));
['dragover', 'dragenter'].forEach(t => $('drop').addEventListener(t, e => {
  if (internalDrag || !e.dataTransfer?.types?.includes('Files')) return;
  e.preventDefault();
  $('drop').classList.add('on');
}));
['dragleave', 'drop'].forEach(t => $('drop').addEventListener(t, e => { $('drop').classList.remove('on'); }));
$('drop').addEventListener('drop', e => {
  e.preventDefault();
  if (internalDrag) { internalDrag = false; return; }
  loadDroppedOrPasted(e.dataTransfer?.files?.[0]);
});
// 进入工作台后也可拖拽外部图片替换，但屏蔽页面内部拖拽并二次确认，防止误把地砖小图标拖进去覆盖修图
addEventListener('dragover', e => { if (!internalDrag && e.dataTransfer?.types?.includes('Files')) e.preventDefault(); });
addEventListener('drop', e => {
  if (e.target.closest('#drop')) return;
  if (internalDrag) { internalDrag = false; e.preventDefault(); return; }
  const f = e.dataTransfer?.files?.[0];
  if (f) { e.preventDefault(); loadDroppedOrPasted(f); }
});
addEventListener('paste', e => { const f = [...(e.clipboardData?.files || [])][0]; if (f) loadDroppedOrPasted(f); });
const loadSample = () => {
  if (!SAMPLE_URI.startsWith('data:image/')) return;
  if (S.img && hasUnsavedEdits() && !confirm('当前画布有手动修图内容，确定切换为示例图吗？（未保存的修改会丢失）')) return;
  loadImageUrl(SAMPLE_URI, false);
};
$('trySample').onclick = $('trySampleEmpty').onclick = loadSample;
if ($('hdrLoadProj')) $('hdrLoadProj').onclick = () => $('projFile').click();
if ($('loadProjEmpty')) $('loadProjEmpty').onclick = () => $('projFile').click();
if ($('autoTune')) {
  $('autoTune').checked = lsGet('pt_autoTune') !== '0';
  $('autoTune').onchange = () => lsSet('pt_autoTune', $('autoTune').checked ? null : '0');
}
const retune = kind => { if (S.img) { applyAutoTune(kind, true); run(); } };
$('reTune').onclick = () => { S.tuneBefore = readTune(); retune(); };
$('autoKinds').onclick = e => { const k = e.target.dataset.kind; if (k) retune(k); };
$('autoUndo').onclick = undoAutoTune;
$('autoBarClose').onclick = () => showAutoBar('');

// 底部「更多保存 / 工程」弹出菜单
function closeExportMenu() {
  if (!$('moreExportMenu')) return;
  $('moreExportMenu').hidden = true;
  $('moreExportBtn').setAttribute('aria-expanded', 'false');
}
if ($('moreExportBtn')) {
  $('moreExportBtn').onclick = e => {
    e.stopPropagation();
    const open = $('moreExportMenu').hidden;
    $('moreExportMenu').hidden = !open;
    $('moreExportBtn').setAttribute('aria-expanded', String(open));
  };
  $('moreExportMenu').onclick = e => { if (e.target.closest('button')) closeExportMenu(); };
  addEventListener('click', e => { if (!e.target.closest('.menu-wrap')) closeExportMenu(); });
}

// 移动端下滚调参数时显示「↑ 看效果图」快捷返回按钮
function syncMobTop() {
  const b = $('mobTop');
  if (!b) return;
  if (window.innerWidth > 860 || !S.img) { b.hidden = true; return; }
  const target = (S.view === 'plan' && S.planMode === 'focus') ? $('focusStage') : $('stage');
  const rect = target.getBoundingClientRect();
  b.hidden = rect.bottom > 60;
}
addEventListener('scroll', syncMobTop, { passive: true });
addEventListener('resize', syncMobTop, { passive: true });
$('mobTop').onclick = () => $('viewBox').scrollIntoView({ behavior: 'smooth', block: 'start' });

// ---- 尺寸与画面微调 ----
const cropBox = () => S.crop || (S.img ? { x: 0, y: 0, w: S.img.naturalWidth, h: S.img.naturalHeight } : null);
const effRatio = () => {
  const c = cropBox(); if (!c) return 1;
  return S.rot % 180 ? c.w / c.h : c.h / c.w;
};
function sizeFromRatio(which) {
  const c = cropBox(); if (!c) return false;
  const r = effRatio(), wEl = $('w'), hEl = $('h');
  const raw = (which === 'w' ? wEl.value : hEl.value).trim();
  if (!raw) return false;
  let val = Number(raw);
  if (!Number.isFinite(val) || val < 1) return false;
  val = Math.min(MAX_DIM, Math.round(val));
  if (which === 'w') {
    let wv = val, hv = Math.max(1, Math.round(wv * r));
    if (hv > MAX_DIM) { hv = MAX_DIM; wv = Math.max(1, Math.min(MAX_DIM, Math.round(MAX_DIM / r))); }
    if (wv !== Number(raw)) wEl.value = wv;
    hEl.value = hv;
  } else {
    let hv = val, wv = Math.max(1, Math.round(hv / r));
    if (wv > MAX_DIM) { wv = MAX_DIM; hv = Math.max(1, Math.min(MAX_DIM, Math.round(MAX_DIM * r))); }
    if (hv !== Number(raw)) hEl.value = hv;
    wEl.value = wv;
  }
  return true;
}
let t0;
const later = f => { clearTimeout(t0); t0 = setTimeout(f, 120); };
$('w').oninput = () => { if (sizeFromRatio('w')) later(run); };
$('h').oninput = () => { if (sizeFromRatio('h')) later(run); };
$('w').onchange = () => { if (!$('w').value.trim() || +$('w').value < 1) { $('w').value = S.pix ? S.pix.W : 48; sizeFromRatio('w'); } };
$('h').onchange = () => { if (!$('h').value.trim() || +$('h').value < 1) { $('h').value = S.pix ? S.pix.H : 48; sizeFromRatio('h'); } };
$('sizePresets').onclick = e => {
  const b = e.target.closest('button[data-sz]'); if (!b) return;
  const sz = +b.dataset.sz, r = effRatio();
  if (r <= 1) { $('w').value = sz; sizeFromRatio('w'); }
  else { $('h').value = sz; sizeFromRatio('h'); }
  // 选「迷你 28」时若颜色数过高，自动收紧到 8 色防画面碎成马赛克
  if (sz <= 32 && +$('k').value > 8) { $('k').value = 8; $('kv').textContent = '8'; }
  run();
};
$('k').oninput = () => { $('kv').textContent = $('k').value; later(run); };
$('bg').onchange = () => { syncBgTolUI(); run(); };
['dither', 'grass', 'gamut', 'sepTone', 'lineart', 'clean', 'clear', 'lineClean', 'outline', 'smallOpt'].forEach(id => { if ($(id)) $(id).onchange = run; });
$('lineSens').oninput = () => { $('lineSensV').textContent = $('lineSens').value; later(run); };
function syncLineUI() {
  const isField = S.lineStyle === 'field';
  [...$('modeTabs').children].forEach(el => el.classList.toggle('on', el.dataset.m === S.mode));
  $('colorOpts').hidden = S.mode !== 'color';
  $('lineOpts').hidden = S.mode !== 'line';
  [...$('lineStyleBtns').children].forEach(el => el.classList.toggle('on', el.dataset.lstyle === S.lineStyle));
  [...$('lineSrcBtns').children].forEach(el => el.classList.toggle('on', el.dataset.ls === S.lineSrc));
  [...$('lineThickBtns').children].forEach(el => el.classList.toggle('on', +el.dataset.lt === S.lineThick));
  [...$('fieldCornerBtns').children].forEach(el => el.classList.toggle('on', el.dataset.fc === S.fieldCorner));
  [...$('fieldBaseBtns').children].forEach(el => el.classList.toggle('on', el.dataset.fb === S.fieldBase));
  $('roadThickRow').hidden = isField;
  $('fieldCornerRow').hidden = !isField;
  $('fieldBaseRow').hidden = !isField;
  $('lineTileWrap').hidden = isField;
  $('lineFillWrap').hidden = isField && S.fieldBase === 'color';
  $('lineStyleHint').textContent = isField
    ? '用绿茵白线印花自动拼直线/圆弧，可叠在任意底砖上'
    : '1 种路面勾出单格线稿，省材料';
  $('lineFillHint').textContent = isField
    ? (S.fieldBase === 'color'
      ? '底下铺彩色地砖，上方叠绿茵白线勾边'
      : '白线叠铺在底砖上方，换底砖即换背景色')
    : '底色默认留空；换浅色砖即双色漫画风';
  const lp = PAL.find(p => p.id === S.lineTile) || PAL.find(p => p.kind === 'road');
  const floorId = isField ? S.fieldFloor : S.lineFill;
  const fp = PAL.find(p => p.id === floorId) || PAL.find(p => p.kind === 'grass');
  if (lp) S.lineTile = lp.id;
  if (fp) { if (isField) S.fieldFloor = fp.id; else S.lineFill = fp.id; }
  const openL = !$('lineTileGrid').hidden, openF = !$('lineFillGrid').hidden;
  $('lineTileBtn').innerHTML = `<img src="${lp.tex}" alt=""><span>线条路面：</span><strong>${lp.name}</strong><em>${openL ? '收起 ▲' : '更换 ▾'}</em>`;
  $('lineFillBtn').innerHTML = `<img src="${fp.tex}" alt=""><span>${isField ? '底板路面：' : '主体底色：'}</span><strong>${fp.name}</strong><em>${openF ? '收起 ▲' : '更换 ▾'}</em>`;
  $('lineTileBtn').setAttribute('aria-expanded', String(openL));
  $('lineFillBtn').setAttribute('aria-expanded', String(openF));
  const rank = p => p.kind === 'grass' ? 0 : p.kind === 'custom' ? 1 : p.kind === 'road' ? (p.gacha ? 3 : 2) : p.kind === 'flower' ? 4 : 5;
  const visible = PAL.filter(p => p.kind === 'grass' || p.kind === 'custom' || (S.matMode === 'flower' ? p.kind === 'flower' : (S.matMode === 'road' ? (p.kind === 'road' || p.kind === 'print') : true)));
  const ordered = visible.slice().sort((a, b) => rank(a) - rank(b));
  $('lineTileGrid').innerHTML = ordered.filter(p => p.kind !== 'grass').map(p => `<button type="button" data-pid="${p.id}" class="${p.id === S.lineTile ? 'on' : ''}" title="${p.name}" aria-label="${p.name}"><img src="${p.tex}" alt=""></button>`).join('');
  $('lineFillGrid').innerHTML = ordered.map(p => `<button type="button" data-pid="${p.id}" class="${p.id === floorId ? 'on' : ''}" title="${p.name}" aria-label="${p.name}"><img src="${p.tex}" alt=""></button>`).join('');
}
$('modeTabs').onclick = e => {
  const b = e.target.closest('button[data-m]'); if (!b || b.dataset.m === S.mode) return;
  S.mode = b.dataset.m; syncLineUI(); run();
};
$('lineStyleBtns').onclick = e => {
  const b = e.target.closest('button[data-lstyle]'); if (!b || b.dataset.lstyle === S.lineStyle) return;
  S.lineStyle = b.dataset.lstyle; $('lineTileGrid').hidden = $('lineFillGrid').hidden = true; syncLineUI(); run();
};
$('fieldCornerBtns').onclick = e => {
  const b = e.target.closest('button[data-fc]'); if (!b || b.dataset.fc === S.fieldCorner) return;
  S.fieldCorner = b.dataset.fc; syncLineUI(); run();
};
$('fieldBaseBtns').onclick = e => {
  const b = e.target.closest('button[data-fb]'); if (!b || b.dataset.fb === S.fieldBase) return;
  S.fieldBase = b.dataset.fb; $('lineFillGrid').hidden = true; syncLineUI(); run();
};
$('lineSrcBtns').onclick = e => {
  const b = e.target.closest('button[data-ls]'); if (!b || b.dataset.ls === S.lineSrc) return;
  S.lineSrc = b.dataset.ls; syncLineUI(); run();
};
$('lineThickBtns').onclick = e => {
  const b = e.target.closest('button[data-lt]'); if (!b || +b.dataset.lt === S.lineThick) return;
  S.lineThick = +b.dataset.lt; syncLineUI(); run();
};
$('lineTileBtn').onclick = () => {
  const show = $('lineTileGrid').hidden;
  $('lineTileGrid').hidden = !show; $('lineFillGrid').hidden = true; syncLineUI();
};
$('lineFillBtn').onclick = () => {
  const show = $('lineFillGrid').hidden;
  $('lineFillGrid').hidden = !show; $('lineTileGrid').hidden = true; syncLineUI();
};
$('lineTileGrid').onclick = e => {
  const b = e.target.closest('button[data-pid]'); if (!b) return;
  S.lineTile = b.dataset.pid; $('lineTileGrid').hidden = true; syncLineUI(); run();
};
$('lineFillGrid').onclick = e => {
  const b = e.target.closest('button[data-pid]'); if (!b) return;
  if (S.lineStyle === 'field') S.fieldFloor = b.dataset.pid;
  else S.lineFill = b.dataset.pid;
  $('lineFillGrid').hidden = true; syncLineUI(); run();
};
syncLineUI();
$('grid').onchange = () => S.img && draw();
$('mini').onchange = () => S.img && drawMinimap();
$('cropSubject').onclick = () => {
  if (!S.img) return;
  const box = detectSubjectCrop(S.img, true);
  if (box) { S.crop = box; $('cropHint').textContent = '已紧贴主体裁剪；点「不裁剪」可恢复整图。'; sizeFromRatio('w'); run(); }
  else $('cropHint').textContent = '主体已经基本占满画面，无需再裁。';
};
$('resetCrop').onclick = () => { S.crop = null; $('cropHint').textContent = '已恢复使用整张图；在「原图」里拖一个框可手动裁剪。'; sizeFromRatio('w'); run(); };

// 画面微调（亮度 / 对比度 / 饱和度 / 翻转 / 旋转）
['bri', 'con', 'sat'].forEach(id => {
  $(id).oninput = () => { $(id + 'v').textContent = $(id).value; later(run); };
});
$('flipX').onclick = () => {
  S.flipX = !S.flipX;
  $('flipX').classList.toggle('on', S.flipX);
  run();
};
$('rot90').onclick = () => {
  S.rot = (S.rot + 90) % 360;
  $('rot90').textContent = S.rot ? `旋转 ${S.rot}°` : '旋转 90°';
  sizeFromRatio('w');
  run();
};
$('resetAdj').onclick = () => { resetAdjState(); sizeFromRatio('w'); run(); };

// ---- 第一步：缩成像素图 ----
function drawTransformedSource(g, c, tw, th) {
  g.save();
  g.translate(tw / 2, th / 2);
  if (S.flipX) g.scale(-1, 1);
  if (S.rot) g.rotate(S.rot * Math.PI / 180);
  const dw = S.rot % 180 ? th : tw, dh = S.rot % 180 ? tw : th;
  g.drawImage(S.img, c.x, c.y, c.w, c.h, -dw / 2, -dh / 2, dw, dh);
  g.restore();
}
function applyToneAdjust(d, bri, con, sat) {
  if (!bri && !con && !sat) return;
  const bo = bri * 1.6, cf = (100 + con) / 100, sf = (100 + sat) / 100;
  const clamp255 = v => v < 0 ? 0 : v > 255 ? 255 : v;
  for (let i = 0; i < d.length; i += 4) {
    if (d[i + 3] === 0) continue;
    let r = (d[i] - 128) * cf + 128 + bo;
    let g = (d[i + 1] - 128) * cf + 128 + bo;
    let b = (d[i + 2] - 128) * cf + 128 + bo;
    if (sat) {
      const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      r = y + (r - y) * sf;
      g = y + (g - y) * sf;
      b = y + (b - y) * sf;
    }
    d[i] = clamp255(r); d[i + 1] = clamp255(g); d[i + 2] = clamp255(b);
  }
}
// 子像素级外围背景检测：在每格求平均前先把外围背景与 1-2px 抗锯齿毛边隔离开，避免亮绿/亮蓝底串色成外圈杂点
function detectSubBg(d, SW, SH, tol) {
  const edge = [];
  for (let x = 0; x < SW; x++) { edge.push(x); if (SH > 1) edge.push((SH - 1) * SW + x); }
  for (let y = 1; y < SH - 1; y++) { edge.push(y * SW); if (SW > 1) edge.push(y * SW + SW - 1); }
  let best = null;
  for (const shift of [0, 8]) {
    const cnt = new Map();
    for (const idx of edge) {
      const p = idx * 4; if (d[p + 3] < 128) continue;
      const k = `${Math.min(255, d[p] + shift) >> 4},${Math.min(255, d[p + 1] + shift) >> 4},${Math.min(255, d[p + 2] + shift) >> 4}`;
      let bk = cnt.get(k); if (!bk) { bk = [0, 0, 0, 0]; cnt.set(k, bk); }
      bk[0] += d[p]; bk[1] += d[p + 1]; bk[2] += d[p + 2]; bk[3]++;
    }
    for (const bk of cnt.values()) if (!best || bk[3] > best[3]) best = bk;
  }
  if (!best || best[3] <= edge.length * 0.35) return null;
  const mr = best[0] / best[3], mg = best[1] / best[3], mb = best[2] / best[3];
  const ref = lab([mr, mg, mb]);
  const T2 = Math.max(tol + 4, 16) ** 2;
  const fastR2 = Math.min(40, tol * 2 + 8) ** 2;
  const isBg = idx => {
    const p = idx * 4;
    if (d[p + 3] < 128) return true;
    const dr = d[p] - mr, dg = d[p + 1] - mg, db = d[p + 2] - mb;
    const r2 = dr * dr + dg * dg + db * db;
    if (r2 < fastR2) return true;
    if (r2 > 22500) return false;
    return d2(labI(d[p], d[p + 1], d[p + 2]), ref) < T2;
  };
  const N = SW * SH, subBg = new Uint8Array(N), q = new Int32Array(N);
  let head = 0, tail = 0;
  for (const idx of edge) if (!subBg[idx] && isBg(idx)) { subBg[idx] = 1; q[tail++] = idx; }
  while (head < tail) {
    const i = q[head++], x = i % SW, y = (i / SW) | 0;
    if (x > 0) { const j = i - 1; if (!subBg[j] && isBg(j)) { subBg[j] = 1; q[tail++] = j; } }
    if (x + 1 < SW) { const j = i + 1; if (!subBg[j] && isBg(j)) { subBg[j] = 1; q[tail++] = j; } }
    if (y > 0) { const j = i - SW; if (!subBg[j] && isBg(j)) { subBg[j] = 1; q[tail++] = j; } }
    if (y + 1 < SH) { const j = i + SW; if (!subBg[j] && isBg(j)) { subBg[j] = 1; q[tail++] = j; } }
  }
  // 标记紧贴背景的 1~2px 抗锯齿过渡圈（2 / 3），求前景均值时优先跳过它们
  for (let ring = 1; ring <= 2; ring++) {
    for (let y = 0; y < SH; y++) {
      const row = y * SW;
      for (let x = 0; x < SW; x++) {
        const i = row + x; if (subBg[i]) continue;
        if ((x > 0 && subBg[i - 1] === ring) || (x + 1 < SW && subBg[i + 1] === ring) ||
            (y > 0 && subBg[i - SW] === ring) || (y + 1 < SH && subBg[i + SW] === ring)) {
          subBg[i] = ring + 1;
        }
      }
    }
  }
  return subBg;
}

const isSmallGrid = (W, H) => ($('smallOpt') ? $('smallOpt').checked : true) && (Math.min(W, H) <= 36 || W * H <= 1400);

// 小图清晰预处理：2 遍快速保边双边滤波（抹平碎纹与杂乱渐变，锁死五官与主轮廓）+ 轻微提对比/饱和
function edgePreserveSmooth(d, SW, SH, subBg) {
  const N = SW * SH;
  const tmp = new Uint8ClampedArray(d.length);
  const rad = 2, invSig = 1 / 1450;
  for (let pass = 0; pass < 2; pass++) {
    // 水平保边平滑
    for (let y = 0; y < SH; y++) {
      const row = y * SW;
      for (let x = 0; x < SW; x++) {
        const i = row + x, p = i * 4;
        if (d[p + 3] < 128 || (subBg && subBg[i] === 1)) {
          tmp[p] = d[p]; tmp[p + 1] = d[p + 1]; tmp[p + 2] = d[p + 2]; tmp[p + 3] = d[p + 3];
          continue;
        }
        const r0 = d[p], g0 = d[p + 1], b0 = d[p + 2];
        let sr = r0, sg = g0, sb = b0, sw = 1;
        const x0 = Math.max(0, x - rad), x1 = Math.min(SW - 1, x + rad);
        for (let nx = x0; nx <= x1; nx++) {
          if (nx === x) continue;
          const j = row + nx, q = j * 4;
          if (d[q + 3] < 128 || (subBg && subBg[j] === 1)) continue;
          const dr = d[q] - r0, dg = d[q + 1] - g0, db = d[q + 2] - b0;
          const w = 1 / (1 + (dr * dr + dg * dg + db * db) * invSig);
          sr += d[q] * w; sg += d[q + 1] * w; sb += d[q + 2] * w; sw += w;
        }
        tmp[p] = sr / sw; tmp[p + 1] = sg / sw; tmp[p + 2] = sb / sw; tmp[p + 3] = d[p + 3];
      }
    }
    // 垂直保边平滑
    for (let y = 0; y < SH; y++) {
      const y0 = Math.max(0, y - rad), y1 = Math.min(SH - 1, y + rad);
      for (let x = 0; x < SW; x++) {
        const i = y * SW + x, p = i * 4;
        if (tmp[p + 3] < 128 || (subBg && subBg[i] === 1)) {
          d[p] = tmp[p]; d[p + 1] = tmp[p + 1]; d[p + 2] = tmp[p + 2]; d[p + 3] = tmp[p + 3];
          continue;
        }
        const r0 = tmp[p], g0 = tmp[p + 1], b0 = tmp[p + 2];
        let sr = r0, sg = g0, sb = b0, sw = 1;
        for (let ny = y0; ny <= y1; ny++) {
          if (ny === y) continue;
          const j = ny * SW + x, q = j * 4;
          if (tmp[q + 3] < 128 || (subBg && subBg[j] === 1)) continue;
          const dr = tmp[q] - r0, dg = tmp[q + 1] - g0, db = tmp[q + 2] - b0;
          const w = 1 / (1 + (dr * dr + dg * dg + db * db) * invSig);
          sr += tmp[q] * w; sg += tmp[q + 1] * w; sb += tmp[q + 2] * w; sw += w;
        }
        d[p] = sr / sw; d[p + 1] = sg / sw; d[p + 2] = sb / sw; d[p + 3] = tmp[p + 3];
      }
    }
  }
  // 轻微拉高前景对比度与饱和度，让小图色块边界更果断
  const clamp255 = v => v < 0 ? 0 : v > 255 ? 255 : v;
  for (let i = 0; i < N; i++) {
    const p = i * 4;
    if (d[p + 3] < 128 || (subBg && subBg[i] === 1)) continue;
    let r = (d[p] - 128) * 1.10 + 128;
    let g = (d[p + 1] - 128) * 1.10 + 128;
    let b = (d[p + 2] - 128) * 1.10 + 128;
    const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    r = lum + (r - lum) * 1.12;
    g = lum + (g - lum) * 1.12;
    b = lum + (b - lum) * 1.12;
    d[p] = clamp255(r); d[p + 1] = clamp255(g); d[p + 2] = clamp255(b);
  }
}

function basePix(W, H) {
  const c = cropBox(), det = +$('det').value / 100;
  const bri = +$('bri').value, con = +$('con').value, sat = +$('sat').value;
  const useBg = $('bg').checked, tol = useBg ? +$('tol').value : 0, lineart = $('lineart').checked;
  const smallMode = isSmallGrid(W, H);
  const key = [W, H, S.imgId, JSON.stringify(S.crop), det, bri, con, sat, S.flipX, S.rot, useBg, tol, lineart, smallMode].join('|');
  if (S.baseKey === key) return S.base;
  const k = Math.max(4, Math.min(10, Math.floor(Math.sqrt(1.6e6 / (W * H))))), SW = W * k, SH = H * k;
  const cv = document.createElement('canvas'); cv.width = SW; cv.height = SH;
  const g = cv.getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high';
  drawTransformedSource(g, c, SW, SH);
  const imgData = g.getImageData(0, 0, SW, SH), d = imgData.data;
  applyToneAdjust(d, bri, con, sat);
  const subBg = useBg ? detectSubBg(d, SW, SH, tol) : null;
  if (smallMode) edgePreserveSmooth(d, SW, SH, subBg);
  const N = W * H, mean = new Array(N), al = new Float32Array(N), cellBg = new Uint8Array(N), kk = k * k;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    let r = 0, gg = 0, b = 0, a = 0;
    let fr = 0, fg = 0, fb = 0, fn = 0, pr = 0, pg = 0, pb = 0, pn = 0, br = 0, bgc = 0, bb = 0, bn = 0;
    for (let v = 0; v < k; v++) {
      let sIdx = (y * k + v) * SW + x * k, idx = sIdx * 4;
      for (let u = 0; u < k; u++, sIdx++, idx += 4) {
        const A = d[idx + 3]; r += d[idx] * A; gg += d[idx + 1] * A; b += d[idx + 2] * A; a += A;
        if (subBg && A >= 128) {
          const sb = subBg[sIdx];
          if (sb === 1) { br += d[idx]; bgc += d[idx + 1]; bb += d[idx + 2]; bn++; }
          else {
            fr += d[idx]; fg += d[idx + 1]; fb += d[idx + 2]; fn++;
            if (sb === 0) { pr += d[idx]; pg += d[idx + 1]; pb += d[idx + 2]; pn++; }
          }
        }
      }
    }
    const i = y * W + x;
    al[i] = a / kk;
    if (subBg && bn > 0) {
      if (fn < kk * 0.42) {
        // 背景占比过半：取背景色，交由 pixelate 干净去背（同时保留恢复笔颜色）
        mean[i] = [br / bn, bgc / bn, bb / bn]; cellBg[i] = 1;
      } else if (pn >= 3) {
        mean[i] = [pr / pn, pg / pn, pb / pn];
      } else {
        mean[i] = [fr / fn, fg / fn, fb / fn];
      }
    } else {
      mean[i] = a > 0 ? [r / a, gg / a, b / a] : [0, 0, 0];
    }
  }
  const ml = mean.map(lab), px = new Array(N);
  const nbAvg = (arr, x, y, out) => {
    let s0 = 0, s1 = 0, s2 = 0, n = 0;
    for (let dy = -1; dy <= 1; dy++) {
      const Y = y + dy; if (Y < 0 || Y >= H) continue;
      for (let dx = -1; dx <= 1; dx++) {
        if (!dx && !dy) continue;
        const X = x + dx; if (X < 0 || X >= W) continue;
        const j = Y * W + X; if (!al[j] || cellBg[j]) continue;
        const l = arr[j]; s0 += l[0]; s1 += l[1]; s2 += l[2]; n++;
      }
    }
    if (!n) return false;
    out[0] = s0 / n; out[1] = s1 / n; out[2] = s2 / n;
    return true;
  };
  const fmin = 0.45 - 0.33 * det;
  const subL = new Float32Array(kk), subA = new Float32Array(kk), subB = new Float32Array(kk);
  const subQ = new Int32Array(kk), grp = new Uint8Array(kk), bgBuf = [0, 0, 0];
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x;
    if (!al[i]) { px[i] = { rgb: [0, 0, 0], a: 0 }; continue; }
    let rgb = mean[i];
    if (det > 0 && !cellBg[i]) {
      const bg = nbAvg(ml, x, y, bgBuf) ? bgBuf : ml[i];
      let sn = 0;
      const collect = skipFringe => {
        sn = 0;
        for (let v = 0; v < k; v++) {
          let sIdx = (y * k + v) * SW + x * k, q = sIdx * 4;
          for (let u = 0; u < k; u++, sIdx++, q += 4) {
            if (d[q + 3] < 128) continue;
            if (subBg) {
              const sb = subBg[sIdx];
              if (sb === 1 || (skipFringe && sb > 1)) continue;
            }
            const l = labI(d[q], d[q + 1], d[q + 2]);
            subL[sn] = l[0]; subA[sn] = l[1]; subB[sn] = l[2]; subQ[sn] = q; sn++;
          }
        }
      };
      collect(true);
      if (subBg && sn <= 3) collect(false);
      if (sn > 3) {
        const m0 = ml[i][0], m1 = ml[i][1], m2 = ml[i][2];
        let aIdx = 0, maxD = -1;
        for (let s = 0; s < sn; s++) {
          const dl = subL[s] - m0, da = subA[s] - m1, db = subB[s] - m2, dd = dl * dl + da * da + db * db;
          if (dd > maxD) { maxD = dd; aIdx = s; }
        }
        let AL = subL[aIdx], AA = subA[aIdx], AB = subB[aIdx];
        let bIdx = 0; maxD = -1;
        for (let s = 0; s < sn; s++) {
          const dl = subL[s] - AL, da = subA[s] - AA, db = subB[s] - AB, dd = dl * dl + da * da + db * db;
          if (dd > maxD) { maxD = dd; bIdx = s; }
        }
        let BL = subL[bIdx], BA = subA[bIdx], BB = subB[bIdx];
        let ca = 0, cb = 0;
        for (let it = 0; it < 4; it++) {
          let saL = 0, saA = 0, saB = 0, sbL = 0, sbA = 0, sbB = 0;
          ca = 0; cb = 0;
          for (let s = 0; s < sn; s++) {
            const dAL = subL[s] - AL, dAA = subA[s] - AA, dAB = subB[s] - AB;
            const dBL = subL[s] - BL, dBA = subA[s] - BA, dBB = subB[s] - BB;
            if (dAL * dAL + dAA * dAA + dAB * dAB <= dBL * dBL + dBA * dBA + dBB * dBB) {
              grp[s] = 0; saL += subL[s]; saA += subA[s]; saB += subB[s]; ca++;
            } else {
              grp[s] = 1; sbL += subL[s]; sbA += subA[s]; sbB += subB[s]; cb++;
            }
          }
          if (ca) { AL = saL / ca; AA = saA / ca; AB = saB / ca; }
          if (cb) { BL = sbL / cb; BA = sbA / cb; BB = sbB / cb; }
        }
        const abL = AL - BL, abA = AA - BA, abB = AB - BB;
        if (abL * abL + abA * abA + abB * abB > 225) {
          const scA = Math.hypot(AL - bg[0], AA - bg[1], AB - bg[2]) + 0.42 * Math.max(0, bg[0] - AL);
          const scB = Math.hypot(BL - bg[0], BA - bg[1], BB - bg[2]) + 0.42 * Math.max(0, bg[0] - BL);
          const pickG = scA >= scB ? 0 : 1, pickCnt = pickG === 0 ? ca : cb;
          const pickL = pickG === 0 ? AL : BL, pickA = pickG === 0 ? AA : BA, pickB = pickG === 0 ? AB : BB;
          // 细线稿增强与小图五官保护：亮底上的极细黑线或高反差特征（如眼睛）哪怕面积小也保住
          let effFmin = (lineart && (bg[0] - pickL) > 30) ? Math.min(fmin, 0.08) : fmin;
          if (smallMode && (Math.abs(bg[0] - pickL) > 26 || Math.hypot(pickA - bg[1], pickB - bg[2]) > 32)) {
            effFmin = Math.min(effFmin, 0.12);
          }
          if (pickCnt / sn >= effFmin && pickCnt > 0) {
            let sr = 0, sg = 0, sb = 0;
            for (let s = 0; s < sn; s++) if (grp[s] === pickG) { const q = subQ[s]; sr += d[q]; sg += d[q + 1]; sb += d[q + 2]; }
            rgb = [sr / pickCnt, sg / pickCnt, sb / pickCnt];
          }
        }
      }
    }
    px[i] = { rgb, a: al[i] };
  }
  const pl = px.map(p => lab(p.rgb)), sal = new Float32Array(N);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x;
    sal[i] = (al[i] && !cellBg[i] && nbAvg(pl, x, y, bgBuf)) ? Math.sqrt(d2(pl[i], bgBuf)) : 0;
  }
  S.baseKey = key; S.base = { px, sal, pl };
  return S.base;
}

function saveEditCache() {
  if (!S.maskKey || !S.mask || !S.over) return;
  S.editCache.delete(S.maskKey);
  S.editCache.set(S.maskKey, { mask: S.mask, over: S.over, hist: S.hist, redo: S.redo });
  if (S.editCache.size > 6) S.editCache.delete(S.editCache.keys().next().value);
}

function pixelate() {
  const W = Math.max(1, Math.min(MAX_DIM, +$('w').value | 0)), H = Math.max(1, Math.min(MAX_DIM, +$('h').value | 0));
  const { px, sal, pl } = basePix(W, H);
  // 自动去背景：最多两轮（可同时去掉黑边 + 内层白底），角点不重复计数，双偏移分桶取真实均色
  const empty = new Uint8Array(W * H);
  px.forEach((p, i) => { if (p.a < 128) empty[i] = 1; });
  if ($('bg').checked) {
    const edge = [];
    for (let x = 0; x < W; x++) { edge.push(x); if (H > 1) edge.push((H - 1) * W + x); }
    for (let y = 1; y < H - 1; y++) { edge.push(y * W); if (W > 1) edge.push(y * W + W - 1); }
    const T2 = (+$('tol').value) ** 2;
    for (let pass = 0; pass < 2; pass++) {
      let bestBucket = null;
      for (const shift of [0, 8]) {
        const cnt = new Map();
        for (const i of edge) {
          if (empty[i]) continue;
          const [r, g, b] = px[i].rgb;
          const q = `${Math.min(255, r + shift) >> 4},${Math.min(255, g + shift) >> 4},${Math.min(255, b + shift) >> 4}`;
          let bk = cnt.get(q);
          if (!bk) { bk = [0, 0, 0, 0]; cnt.set(q, bk); }
          bk[0] += r; bk[1] += g; bk[2] += b; bk[3]++;
        }
        for (const bk of cnt.values()) if (!bestBucket || bk[3] > bestBucket[3]) bestBucket = bk;
      }
      const need = pass === 0 ? edge.length * 0.35 : edge.length * 0.25;
      if (!bestBucket || bestBucket[3] <= need) break;
      const ref = lab([bestBucket[0] / bestBucket[3], bestBucket[1] / bestBucket[3], bestBucket[2] / bestBucket[3]]);
      const seen = new Uint8Array(W * H), st = [];
      for (const i of edge) if (!empty[i] && d2(pl[i], ref) < T2) { seen[i] = 1; st.push(i); }
      let removed = 0;
      while (st.length) {
        const i = st.pop(); empty[i] = 1; removed++; const x = i % W, y = (i / W) | 0;
        for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= W || Y >= H) continue;
          const j = Y * W + X; if (seen[j] || empty[j]) continue;
          seen[j] = 1; if (d2(pl[j], ref) < T2) st.push(j);
        }
      }
      if (removed < W * H * 0.15) break;
    }
  }
  const key = [W, H, S.imgId, JSON.stringify(S.crop), S.flipX, S.rot].join('|');
  if (S.maskKey !== key) {
    saveEditCache();
    S.maskKey = key;
    const cached = S.editCache.get(key);
    if (cached) { S.mask = cached.mask; S.over = cached.over; S.hist = cached.hist; S.redo = cached.redo; }
    else { S.mask = new Uint8Array(W * H); S.over = new Int16Array(W * H).fill(-1); S.hist = []; S.redo = []; }
    updateUndoUI();
  }
  S.mask.forEach((m, i) => { if (m === 1) empty[i] = 1; else if (m === 2 && px[i].a > 0) empty[i] = 0; });
  return { W, H, px, empty, sal, pl };
}

// ---- 去背景与手动修改工具 ----
const TILE_TOOLS = new Set(['brush', 'pick', 'bucket', 'fill']);
const TOOL_TIP = {
  wand: '魔棒：点一下去掉颜色相近、连在一起的一片',
  erase: '橡皮擦：点或拖，擦掉格子（支持笔刷大小与左右对称）',
  restore: '恢复笔：把去掉的格子涂回来（支持笔刷大小与左右对称）',
  brush: '画笔：点或拖，换成选中路面（支持笔刷大小与左右对称）',
  pick: '吸管：点一个格子，拿它的路面当画笔',
  bucket: '区域填充：点一个格子，把连在一起的同种格子换成画笔',
  fill: '同类全换：点一个格子，把全图所有同种路面都换成画笔'
};
function syncEditContext() {
  const t = S.tool;
  if ($('editBrushOpts')) $('editBrushOpts').hidden = !['brush', 'erase', 'restore'].includes(t);
  if ($('editTolOpts')) $('editTolOpts').hidden = t !== 'wand';
  if ($('editPalOpts')) $('editPalOpts').hidden = !!t && !['brush', 'bucket', 'fill'].includes(t);
}
function updateStageClasses() {
  const inPlan = !!(S.img && S.view === 'plan');
  const inFocus = inPlan && S.planMode === 'focus';
  $('stage').hidden = inFocus;
  if ($('focusStage')) $('focusStage').hidden = !inFocus;
  $('stage').classList.toggle('paint', !!S.tool && (S.view === 'tile' || (S.view === 'pix' && !TILE_TOOLS.has(S.tool))));
  $('stage').classList.toggle('crop', S.view === 'orig');
  $('planBar').hidden = !inPlan;
  if ($('planFullBar')) $('planFullBar').hidden = inFocus;
  if ($('planFocusBar')) $('planFocusBar').hidden = !inFocus;
  if ($('planModeTabs')) {
    [...$('planModeTabs').children].forEach(b => b.classList.toggle('on', b.dataset.pm === S.planMode));
  }
  if ($('zoomBar')) {
    $('zoomBar').hidden = !S.img || S.view === 'orig';
    const hideTileCtrls = S.view === 'plan';
    if ($('gridWrap')) $('gridWrap').hidden = hideTileCtrls;
    if ($('miniWrap')) $('miniWrap').hidden = hideTileCtrls;
    if ($('gvWrap')) $('gvWrap').hidden = hideTileCtrls;
    if ($('cmp')) $('cmp').hidden = hideTileCtrls;
    if ($('gvBox')) $('gvBox').hidden = hideTileCtrls || !$('gameView').checked;
  }
}
function setTool(t) {
  S.tool = S.tool === t ? null : t;
  document.querySelectorAll('.tools button').forEach(b => b.classList.toggle('on', b.dataset.t === S.tool));
  syncEditContext();
  if (S.tool) {
    if (TILE_TOOLS.has(S.tool) && S.view !== 'tile') $('tabs').querySelector('[data-v=tile]').click();
    else if (!TILE_TOOLS.has(S.tool) && S.view !== 'pix' && S.view !== 'tile') $('tabs').querySelector('[data-v=pix]').click();
  }
  updateStageClasses();
  $('hov').textContent = S.tool ? TOOL_TIP[S.tool] : (S.hl ? hlTip() : '');
}
syncEditContext();
document.querySelectorAll('.tools').forEach(el => el.onclick = e => { const t = e.target.closest('button')?.dataset.t; if (t) setTool(t); });
$('brushSizes').onclick = e => {
  const b = e.target.closest('button[data-bs]'); if (!b) return;
  S.brushSize = +b.dataset.bs;
  [...$('brushSizes').children].forEach(el => el.classList.toggle('on', +el.dataset.bs === S.brushSize));
};
const syncTolValue = v => {
  $('tol').value = v; $('tolv').textContent = String(v);
  if ($('wandTol')) { $('wandTol').value = v; $('wandTolV').textContent = String(v); }
};
$('tol').oninput = () => { syncTolValue($('tol').value); later(run); };
if ($('wandTol')) $('wandTol').oninput = () => { syncTolValue($('wandTol').value); later(run); };
$('det').oninput = () => { $('detv').textContent = $('det').value; later(run); };

function updateUndoUI() {
  const noU = !S.hist.length, noR = !S.redo.length;
  $('undo').disabled = noU;
  $('redo').disabled = noR;
  if ($('clearEdits')) {
    const has = (S.mask && S.mask.some(Boolean)) || (S.over && S.over.some(v => v >= 0));
    $('clearEdits').disabled = !has;
  }
}
updateUndoUI();
const snap = () => {
  if (!S.mask || !S.over) return;
  S.hist.push({ m: S.mask.slice(), o: S.over.slice() });
  if (S.hist.length > 60) S.hist.shift();
  S.redo.length = 0;
  updateUndoUI();
};
const undo = () => {
  const h = S.hist.pop(); if (!h) return;
  S.redo.push({ m: S.mask.slice(), o: S.over.slice() });
  S.mask = h.m; S.over = h.o; updateUndoUI(); run(true);
};
const redo = () => {
  const h = S.redo.pop(); if (!h) return;
  S.hist.push({ m: S.mask.slice(), o: S.over.slice() });
  S.mask = h.m; S.over = h.o; updateUndoUI(); run(true);
};
$('undo').onclick = undo;
$('redo').onclick = redo;
if ($('clearEdits')) {
  $('clearEdits').onclick = () => {
    const hasM = S.mask && S.mask.some(Boolean), hasO = S.over && S.over.some(v => v >= 0);
    if (!hasM && !hasO) return;
    snap();
    if (S.mask) S.mask.fill(0);
    if (S.over) S.over.fill(-1);
    updateUndoUI();
    run(!hasM);
  };
}

// ---- 画布拖拽平移（空格 / 中键）& 键盘快捷键 ----
let spaceDown = false, panState = null;
addEventListener('keydown', e => {
  if (e.key === 'Escape') {
    closeExportMenu();
    if ($('modal').classList.contains('on')) { closeModal(); return; }
  }
  const tag = e.target.tagName, tp = e.target.type;
  const isTextInput = tag === 'TEXTAREA' || tag === 'SELECT' || (tag === 'INPUT' && !['checkbox', 'radio', 'range', 'button', 'submit', 'file'].includes(tp));
  if (isTextInput) return;
  if (S.view === 'plan' && S.pix && !e.ctrlKey && !e.metaKey) {
    if (S.planMode === 'focus') {
      if (e.key === 'ArrowDown' || e.key === 'ArrowRight') { e.preventDefault(); stepFocusRow(1); return; }
      if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') { e.preventDefault(); stepFocusRow(-1); return; }
      if ((e.key === 'Enter' || e.code === 'Space') && tag !== 'BUTTON') { e.preventDefault(); markFocusRowDoneAndNext(); return; }
    } else {
      if (e.key === 'ArrowDown') { e.preventDefault(); stepGuideRow(1); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); stepGuideRow(-1); return; }
    }
  }
  if (e.code === 'Space' && !e.repeat && tag !== 'BUTTON' && !e.target.classList.contains('drop')) {
    spaceDown = true; $('stage').classList.add('pan-ready'); e.preventDefault(); return;
  }
  if (!(e.ctrlKey || e.metaKey)) return;
  const k = e.key.toLowerCase();
  if (k === 'z' && !e.shiftKey) { e.preventDefault(); undo(); }
  else if (k === 'y' || (k === 'z' && e.shiftKey)) { e.preventDefault(); redo(); }
});
addEventListener('keyup', e => {
  if (e.code === 'Space') { spaceDown = false; $('stage').classList.remove('pan-ready'); }
});
$('stage').addEventListener('wheel', e => {
  if (!S.img || S.view === 'orig' || !e.ctrlKey) return;
  e.preventDefault();
  const zm = $('zm'), next = Math.max(1, Math.min(24, +zm.value + (e.deltaY < 0 ? 1 : -1)));
  if (next !== +zm.value) { zm.value = next; if ($('gameView').checked) { $('gameView').checked = false; syncGameView(); } draw(); }
}, { passive: false });

// ---- 画笔用的路面 ----
S.brush = PAL.findIndex(p => p.kind === 'road');
function drawBrush() {
  const rank = p => p.kind === 'grass' ? 0 : p.kind === 'custom' ? 1 : p.kind === 'road' ? (p.gacha ? 3 : 2) : p.kind === 'flower' ? 4 : 5;
  const list = PAL.map((p, i) => [p, i]).filter(([p]) => p.kind === 'grass' || p.kind === 'custom' || (S.matMode === 'flower' ? p.kind === 'flower' : (S.matMode === 'road' ? (p.kind === 'road' || p.kind === 'print') : true)));
  $('brush').innerHTML = list.sort((a, b) => rank(a[0]) - rank(b[0])).map(([p, i]) => `<button type="button" data-b="${i}" class="${i === S.brush ? 'on' : ''}" title="${palTip(p)}" aria-label="${p.name}"><img src="${p.tex}" alt=""></button>`).join('');
  const p = PAL[S.brush] || PAL[0]; $('cur').innerHTML = `<img src="${p.tex}" alt="">画笔：<strong>${p.name}</strong>`;
}
$('brush').onclick = e => { const b = e.target.closest('button'); if (!b) return; S.brush = +b.dataset.b; drawBrush(); if (!['brush', 'bucket', 'fill'].includes(S.tool)) setTool('brush'); else if (S.view !== 'tile') $('tabs').querySelector('[data-v=tile]').click(); };
drawBrush();

function cellAt(e) {
  const r = cv.getBoundingClientRect(), { W, H } = S.pix;
  const x = Math.floor((e.clientX - r.left) / r.width * W), y = Math.floor((e.clientY - r.top) / r.height * H);
  return x < 0 || y < 0 || x >= W || y >= H ? -1 : y * W + x;
}
function wand(i0) {
  const { W, H, empty, pl } = S.pix, T2 = (+$('tol').value) ** 2, ref = pl[i0], seen = new Uint8Array(W * H), st = [i0];
  seen[i0] = 1;
  while (st.length) {
    const i = st.pop(); S.mask[i] = 1; const x = i % W, y = (i / W) | 0;
    for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= W || Y >= H) continue;
      const j = Y * W + X; if (seen[j] || empty[j]) continue;
      seen[j] = 1; if (d2(pl[j], ref) < T2) st.push(j);
    }
  }
}
function bucket(i0) {
  const { W, H } = S.pix, t = S.res[i0], target = PAL[S.brush];
  if (t === target) return false;
  const seen = new Uint8Array(W * H), st = [i0];
  seen[i0] = 1;
  while (st.length) {
    const i = st.pop(); S.over[i] = S.brush; S.mask[i] = 0;
    const x = i % W, y = (i / W) | 0;
    for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= W || Y >= H) continue;
      const j = Y * W + X; if (seen[j] || S.res[j] !== t) continue;
      seen[j] = 1; st.push(j);
    }
  }
  return true;
}
function lineCells(i0, i1, W) {
  let x0 = i0 % W, y0 = (i0 / W) | 0, x1 = i1 % W, y1 = (i1 / W) | 0;
  const dx = Math.abs(x1 - x0), dy = Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx - dy; const out = [];
  while (true) {
    out.push(y0 * W + x0);
    if (x0 === x1 && y0 === y1) break;
    const e2 = err * 2;
    if (e2 > -dy) { err -= dy; x0 += sx; }
    if (e2 < dx) { err += dx; y0 += sy; }
  }
  return out;
}
function applySingleCell(idx) {
  if (S.tool === 'brush') { S.over[idx] = S.brush; S.mask[idx] = 0; }
  else { S.mask[idx] = S.tool === 'erase' ? 1 : 2; S.over[idx] = -1; }
}
function applyStrokeCell(i) {
  const { W, H } = S.pix, cx = i % W, cy = (i / W) | 0, sym = $('sym').checked;
  const d0 = S.brushSize === 3 ? -1 : 0, d1 = S.brushSize === 1 ? 0 : 1;
  for (let dy = d0; dy <= d1; dy++) {
    const y = cy + dy; if (y < 0 || y >= H) continue;
    for (let dx = d0; dx <= d1; dx++) {
      const x = cx + dx; if (x < 0 || x >= W) continue;
      applySingleCell(y * W + x);
      if (sym) applySingleCell(y * W + (W - 1 - x));
    }
  }
}
let painting = false;
function paint(i, prev) {
  if (i < 0) return;
  if (S.tool === 'wand') { if (S.pix.empty[i]) return; snap(); wand(i); }
  else if (S.tool === 'pick') { S.brush = PAL.indexOf(S.res[i]); drawBrush(); painting = false; setTool('brush'); return; }
  else if (S.tool === 'bucket') { if (S.res[i] === PAL[S.brush]) return; snap(); bucket(i); }
  else if (S.tool === 'fill') {
    const t = S.res[i]; if (t === PAL[S.brush]) return;
    snap(); S.res.forEach((p, j) => { if (p === t) { S.over[j] = S.brush; S.mask[j] = 0; } });
  } else {
    if (prev >= 0 && prev !== i) lineCells(prev, i, S.pix.W).forEach(applyStrokeCell);
    else applyStrokeCell(i);
  }
  updateUndoUI();
  run(true);
}

// ---- 第二步：换成游戏路面（色域适配 + CIEDE2000 + 增量贪心删色 + 去噪）----
const GRASS = PAL.find(p => p.kind === 'grass');
// 近看也清楚：颜色非常接近时轻微优先选素一点的路面，不误杀蓝/粉等独有色相
const BUSY_PEN = 3.5;
const tileDist = (l, p, pen) => {
  if (!pen || !p.busy) return de2000sq(l, p.lab);
  const d = Math.sqrt(de2000sq(l, p.lab)) + pen * p.busy;
  return d * d;
};
const nearestWithPen = (l, set, pen) => {
  let b = 0, bd = 1e18;
  for (let j = 0; j < set.length; j++) { const e = tileDist(l, set[j], pen); if (e < bd) { bd = e; b = j; } }
  return [b, bd];
};
const nearest = (l, set) => nearestWithPen(l, set, 0);
function mapLab(P, candPool) {
  const useGamut = $('gamut').checked, useSep = $('sepTone').checked;
  if (!useGamut && !useSep) return P.pl;
  const fgL = [];
  for (let i = 0; i < P.pl.length; i++) if (!P.empty[i]) fgL.push(P.pl[i][0]);
  if (fgL.length < 12) return P.pl;
  const roads = candPool.filter(p => p.kind !== 'grass');
  if (roads.length < 2) return P.pl;
  fgL.sort((a, b) => a - b);
  const nL = fgL.length, lo = fgL[Math.floor(nL * 0.02)], hi = fgL[Math.floor(nL * 0.98)];
  const span = hi - lo;
  if (span < 6) return P.pl;
  let tLo = 100, tHi = 0;
  for (const p of roads) { if (p.lab[0] < tLo) tLo = p.lab[0]; if (p.lab[0] > tHi) tHi = p.lab[0]; }
  const mLo = Math.max(0, tLo - 1), mHi = Math.min(100, tHi + 4), mSpan = mHi - mLo;
  const rankOf = v => {
    let a = 0, b = nL;
    while (a < b) { const m = (a + b) >> 1; if (fgL[m] < v) a = m + 1; else b = m; }
    const loI = a; b = nL;
    while (a < b) { const m = (a + b) >> 1; if (fgL[m] <= v) a = m + 1; else b = m; }
    return (loI + a - 1) * 0.5 / Math.max(1, nL - 1);
  };
  const out = new Array(P.pl.length);
  for (let i = 0; i < P.pl.length; i++) {
    const l = P.pl[i];
    if (P.empty[i]) { out[i] = l; continue; }
    const tLin = Math.max(0, Math.min(1, (l[0] - lo) / span));
    const rank = useSep ? rankOf(l[0]) : tLin;
    let Lm;
    if (useGamut) {
      // 近似色拉开：混入亮度分位排名，并温和提亮中间调（t^0.92），防止浅肤色/亮发被地砖色域压灰压黑
      const tMix = useSep ? (tLin * 0.65 + rank * 0.35) : tLin;
      const t = Math.pow(tMix, 0.92);
      Lm = l[0] * 0.25 + (mLo + t * mSpan) * 0.75;
    } else {
      Lm = l[0] * 0.72 + (lo + rank * span) * 0.28;
    }
    const C = Math.hypot(l[1], l[2]);
    let scC;
    if (useSep && C < 24) scC = 1.15;
    else scC = C <= 32 ? 1 : (0.82 + 0.18 * (32 / C));
    out[i] = [Lm, l[1] * scC, l[2] * scC];
  }
  return out;
}
// 「近看也清楚」：只合并几乎分不清的孪生近色，保留白发/灰影/浅肤色等必要层次
const CLEAR_SEP = 5;
function choosePool(P, L, pool) {
  const K = +$('k').value, clear = $('clear').checked, smallMode = isSmallGrid(P.W, P.H);
  const pen = clear ? (smallMode ? 5.0 : BUSY_PEN) : (smallMode ? 2.4 : 0);
  const sep = (a, b) => Math.sqrt(de2000sq(a.lab, b.lab));
  const tooClose = set => { for (let a = 0; a < set.length; a++) for (let b = a + 1; b < set.length; b++) if (sep(set[a], set[b]) < CLEAR_SEP) return true; return false; };
  if (pool.length <= K && !(clear && pool.length > 2 && tooClose(pool))) return pool;
  const det = +$('det').value / 100;
  let idx = [];
  P.px.forEach((p, i) => { if (!P.empty[i]) idx.push(i); });
  if (!idx.length) return pool.slice(0, K);
  if (idx.length > 6000) { const step = idx.length / 6000; idx = Array.from({ length: 6000 }, (_, j) => idx[Math.floor(j * step)]); }
  const N = idx.length, M = pool.length;
  const w = new Float32Array(N);
  for (let n = 0; n < N; n++) w[n] = 1 + 10 * det * Math.min(1, P.sal[idx[n]] / 30);
  const dist = new Float32Array(N * M);
  for (let n = 0; n < N; n++) {
    const ln = L[idx[n]], base = n * M;
    for (let j = 0; j < M; j++) dist[base + j] = tileDist(ln, pool[j], pen);
  }
  const alive = new Uint8Array(M).fill(1);
  const b1 = new Int16Array(N), b2 = new Int16Array(N);
  const d1 = new Float32Array(N), d2v = new Float32Array(N);
  const updatePix = n => {
    const base = n * M;
    let i1 = -1, v1 = 1e18, i2 = -1, v2 = 1e18;
    for (let j = 0; j < M; j++) {
      if (!alive[j]) continue;
      const v = dist[base + j];
      if (v < v1) { v2 = v1; i2 = i1; v1 = v; i1 = j; }
      else if (v < v2) { v2 = v; i2 = j; }
    }
    b1[n] = i1; d1[n] = v1; b2[n] = i2; d2v[n] = v2;
  };
  for (let n = 0; n < N; n++) updatePix(n);
  let aliveCount = M;
  const use = new Int32Array(M), delta = new Float64Array(M);
  const closestPair = () => {
    let pa = -1, pb = -1, pd = 1e9;
    for (let a = 0; a < M; a++) if (alive[a]) for (let b = a + 1; b < M; b++) if (alive[b]) { const d = sep(pool[a], pool[b]); if (d < pd) { pd = d; pa = a; pb = b; } }
    return [pa, pb, pd];
  };
  while (aliveCount > 1) {
    let pair = null;
    if (aliveCount <= K) {
      if (!clear || aliveCount <= 2) break;
      pair = closestPair();
      if (pair[2] >= CLEAR_SEP) break;
    }
    use.fill(0); delta.fill(0);
    for (let n = 0; n < N; n++) {
      const j = b1[n]; use[j]++; delta[j] += w[n] * (d2v[n] - d1[n]);
    }
    let best = -1, bestCost = 1e18;
    const cands = pair ? [pair[0], pair[1]] : [...Array(M).keys()];
    for (const j of cands) {
      if (!alive[j]) continue;
      if (use[j] === 0) { best = j; break; }
      if (delta[j] < bestCost) { bestCost = delta[j]; best = j; }
    }
    alive[best] = 0; aliveCount--;
    for (let n = 0; n < N; n++) if (b1[n] === best || b2[n] === best) updatePix(n);
  }
  return pool.filter((_, j) => alive[j]);
}
// ---- 线条画 / 线稿模式（局部深色线稿 + 彩色 Sobel 亚像素 NMS + 双阈值滞后 + 单格细化）----
function boxBlur2D(src, W, H, r, skip) {
  const N = W * H, tmp = new Float32Array(N), out = new Float32Array(N);
  // 水平滑动窗口
  for (let y = 0; y < H; y++) {
    const row = y * W;
    let sum = 0, cnt = 0;
    for (let x = 0; x <= Math.min(r, W - 1); x++) {
      const i = row + x;
      if (!skip || !skip[i]) { sum += src[i]; cnt++; }
    }
    for (let x = 0; x < W; x++) {
      tmp[row + x] = cnt > 0 ? sum / cnt : src[row + x];
      const addX = x + r + 1, remX = x - r;
      if (addX < W) { const i = row + addX; if (!skip || !skip[i]) { sum += src[i]; cnt++; } }
      if (remX >= 0) { const i = row + remX; if (!skip || !skip[i]) { sum -= src[i]; cnt--; } }
    }
  }
  // 垂直滑动窗口
  for (let x = 0; x < W; x++) {
    let sum = 0, cnt = 0;
    for (let y = 0; y <= Math.min(r, H - 1); y++) {
      const i = y * W + x;
      if (!skip || !skip[i]) { sum += tmp[i]; cnt++; }
    }
    for (let y = 0; y < H; y++) {
      out[y * W + x] = cnt > 0 ? sum / cnt : tmp[y * W + x];
      const addY = y + r + 1, remY = y - r;
      if (addY < H) { const i = addY * W + x; if (!skip || !skip[i]) { sum += tmp[i]; cnt++; } }
      if (remY >= 0) { const i = remY * W + x; if (!skip || !skip[i]) { sum -= tmp[i]; cnt--; } }
    }
  }
  return out;
}
function smooth3x3(src, W, H) {
  const N = W * H, tmp = new Float32Array(N), out = new Float32Array(N);
  for (let y = 0; y < H; y++) {
    const row = y * W;
    for (let x = 0; x < W; x++) {
      const xm = x > 0 ? x - 1 : 0, xp = x + 1 < W ? x + 1 : W - 1;
      tmp[row + x] = (src[row + xm] + 2 * src[row + x] + src[row + xp]) * 0.25;
    }
  }
  for (let y = 0; y < H; y++) {
    const ym = y > 0 ? (y - 1) * W : 0, y0 = y * W, yp = y + 1 < H ? (y + 1) * W : (H - 1) * W;
    for (let x = 0; x < W; x++) {
      out[y0 + x] = (tmp[ym + x] + 2 * tmp[y0 + x] + tmp[yp + x]) * 0.25;
    }
  }
  return out;
}
function baseLine(W, H) {
  const c = cropBox();
  const bri = +$('bri').value, con = +$('con').value, sat = +$('sat').value;
  const useBg = $('bg').checked, tol = useBg ? +$('tol').value : 0;
  const key = [W, H, S.imgId, JSON.stringify(S.crop), bri, con, sat, S.flipX, S.rot, useBg, tol].join('|');
  if (S.lineKey === key && S.lineBase) return S.lineBase;
  const k = Math.max(4, Math.min(10, Math.floor(Math.sqrt(1.6e6 / (W * H))))), SW = W * k, SH = H * k;
  const cv = document.createElement('canvas'); cv.width = SW; cv.height = SH;
  const g = cv.getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high';
  drawTransformedSource(g, c, SW, SH);
  const d = g.getImageData(0, 0, SW, SH).data;
  applyToneAdjust(d, bri, con, sat);
  const subBg = useBg ? detectSubBg(d, SW, SH, tol) : null;
  const SN = SW * SH;
  const Y = new Float32Array(SN), op = new Uint8Array(SN);
  const r0 = new Float32Array(SN), g0 = new Float32Array(SN), b0 = new Float32Array(SN);
  let bgLumSum = 0, bgLumCnt = 0;
  for (let i = 0, p = 0; i < SN; i++, p += 4) {
    if (d[p + 3] >= 128) {
      op[i] = 1;
      const r = d[p], gg = d[p + 1], b = d[p + 2];
      r0[i] = r; g0[i] = gg; b0[i] = b;
      const yv = 0.2126 * r + 0.7152 * gg + 0.0722 * b;
      Y[i] = yv;
      if (subBg && subBg[i] === 1) { bgLumSum += yv; bgLumCnt++; }
    } else {
      Y[i] = 255; r0[i] = 255; g0[i] = 255; b0[i] = 255;
    }
  }
  // 1) 局部深色线稿（DoG 暗谷）：深色背景时跳过背景防止压暗前景线稿，浅/彩色背景保留背景使白纸黑线也能完整提取
  let skipBg = null;
  if (subBg && bgLumCnt > 0 && (bgLumSum / bgLumCnt) < 90) {
    skipBg = new Uint8Array(SN);
    for (let i = 0; i < SN; i++) if (subBg[i] === 1) skipBg[i] = 1;
  }
  const rad = Math.max(2, Math.round(k * 0.9));
  const blurY = boxBlur2D(boxBlur2D(Y, SW, SH, rad, skipBg), SW, SH, Math.max(1, rad >> 1), skipBg);
  const inkSub = new Float32Array(SN);
  for (let i = 0; i < SN; i++) {
    if (!op[i] || (subBg && subBg[i] === 1)) continue;
    const diff = blurY[i] - Y[i];
    if (diff > 0) inkSub[i] = diff;
  }
  // 2) 彩色 Sobel 边缘 + 亚像素级非极大值抑制（避免出现双层粗边）
  const r1 = smooth3x3(r0, SW, SH), g1 = smooth3x3(g0, SW, SH), b1 = smooth3x3(b0, SW, SH);
  const grad = new Float32Array(SN), dir = new Uint8Array(SN);
  for (let y = 1; y < SH - 1; y++) {
    const ym = (y - 1) * SW, y0 = y * SW, yp = (y + 1) * SW;
    for (let x = 1; x < SW - 1; x++) {
      const i = y0 + x;
      const gxR = (-r1[ym + x - 1] + r1[ym + x + 1] - 2 * r1[y0 + x - 1] + 2 * r1[y0 + x + 1] - r1[yp + x - 1] + r1[yp + x + 1]) * 0.25;
      const gyR = (-r1[ym + x - 1] - 2 * r1[ym + x] - r1[ym + x + 1] + r1[yp + x - 1] + 2 * r1[yp + x] + r1[yp + x + 1]) * 0.25;
      const gxG = (-g1[ym + x - 1] + g1[ym + x + 1] - 2 * g1[y0 + x - 1] + 2 * g1[y0 + x + 1] - g1[yp + x - 1] + g1[yp + x + 1]) * 0.25;
      const gyG = (-g1[ym + x - 1] - 2 * g1[ym + x] - g1[ym + x + 1] + g1[yp + x - 1] + 2 * g1[yp + x] + g1[yp + x + 1]) * 0.25;
      const gxB = (-b1[ym + x - 1] + b1[ym + x + 1] - 2 * b1[y0 + x - 1] + 2 * b1[y0 + x + 1] - b1[yp + x - 1] + b1[yp + x + 1]) * 0.25;
      const gyB = (-b1[ym + x - 1] - 2 * b1[ym + x] - b1[ym + x + 1] + b1[yp + x - 1] + 2 * b1[yp + x] + b1[yp + x + 1]) * 0.25;
      const gxY = 0.2126 * gxR + 0.7152 * gxG + 0.0722 * gxB;
      const gyY = 0.2126 * gyR + 0.7152 * gyG + 0.0722 * gyB;
      const mY = Math.hypot(gxY, gyY);
      const mR = Math.hypot(gxR, gyR), mG = Math.hypot(gxG, gyG), mB = Math.hypot(gxB, gyB);
      let mag = mY, gx = gxY, gy = gyY;
      if (mR * 0.78 > mag) { mag = mR * 0.78; gx = gxR; gy = gyR; }
      if (mG * 0.78 > mag) { mag = mG * 0.78; gx = gxG; gy = gyG; }
      if (mB * 0.78 > mag) { mag = mB * 0.78; gx = gxB; gy = gyB; }
      grad[i] = mag;
      const ax = Math.abs(gx), ay = Math.abs(gy);
      if (ax > ay * 2.414) dir[i] = 0;
      else if (ay > ax * 2.414) dir[i] = 2;
      else dir[i] = (gx * gy >= 0) ? 1 : 3;
    }
  }
  const edgeSub = new Float32Array(SN);
  for (let y = 1; y < SH - 1; y++) {
    const y0 = y * SW;
    for (let x = 1; x < SW - 1; x++) {
      const i = y0 + x;
      if (!op[i] || (subBg && subBg[i] === 1)) continue;
      const m = grad[i], d0 = dir[i];
      let n1, n2;
      if (d0 === 0) { n1 = grad[i - 1]; n2 = grad[i + 1]; }
      else if (d0 === 2) { n1 = grad[i - SW]; n2 = grad[i + SW]; }
      else if (d0 === 1) { n1 = grad[i - SW - 1]; n2 = grad[i + SW + 1]; }
      else { n1 = grad[i - SW + 1]; n2 = grad[i + SW - 1]; }
      let v = (m >= n1 && m >= n2) ? m : 0;
      if (!op[i - 1] || !op[i + 1] || !op[i - SW] || !op[i + SW]) v = Math.max(v, 130);
      else if (subBg && subBg[i] === 2 && m >= 16) v = Math.max(v, Math.min(75, m * 1.35));
      edgeSub[i] = v;
    }
  }
  // 3) 按格聚合：取每格内最强的 top-m 亚像素均值（保留细线同时抗单点噪点）
  const N = W * H, inkMap = new Float32Array(N), edgeMap = new Float32Array(N);
  const topM = Math.max(2, Math.round(k * 0.75));
  const topI = new Float32Array(topM), topE = new Float32Array(topM);
  const pushTop = (buf, val) => {
    if (val <= buf[topM - 1]) return;
    let p = topM - 1;
    while (p > 0 && val > buf[p - 1]) { buf[p] = buf[p - 1]; p--; }
    buf[p] = val;
  };
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    topI.fill(0); topE.fill(0);
    for (let v = 0; v < k; v++) {
      let sIdx = (y * k + v) * SW + x * k;
      for (let u = 0; u < k; u++, sIdx++) {
        const iv = inkSub[sIdx]; if (iv > 0) pushTop(topI, iv);
        const ev = edgeSub[sIdx]; if (ev > 0) pushTop(topE, ev);
      }
    }
    let si = 0, se = 0;
    for (let t = 0; t < topM; t++) { si += topI[t]; se += topE[t]; }
    const cell = y * W + x;
    inkMap[cell] = si / topM;
    edgeMap[cell] = se / topM;
  }
  S.lineKey = key;
  S.lineBase = { inkMap, edgeMap };
  return S.lineBase;
}

// Zhang-Suen 单格细化：保持 8-连通性，把 2-3 格粗边收细成干脆的 1 格线稿
function thinZhangSuen(mask, W, H) {
  const del = new Uint8Array(W * H);
  for (let iter = 0; iter < 12; iter++) {
    let changed = false;
    for (let step = 0; step < 2; step++) {
      del.fill(0);
      let any = false;
      for (let y = 1; y < H - 1; y++) {
        const y0 = y * W, ym = y0 - W, yp = y0 + W;
        for (let x = 1; x < W - 1; x++) {
          const i = y0 + x;
          if (!mask[i]) continue;
          const p2 = mask[ym + x], p3 = mask[ym + x + 1], p4 = mask[y0 + x + 1], p5 = mask[yp + x + 1];
          const p6 = mask[yp + x], p7 = mask[yp + x - 1], p8 = mask[y0 + x - 1], p9 = mask[ym + x - 1];
          const B = p2 + p3 + p4 + p5 + p6 + p7 + p8 + p9;
          if (B < 2 || B > 6) continue;
          const A = (!p2 && p3) + (!p3 && p4) + (!p4 && p5) + (!p5 && p6) + (!p6 && p7) + (!p7 && p8) + (!p8 && p9) + (!p9 && p2);
          if (A !== 1) continue;
          if (step === 0 ? (p2 * p4 * p6 === 0 && p4 * p6 * p8 === 0) : (p2 * p4 * p8 === 0 && p2 * p6 * p8 === 0)) {
            del[i] = 1; any = true;
          }
        }
      }
      if (any) {
        changed = true;
        for (let i = 0; i < mask.length; i++) if (del[i]) mask[i] = 0;
      }
    }
    if (!changed) break;
  }
  return mask;
}

const FIELD_TILES = {
  line: PAL.find(p => p.id === 'print-field-line'),
  junction: PAL.find(p => p.id === 'print-field-junction'),
  cross: PAL.find(p => p.id === 'print-field-cross'),
  corner: PAL.find(p => p.id === 'print-field-corner'),
  arc: PAL.find(p => p.id === 'print-field-arc')
};

// 将细化后的 8-连通线稿补成 4-连通，再按四邻接关系自动匹配 5 种绿茵场白线印花及朝向
function buildFieldOverlay(mask, score, W, H) {
  const N = W * H, fmask = mask.slice();
  const blocked = idx => !!(S.mask && S.mask[idx] === 1);
  // 补齐 8-连通斜对角桥接，确保绿茵白线从 N/E/S/W 边中点丝滑相连不断裂
  for (let y = 0; y < H - 1; y++) {
    const r0 = y * W, r1 = r0 + W;
    for (let x = 0; x < W - 1; x++) {
      const a = r0 + x, b = a + 1, c = r1 + x, d = c + 1;
      if (mask[a] && mask[d] && !mask[b] && !mask[c]) {
        const pick = (!blocked(b) && (blocked(c) || score[b] >= score[c])) ? b : (!blocked(c) ? c : -1);
        if (pick >= 0) fmask[pick] = 1;
      } else if (mask[b] && mask[c] && !mask[a] && !mask[d]) {
        const pick = (!blocked(a) && (blocked(d) || score[a] >= score[d])) ? a : (!blocked(d) ? d : -1);
        if (pick >= 0) fmask[pick] = 1;
      }
    }
  }
  const ov = new Array(N).fill(null);
  const useArc = S.fieldCorner === 'arc';
  const cornerKind = useArc ? 'arc' : 'corner';
  const cornerP = useArc ? FIELD_TILES.arc : FIELD_TILES.corner;
  for (let y = 0; y < H; y++) {
    const row = y * W;
    for (let x = 0; x < W; x++) {
      const i = row + x;
      if (!fmask[i] || blocked(i)) continue;
      const n = y > 0 && fmask[i - W] ? 1 : 0;
      const e = x + 1 < W && fmask[i + 1] ? 2 : 0;
      const s = y + 1 < H && fmask[i + W] ? 4 : 0;
      const w = x > 0 && fmask[i - 1] ? 8 : 0;
      const bits = n | e | s | w;
      let kind = 'line', rot = 0, sym = '│', desc = '竖线 │', p = FIELD_TILES.line;
      if (bits === 0) {
        const vSc = (y > 0 ? score[i - W] : 0) + (y + 1 < H ? score[i + W] : 0);
        const hSc = (x > 0 ? score[i - 1] : 0) + (x + 1 < W ? score[i + 1] : 0);
        if (hSc >= vSc) { rot = 90; sym = '─'; desc = '横线 ─'; }
      } else if (bits === 1 || bits === 4 || bits === 5) {
        kind = 'line'; rot = 0; sym = '│'; desc = '竖线 │'; p = FIELD_TILES.line;
      } else if (bits === 2 || bits === 8 || bits === 10) {
        kind = 'line'; rot = 90; sym = '─'; desc = '横线 ─'; p = FIELD_TILES.line;
      } else if (bits === 6) {
        kind = cornerKind; rot = 0; p = cornerP;
        sym = useArc ? '╭' : '┌'; desc = useArc ? '右下弧 ╭' : '右下折角 ┌';
      } else if (bits === 12) {
        kind = cornerKind; rot = 90; p = cornerP;
        sym = useArc ? '╮' : '┐'; desc = useArc ? '左下弧 ╮' : '左下折角 ┐';
      } else if (bits === 9) {
        kind = cornerKind; rot = 180; p = cornerP;
        sym = useArc ? '╯' : '┘'; desc = useArc ? '左上弧 ╯' : '左上折角 ┘';
      } else if (bits === 3) {
        kind = cornerKind; rot = 270; p = cornerP;
        sym = useArc ? '╰' : '└'; desc = useArc ? '右上弧 ╰' : '右上折角 └';
      } else if (bits === 7) {
        kind = 'junction'; rot = 0; sym = '├'; desc = 'T字朝右 ├'; p = FIELD_TILES.junction;
      } else if (bits === 14) {
        kind = 'junction'; rot = 90; sym = '┬'; desc = 'T字朝下 ┬'; p = FIELD_TILES.junction;
      } else if (bits === 13) {
        kind = 'junction'; rot = 180; sym = '┤'; desc = 'T字朝左 ┤'; p = FIELD_TILES.junction;
      } else if (bits === 11) {
        kind = 'junction'; rot = 270; sym = '┴'; desc = 'T字朝上 ┴'; p = FIELD_TILES.junction;
      } else if (bits === 15) {
        kind = 'cross'; rot = 0; sym = '┼'; desc = '十字 ┼'; p = FIELD_TILES.cross;
      }
      if (p) ov[i] = { p, kind, rot, sym, desc };
    }
  }
  return { fmask, ov };
}

function toLineTiles(P, keepPool) {
  const { W, H } = P, N = W * H;
  const { inkMap, edgeMap } = baseLine(W, H);
  const src = S.lineSrc, score = new Float32Array(N), vals = [];
  for (let i = 0; i < N; i++) {
    if (S.mask && S.mask[i] === 1) continue;
    let sc = 0;
    if (src === 'ink') sc = inkMap[i] * 1.25;
    else if (src === 'edge') sc = edgeMap[i];
    else sc = Math.max(inkMap[i] * 1.15, edgeMap[i] * 0.85);
    score[i] = sc;
    if (sc > 3) vals.push(sc);
  }
  vals.sort((a, b) => a - b);
  const p95 = vals.length ? Math.max(25, Math.min(160, vals[Math.floor(vals.length * 0.95)])) : 60;
  const sens = +$('lineSens').value; // 10..90, 默认 50
  const tNorm = (90 - sens) / 80; // 0 (最敏感) .. 1 (最精简)
  const tRel = 0.14 + tNorm * 0.46;
  const tAbs = 7 + tNorm * 25;
  const hiT = Math.max(tAbs, p95 * tRel);
  const loT = hiT * 0.52;

  // 双阈值滞后连通：高阈值起笔，把 8-连通的弱延续线段接上，线条不断裂
  const mask = new Uint8Array(N), q = new Int32Array(N);
  let head = 0, tail = 0;
  for (let i = 0; i < N; i++) {
    if (score[i] >= hiT) { mask[i] = 1; q[tail++] = i; }
  }
  while (head < tail) {
    const i = q[head++], cx = i % W, cy = (i / W) | 0;
    for (let dy = -1; dy <= 1; dy++) {
      const ny = cy + dy; if (ny < 0 || ny >= H) continue;
      for (let dx = -1; dx <= 1; dx++) {
        if (!dx && !dy) continue;
        const nx = cx + dx; if (nx < 0 || nx >= W) continue;
        const j = ny * W + nx;
        if (!mask[j] && score[j] >= loT) { mask[j] = 1; q[tail++] = j; }
      }
    }
  }
  const isField = S.lineStyle === 'field';
  if (isField || S.lineThick === 1) thinZhangSuen(mask, W, H);
  else if (S.lineThick === 3) {
    const snapM = mask.slice();
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (!snapM[i]) continue;
      if (x > 0 && !(S.mask && S.mask[i - 1] === 1)) mask[i - 1] = 1;
      if (x + 1 < W && !(S.mask && S.mask[i + 1] === 1)) mask[i + 1] = 1;
      if (y > 0 && !(S.mask && S.mask[i - W] === 1)) mask[i - W] = 1;
      if (y + 1 < H && !(S.mask && S.mask[i + W] === 1)) mask[i + W] = 1;
    }
  }
  if ($('lineClean').checked) {
    const snapM = mask.slice();
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (!snapM[i]) continue;
      let nb = 0;
      for (let dy = -1; dy <= 1; dy++) {
        const ny = y + dy; if (ny < 0 || ny >= H) continue;
        for (let dx = -1; dx <= 1; dx++) {
          if (!dx && !dy) continue;
          const nx = x + dx; if (nx < 0 || nx >= W) continue;
          if (snapM[ny * W + nx]) nb++;
        }
      }
      if (nb === 0 && score[i] < hiT * 1.45) mask[i] = 0;
    }
  }

  if (isField) {
    const { fmask, ov } = buildFieldOverlay(mask, score, W, H);
    S.lineMask = fmask;
    S.overlay = ov;
    let out;
    if (S.fieldBase === 'color') {
      out = toColorTiles(P, keepPool, false);
    } else {
      const floorP = PAL.find(p => p.id === S.fieldFloor) || GRASS;
      out = new Array(N);
      for (let i = 0; i < N; i++) {
        if (S.mask && S.mask[i] === 1) out[i] = GRASS;
        else out[i] = (fmask[i] || !P.empty[i]) ? floorP : GRASS;
      }
    }
    S.over.forEach((o, i) => {
      if (o >= 0) {
        out[i] = PAL[o];
        if (PAL[o].kind === 'grass') S.overlay[i] = null;
      }
    });
    return out;
  }

  S.lineMask = mask;
  S.overlay = null;
  const lineP = PAL.find(p => p.id === S.lineTile) || PAL.find(p => p.kind === 'road') || GRASS;
  const fillP = PAL.find(p => p.id === S.lineFill) || GRASS;
  const out = new Array(N);
  for (let i = 0; i < N; i++) {
    if (S.mask && S.mask[i] === 1) out[i] = GRASS;
    else if (mask[i]) out[i] = lineP;
    else out[i] = P.empty[i] ? GRASS : fillP;
  }
  S.over.forEach((o, i) => { if (o >= 0) out[i] = PAL[o]; });
  return out;
}

function toColorTiles(P, keepPool, applyOver = true) {
  let cand = PAL.filter(p => S.on.has(p.id));
  if ($('grass').checked) cand.push(GRASS);
  if (!cand.length) cand = [GRASS];
  const L = mapLab(P, cand);
  if (!keepPool || !S.pool) S.pool = choosePool(P, L, cand);
  const pool = S.pool, grass = GRASS, N = P.W * P.H;
  const out = new Array(N).fill(null);
  const clear = $('clear').checked, smallMode = isSmallGrid(P.W, P.H);
  const pen = clear ? (smallMode ? 5.0 : BUSY_PEN) : (smallMode ? 2.4 : 0);
  if ($('dither').checked && !clear) {
    const E = L.map(l => l.slice());
    const clamp = (v, lo, hi) => v < lo ? lo : v > hi ? hi : v;
    for (let y = 0; y < P.H; y++) {
      const rev = (y & 1) === 1, dir = rev ? -1 : 1;
      for (let step = 0; step < P.W; step++) {
        const x = rev ? P.W - 1 - step : step, i = y * P.W + x;
        if (P.empty[i]) continue;
        const [j] = nearest(E[i], pool); out[i] = pool[j];
        const e0 = clamp(E[i][0] - pool[j].lab[0], -22, 22);
        const e1 = clamp(E[i][1] - pool[j].lab[1], -22, 22);
        const e2 = clamp(E[i][2] - pool[j].lab[2], -22, 22);
        for (const [dx, dy, wt] of [[dir, 0, 7 / 16], [-dir, 1, 3 / 16], [0, 1, 5 / 16], [dir, 1, 1 / 16]]) {
          const X = x + dx, Y = y + dy; if (X < 0 || X >= P.W || Y >= P.H) continue;
          const q = Y * P.W + X; if (P.empty[q]) continue;
          const k = wt * 0.78;
          E[q][0] = clamp(E[q][0] + e0 * k, 0, 100);
          E[q][1] = clamp(E[q][1] + e1 * k, -128, 128);
          E[q][2] = clamp(E[q][2] + e2 * k, -128, 128);
        }
      }
    }
  } else {
    for (let i = 0; i < N; i++) if (!P.empty[i]) out[i] = pool[nearestWithPen(L[i], pool, pen)[0]];
  }
  P.empty.forEach((e, i) => { if (e) out[i] = grass; });
  if ($('clean').checked && (clear || !$('dither').checked)) {
    const snapOut = out.slice(), W = P.W, H = P.H;
    for (let y = 1; y < H - 1; y++) for (let x = 1; x < W - 1; x++) {
      const i = y * W + x;
      if (P.empty[i]) continue;
      const cur = snapOut[i], a = snapOut[i - 1], b = snapOut[i + 1], c = snapOut[i - W], d = snapOut[i + W];
      if (cur === a || cur === b || cur === c || cur === d) continue;
      let maj = null;
      if ((a === b && (a === c || a === d)) || (a === c && a === d)) maj = a;
      else if (b === c && b === d) maj = b;
      // 小图里保护高反差单格特征（如 1 格眼睛、瞳孔、鼻尖），避免被去噪抹平
      if (maj && maj !== grass && !(smallMode && (P.sal[i] > 24 || de2000sq(cur.lab, maj.lab) > 160))) out[i] = maj;
    }
  }
  if (clear) mergeSmallBlocks(out, P);
  // 一键 1 格深色外描边：只铺在主体紧邻的外圈空地上，绝不吃掉主体内部宝贵格数
  if ($('outline') && $('outline').checked) {
    let outlineP = null;
    if (S.matMode === 'flower') {
      const fls = cand.filter(p => p.kind !== 'grass');
      const src = fls.length ? fls : FLOWERS;
      outlineP = src.reduce((a, b) => (b.lab[0] < a.lab[0] ? b : a), src[0]);
    } else {
      outlineP = PAL.find(p => p.id === 'path-urban-asphalt') || cand.filter(p => p.kind !== 'grass').reduce((a, b) => (!a || b.lab[0] < a.lab[0] ? b : a), null);
    }
    if (outlineP && outlineP.kind !== 'grass') {
      const snapO = out.slice(), W = P.W, H = P.H;
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
        const i = y * W + x;
        if (snapO[i] !== grass || (S.mask && S.mask[i] === 1)) continue;
        if ((x > 0 && snapO[i - 1] !== grass) || (x + 1 < W && snapO[i + 1] !== grass) ||
            (y > 0 && snapO[i - W] !== grass) || (y + 1 < H && snapO[i + W] !== grass)) {
          out[i] = outlineP;
        }
      }
    }
  }
  if (applyOver) S.over.forEach((o, i) => { if (o >= 0) out[i] = PAL[o]; });
  return out;
}
function toTiles(P, keepPool) {
  if (S.mode === 'line') return toLineTiles(P, keepPool);
  S.lineMask = null;
  S.overlay = null;
  return toColorTiles(P, keepPool, true);
}
// 近看也清楚：只合并中大图里的低反差孤立单格，绝不吞并眼睛/发卡/高反差细节，也不把轮廓并成草地
function mergeSmallBlocks(out, P) {
  const { W, H } = P;
  if (Math.min(W, H) < 36) return;
  const snap = out.slice(), grass = GRASS;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x;
    if (P.empty[i] || snap[i] === grass) continue;
    // 原图局部反差高（如眼睛高光、发卡、细轮廓）直接保留
    if (P.sal[i] > 22) continue;
    const cur = snap[i], cnt = new Map();
    let hasSame = false;
    for (const [nx, ny] of [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]]) {
      if (nx < 0 || ny < 0 || nx >= W || ny >= H) continue;
      const q = ny * W + nx;
      if (P.empty[q] || snap[q] === grass) continue;
      if (snap[q] === cur) { hasSame = true; break; }
      cnt.set(snap[q], (cnt.get(snap[q]) || 0) + 1);
    }
    if (hasSame) continue;
    let best = null, bn = 0;
    for (const [p, n] of cnt) if (n > bn) { bn = n; best = p; }
    // 至少 2 个同类非草地邻居，且与目标色差不大时才合并，防止抹掉醒目小细节
    if (best && bn >= 2 && de2000sq(cur.lab, best.lab) <= 144) out[i] = best;
  }
}

// ---- 互动施工打卡进度（按成品哈希自动持久化）----
function planSig() {
  if (!S.pix || !S.res) return null;
  let h = (S.pix.W * 73856093) ^ (S.pix.H * 19349663);
  const step = Math.max(1, (S.res.length / 500) | 0);
  for (let i = 0; i < S.res.length; i += step) {
    const id = S.res[i].id;
    for (let c = 0; c < id.length; c++) h = (Math.imul(h, 31) + id.charCodeAt(c)) | 0;
  }
  return `pt_prog_${S.pix.W}x${S.pix.H}_${h >>> 0}`;
}
function syncPlanProgress() {
  const key = planSig();
  if (!key || key === S.planKey) { updatePlanBar(); return; }
  S.planKey = key;
  S.doneRows = new Set();
  S.guideRow = -1;
  try {
    const raw = lsGet(key);
    if (raw) {
      const obj = JSON.parse(raw);
      if (Array.isArray(obj.d)) S.doneRows = new Set(obj.d.filter(y => y >= 0 && y < S.pix.H));
      if (Number.isInteger(obj.g) && obj.g >= 0 && obj.g < S.pix.H) S.guideRow = obj.g;
    }
  } catch {}
  updatePlanBar();
}
function savePlanProgress() {
  if (!S.planKey) return;
  if (!S.doneRows.size && S.guideRow < 0) lsSet(S.planKey, null);
  else lsSet(S.planKey, JSON.stringify({ d: [...S.doneRows], g: S.guideRow }));
}
function rowSummary(y) {
  if (!S.pix || y < 0 || y >= S.pix.H) return '';
  const { W } = S.pix, C = codes(), codeMap = new Map(C.map(c => [c.p, c.c]));
  const cnt = new Map();
  for (let x = 0; x < W; x++) {
    const i = y * W + x, p = S.res[i];
    if (p.kind !== 'grass') cnt.set(p, (cnt.get(p) || 0) + 1);
    const ov = S.overlay && S.overlay[i];
    if (ov) cnt.set(ov.p, (cnt.get(ov.p) || 0) + 1);
  }
  const doneTxt = S.doneRows.has(y) ? '已铺完' : '未铺';
  if (!cnt.size) return `第 ${y + 1} 行（${doneTxt}）：全为草地（不用铺）`;
  const parts = [...cnt.entries()].sort((a, b) => b[1] - a[1]).map(([p, n]) => `${codeMap.get(p)} ${p.name}×${n}`);
  return `第 ${y + 1} 行（${doneTxt}）：${parts.join('、')}`;
}
function isRowEmpty(y) {
  if (!S.pix || !S.res || y < 0 || y >= S.pix.H) return true;
  const { W } = S.pix;
  for (let x = 0; x < W; x++) {
    const i = y * W + x;
    if (S.res[i].kind !== 'grass' || (S.overlay && S.overlay[i])) return false;
  }
  return true;
}
function effectiveRowDir(y) {
  if (S.focusDir === 'ltr' || S.focusDir === 'rtl') return S.focusDir;
  const H = S.pix ? S.pix.H : 1;
  const idx = S.focusOrder === 'bot' ? (H - 1 - y) : y;
  return idx % 2 === 0 ? 'ltr' : 'rtl';
}
function ensureFocusRow() {
  if (!S.pix) return;
  const H = S.pix.H;
  if (S.guideRow >= 0 && S.guideRow < H) return;
  const skip = $('focusSkipEmpty') ? $('focusSkipEmpty').checked : true;
  if (S.focusOrder === 'bot') {
    for (let y = H - 1; y >= 0; y--) if (!skip || !isRowEmpty(y)) { S.guideRow = y; return; }
    S.guideRow = H - 1;
  } else {
    for (let y = 0; y < H; y++) if (!skip || !isRowEmpty(y)) { S.guideRow = y; return; }
    S.guideRow = 0;
  }
}
function rowSegments(y, dir) {
  const { W } = S.pix, C = codes(), codeMap = new Map(C.map(c => [c.p, c.c]));
  const segs = [];
  const step = dir === 'rtl' ? -1 : 1;
  const startX = dir === 'rtl' ? W - 1 : 0;
  for (let k = 0; k < W; k++) {
    const x = startX + k * step, i = y * W + x;
    const p = S.res[i], ov = S.overlay && S.overlay[i];
    const isEmpty = p.kind === 'grass' && !ov;
    const key = isEmpty ? '__empty__' : `${p.id}|${ov ? ov.p.id + ':' + ov.desc : ''}`;
    const last = segs[segs.length - 1];
    if (last && last.key === key) {
      last.count++;
      last.endCol = x + 1;
      last.xMin = Math.min(last.xMin, x);
      last.xMax = Math.max(last.xMax, x);
    } else {
      segs.push({
        key, p, ov, isEmpty,
        code: isEmpty ? '·' : (ov ? codeMap.get(ov.p) : codeMap.get(p)),
        count: 1, startCol: x + 1, endCol: x + 1, xMin: x, xMax: x
      });
    }
  }
  return segs;
}
function drawFocusCanvas() {
  const fcv = $('fcv');
  if (!fcv || !S.pix || !S.res) return;
  ensureFocusRow();
  const { W, H } = S.pix, y = S.guideRow;
  const dir = effectiveRowDir(y);
  const C = codes(), codeMap = new Map(C.map(c => [c.p, c.c]));
  const segs = rowSegments(y, dir);
  const cs = Math.max(24, Math.min(64, Math.round((+$('zm').value || 8) * 5.2)));
  const showGhost = $('focusGhost') && $('focusGhost').checked;
  const prevY = S.focusOrder === 'bot' ? y + 1 : y - 1;
  const hasGhost = showGhost && prevY >= 0 && prevY < H;
  const padX = 30, hdrH = 24, ghostH = hasGhost ? Math.round(cs * 0.56) : 0, botH = 14;
  const rowY = hdrH + (hasGhost && S.focusOrder !== 'bot' ? ghostH + 4 : 0);
  const ghostY = S.focusOrder === 'bot' ? (rowY + cs + 4) : hdrH;

  fcv.width = W * cs + padX * 2;
  fcv.height = hdrH + cs + (hasGhost ? ghostH + 4 : 0) + botH;
  fcv.style.width = fcv.width + 'px';
  fcv.style.height = 'auto';
  S.focusGeo = { padX, rowY, cs, W, y };

  const g = fcv.getContext('2d');
  g.fillStyle = '#ffffff';
  g.fillRect(0, 0, fcv.width, fcv.height);

  // 顶部列号刻度（每 5 列加粗突出）
  g.textAlign = 'center'; g.textBaseline = 'middle';
  for (let x = 0; x < W; x++) {
    const col = x + 1, is5 = col === 1 || col % 5 === 0;
    g.font = `${is5 ? 'bold 12px' : '11px'} sans-serif`;
    g.fillStyle = is5 ? '#2c6627' : '#7b8777';
    g.fillText(String(col), padX + x * cs + cs / 2, hdrH / 2 + 1);
  }

  // 可选：淡显上一排对齐参考（默认关闭，保持其他排完全隐藏）
  if (hasGhost) {
    g.save();
    g.globalAlpha = 0.24;
    for (let x = 0; x < W; x++) {
      const i = prevY * W + x, p = S.res[i], ov = S.overlay && S.overlay[i];
      const gx = padX + x * cs;
      if (TEX[p.id] && TEX[p.id].complete && TEX[p.id].naturalWidth) g.drawImage(TEX[p.id], gx, ghostY, cs, ghostH);
      else { g.fillStyle = `rgb(${p.rgb})`; g.fillRect(gx, ghostY, cs, ghostH); }
      if (ov) drawFieldStroke(g, gx, ghostY, Math.min(cs, ghostH), ov, true);
    }
    g.restore();
    g.font = 'bold 10px sans-serif'; g.fillStyle = '#7b8777'; g.textAlign = 'center';
    g.fillText(`R${prevY + 1}`, padX / 2, ghostY + ghostH / 2);
  }

  // 标记已勾选的分段区间，方便在格子上打勾提示
  const doneCell = new Uint8Array(W);
  segs.forEach((sg, si) => {
    if (S.focusSegDone.has(`${y}:${si}`)) {
      for (let x = sg.xMin; x <= sg.xMax; x++) doneCell[x] = 1;
    }
  });

  // 仅绘制当前这一排（超大高清格子 + 真实砖纹 + 清晰字母编号）
  for (let x = 0; x < W; x++) {
    const i = y * W + x, p = S.res[i], ov = S.overlay && S.overlay[i];
    const gx = padX + x * cs;
    if (p.kind === 'grass') {
      g.fillStyle = `rgb(${p.rgb})`;
      g.fillRect(gx, rowY, cs, cs);
      g.fillStyle = 'rgba(255,255,255,0.45)';
      g.fillRect(gx, rowY, cs, cs);
    } else if (TEX[p.id] && TEX[p.id].complete && TEX[p.id].naturalWidth) {
      g.drawImage(TEX[p.id], gx, rowY, cs, cs);
    } else {
      g.fillStyle = `rgb(${p.rgb})`;
      g.fillRect(gx, rowY, cs, cs);
    }

    const matchHl = !S.hl || p.id === S.hl || (ov && ov.p.id === S.hl);
    if (!matchHl) {
      g.fillStyle = 'rgba(255,255,255,0.78)';
      g.fillRect(gx, rowY, cs, cs);
    }
    if (ov) {
      drawFieldStroke(g, gx, rowY, cs, ov, true);
      if (!matchHl) { g.fillStyle = 'rgba(255,255,255,0.55)'; g.fillRect(gx, rowY, cs, cs); }
    }

    // 中央高对比编号徽标
    if (p.kind !== 'grass' && !ov) {
      const sym = codeMap.get(p);
      const pill = Math.max(15, Math.round(cs * 0.52));
      g.fillStyle = matchHl ? 'rgba(20,30,18,0.72)' : 'rgba(20,30,18,0.18)';
      g.fillRect(gx + (cs - pill) / 2, rowY + (cs - pill) / 2, pill, pill);
      g.fillStyle = matchHl ? '#ffffff' : 'rgba(255,255,255,0.65)';
      g.font = `bold ${Math.max(10, Math.floor(cs * (sym.length > 1 ? 0.32 : 0.42)))}px sans-serif`;
      g.textAlign = 'center'; g.textBaseline = 'middle';
      g.fillText(sym, gx + cs / 2, rowY + cs / 2 + 0.5);
    } else if (p.kind !== 'grass' && ov) {
      const sym = codeMap.get(p);
      g.fillStyle = 'rgba(20,30,18,0.72)';
      g.fillRect(gx + 2, rowY + 2, 15, 13);
      g.fillStyle = '#fff';
      g.font = 'bold 9px sans-serif'; g.textAlign = 'left'; g.textBaseline = 'top';
      g.fillText(sym, gx + 4, rowY + 3);
    }

    if (doneCell[x]) {
      g.fillStyle = 'rgba(111,178,66,0.34)';
      g.fillRect(gx, rowY, cs, cs);
      g.fillStyle = '#1f5c1a';
      g.font = `bold ${Math.max(11, Math.floor(cs * 0.32))}px sans-serif`;
      g.textAlign = 'right'; g.textBaseline = 'top';
      g.fillText('✓', gx + cs - 2, rowY + 2);
    }
    if (S.hl && matchHl) {
      g.strokeStyle = '#ffbf00'; g.lineWidth = 2.5;
      g.strokeRect(gx + 1.5, rowY + 1.5, cs - 3, cs - 3);
    }
  }

  // 每格细线 + 每 5 列粗标线 + 当前排醒目边框
  for (let x = 0; x <= W; x++) {
    const is5 = x % 5 === 0;
    g.strokeStyle = is5 ? 'rgba(27,40,24,0.78)' : 'rgba(27,40,24,0.22)';
    g.lineWidth = is5 ? 2 : 1;
    g.beginPath(); g.moveTo(padX + x * cs + 0.5, rowY); g.lineTo(padX + x * cs + 0.5, rowY + cs); g.stroke();
  }
  g.strokeStyle = '#e55d51'; g.lineWidth = 2.5;
  g.strokeRect(padX, rowY, W * cs, cs);

  // 悬停某分段胶囊时在单排画布上精准框出那一段
  if (S.focusHlSeg >= 0 && segs[S.focusHlSeg]) {
    const sg = segs[S.focusHlSeg];
    g.strokeStyle = '#ff6b00'; g.lineWidth = 3.5;
    g.strokeRect(padX + sg.xMin * cs + 1, rowY + 1, (sg.xMax - sg.xMin + 1) * cs - 2, cs - 2);
  }

  // 左右端行号与起始方向箭头
  g.textAlign = 'center'; g.textBaseline = 'middle';
  g.font = 'bold 13px sans-serif'; g.fillStyle = '#e55d51';
  g.fillText(dir === 'rtl' ? String(y + 1) : '→', padX / 2, rowY + cs / 2);
  g.fillText(dir === 'rtl' ? '←' : String(y + 1), padX + W * cs + padX / 2, rowY + cs / 2);
}
function renderFocusMode() {
  if (!S.pix || !S.res || S.view !== 'plan' || S.planMode !== 'focus') return;
  ensureFocusRow();
  const { H } = S.pix, y = S.guideRow;
  const dir = effectiveRowDir(y);
  const done = S.doneRows.has(y);
  $('focusTitle').textContent = `第 ${y + 1} / ${H} 排${done ? '（已铺 ✓）' : ''}`;
  const dirTxt = dir === 'rtl' ? '← 从右往左' : '从左往右 →';
  $('focusDirBadge').textContent = S.focusDir === 'snake' ? `蛇形 · ${dirTxt}` : dirTxt;
  if ($('focusJump')) { $('focusJump').value = String(y + 1); $('focusJump').max = String(H); }

  // 迷你总进度位置条（点击任意刻度直接跳排）
  const mapEl = $('focusMap');
  if (mapEl) {
    let html = '';
    for (let r = 0; r < H; r++) {
      const cls = [r === y ? 'cur-r' : '', S.doneRows.has(r) ? 'done-r' : '', isRowEmpty(r) ? 'empty-r' : ''].filter(Boolean).join(' ');
      html += `<span data-r="${r}" class="${cls}" title="第 ${r + 1} 排"></span>`;
    }
    mapEl.innerHTML = html;
  }

  // 渲染本排自动分组计数胶囊
  const segs = rowSegments(y, dir);
  const segsEl = $('focusSegs');
  if (segsEl) {
    if (segs.length === 1 && segs[0].isEmpty) {
      segsEl.innerHTML = '<span class="hint">本排全为空地（无需铺砖），可直接点「下一排」跳过。</span>';
    } else {
      segsEl.innerHTML = segs.map((sg, idx) => {
        const isDone = S.focusSegDone.has(`${y}:${idx}`);
        const isHl = !sg.isEmpty && S.hl && (sg.p.id === S.hl || (sg.ov && sg.ov.p.id === S.hl));
        const colTxt = sg.startCol === sg.endCol ? `第${sg.startCol}列` : `${sg.startCol}-${sg.endCol}列`;
        const cls = ['seg-chip', sg.isEmpty ? 'is-empty' : '', isDone ? 'is-done' : '', isHl ? 'is-hl' : ''].filter(Boolean).join(' ');
        if (sg.isEmpty) {
          return `<button type="button" class="${cls}" data-si="${idx}"><span>空地</span><span class="sc-cnt">×${sg.count}</span><span class="sc-col">${colTxt}</span></button>`;
        }
        const label = sg.ov ? `${sg.ov.p.name}(${sg.ov.desc})` : sg.p.name.replace(/路$/, '');
        const texSrc = sg.ov ? sg.ov.p.tex : sg.p.tex;
        return `<button type="button" class="${cls}" data-si="${idx}"><span class="sc-code">${sg.code}</span><img src="${texSrc}" alt=""><span>${label}</span><span class="sc-cnt">×${sg.count}</span><span class="sc-col">${colTxt}</span></button>`;
      }).join('');
    }
  }

  // 底部大按钮状态
  const doneBtn = $('fDoneNext');
  if (doneBtn) {
    doneBtn.textContent = done ? '取消本排已铺标记' : '✓ 铺完，下一排 →';
    doneBtn.classList.toggle('is-undo', done);
  }
  drawFocusCanvas();
  $('zv').textContent = Math.round((+$('zm').value || 8) / 8 * 100) + '%';
  $('hov').textContent = rowSummary(y);
}
function stepFocusRow(stepDir) {
  if (!S.pix) return;
  ensureFocusRow();
  const H = S.pix.H;
  const dy = (S.focusOrder === 'bot' ? -1 : 1) * stepDir;
  const skip = $('focusSkipEmpty') ? $('focusSkipEmpty').checked : true;
  let ny = S.guideRow + dy;
  while (ny >= 0 && ny < H && skip && isRowEmpty(ny)) ny += dy;
  if (ny < 0 || ny >= H) return;
  S.guideRow = ny;
  S.focusHlSeg = -1;
  savePlanProgress(); updatePlanBar(); draw();
}
function markFocusRowDoneAndNext() {
  if (!S.pix) return;
  ensureFocusRow();
  const H = S.pix.H, y = S.guideRow;
  if (S.doneRows.has(y)) {
    S.doneRows.delete(y);
  } else {
    S.doneRows.add(y);
    const dy = S.focusOrder === 'bot' ? -1 : 1;
    const skip = $('focusSkipEmpty') ? $('focusSkipEmpty').checked : true;
    for (let ny = y + dy; ny >= 0 && ny < H; ny += dy) {
      if (!S.doneRows.has(ny) && (!skip || !isRowEmpty(ny))) { S.guideRow = ny; break; }
    }
  }
  S.focusHlSeg = -1;
  savePlanProgress(); updatePlanBar(); draw();
}
function setPlanMode(pm) {
  S.planMode = pm === 'focus' ? 'focus' : 'full';
  if (S.planMode === 'focus' && S.pix) ensureFocusRow();
  updateStageClasses();
  updatePlanBar();
  if (S.img) draw();
}
if ($('planModeTabs')) {
  $('planModeTabs').onclick = e => {
    const b = e.target.closest('button[data-pm]');
    if (b) setPlanMode(b.dataset.pm);
  };
}
if ($('focusDir')) $('focusDir').onchange = () => { S.focusDir = $('focusDir').value; S.focusSegDone.clear(); draw(); };
if ($('focusOrder')) $('focusOrder').onchange = () => { S.focusOrder = $('focusOrder').value; draw(); };
if ($('focusGhost')) $('focusGhost').onchange = () => draw();
if ($('focusSkipEmpty')) $('focusSkipEmpty').onchange = () => draw();
if ($('focusJump')) {
  $('focusJump').onchange = () => {
    if (!S.pix) return;
    const v = Math.max(1, Math.min(S.pix.H, Math.round(+$('focusJump').value) || 1));
    S.guideRow = v - 1; S.focusHlSeg = -1;
    savePlanProgress(); updatePlanBar(); draw();
  };
}
if ($('focusMap')) {
  $('focusMap').onclick = e => {
    const sp = e.target.closest('span[data-r]');
    if (!sp || !S.pix) return;
    S.guideRow = +sp.dataset.r; S.focusHlSeg = -1;
    savePlanProgress(); updatePlanBar(); draw();
  };
}
if ($('focusSegs')) {
  $('focusSegs').onclick = e => {
    const b = e.target.closest('button[data-si]');
    if (!b || !S.pix) return;
    const key = `${S.guideRow}:${b.dataset.si}`;
    if (S.focusSegDone.has(key)) S.focusSegDone.delete(key); else S.focusSegDone.add(key);
    renderFocusMode();
  };
  $('focusSegs').addEventListener('pointerover', e => {
    const b = e.target.closest('button[data-si]');
    const idx = b ? +b.dataset.si : -1;
    if (idx !== S.focusHlSeg) { S.focusHlSeg = idx; drawFocusCanvas(); }
  });
  $('focusSegs').addEventListener('pointerleave', () => {
    if (S.focusHlSeg !== -1) { S.focusHlSeg = -1; drawFocusCanvas(); }
  });
}
if ($('fcv')) {
  $('fcv').onclick = e => {
    if (!S.focusGeo || !S.pix) return;
    const g = S.focusGeo, r = $('fcv').getBoundingClientRect();
    const cx = (e.clientX - r.left) * $('fcv').width / r.width;
    const x = Math.floor((cx - g.padX) / g.cs);
    if (x < 0 || x >= g.W) return;
    const i = g.y * g.W + x, p = S.res[i], ov = S.overlay && S.overlay[i];
    const targetId = ov ? ov.p.id : (p.kind !== 'grass' ? p.id : null);
    if (!targetId) return;
    S.hl = S.hl === targetId ? null : targetId;
    [...$('list').children].forEach(el => el.classList.toggle('on', el.dataset.hl === S.hl));
    draw();
  };
}
if ($('fPrev')) $('fPrev').onclick = () => stepFocusRow(-1);
if ($('fNext')) $('fNext').onclick = () => stepFocusRow(1);
if ($('fDoneNext')) $('fDoneNext').onclick = markFocusRowDoneAndNext;

function updatePlanBar() {
  if (!S.pix) return;
  const H = S.pix.H, done = S.doneRows.size, pct = Math.round(done / H * 100);
  $('planProg').textContent = S.guideRow >= 0
    ? `当前第 ${S.guideRow + 1}/${H} 排 · 已铺 ${done}/${H} 排 (${pct}%)`
    : `已铺 ${done}/${H} 排 (${pct}%)`;
  if ($('progFill')) $('progFill').style.width = pct + '%';
  $('rowDone').textContent = S.guideRow >= 0 && S.doneRows.has(S.guideRow) ? '取消本排打卡' : '✓ 标记已铺';
  $('rowDone').disabled = S.guideRow < 0;
  $('rowClear').disabled = S.guideRow < 0;
  $('planReset').disabled = done === 0 && S.guideRow < 0 && !S.focusSegDone.size;
  if (S.view === 'plan' && S.guideRow >= 0) $('hov').textContent = rowSummary(S.guideRow);
}
function stepGuideRow(delta) {
  if (!S.pix) return;
  const H = S.pix.H;
  if (S.guideRow < 0) S.guideRow = delta > 0 ? 0 : H - 1;
  else S.guideRow = Math.max(0, Math.min(H - 1, S.guideRow + delta));
  savePlanProgress(); updatePlanBar(); draw();
}
$('rowPrev').onclick = () => stepGuideRow(-1);
$('rowNext').onclick = () => stepGuideRow(1);
$('rowDone').onclick = () => {
  if (!S.pix || S.guideRow < 0) return;
  if (S.doneRows.has(S.guideRow)) S.doneRows.delete(S.guideRow);
  else {
    S.doneRows.add(S.guideRow);
    // 打卡完成后自动跳到下一条未铺行
    for (let y = S.guideRow + 1; y < S.pix.H; y++) { if (!S.doneRows.has(y)) { S.guideRow = y; break; } }
  }
  savePlanProgress(); updatePlanBar(); draw();
};
$('rowClear').onclick = () => { S.guideRow = -1; savePlanProgress(); updatePlanBar(); $('hov').textContent = ''; draw(); };
$('planReset').onclick = () => {
  S.doneRows.clear(); S.focusSegDone.clear(); S.focusHlSeg = -1;
  S.guideRow = S.planMode === 'focus' ? -1 : -1;
  if (S.planMode === 'focus' && S.pix) ensureFocusRow();
  savePlanProgress(); updatePlanBar(); $('hov').textContent = ''; draw();
};

// ---- 画与统计 ----
const cv = $('cv');
function run(fast) {
  if (!S.img) return;
  S.pix = pixelate(); S.res = toTiles(S.pix, fast === true);
  if (S.hl && !S.res.some(p => p.id === S.hl) && !(S.overlay && S.overlay.some(o => o && o.p.id === S.hl))) S.hl = null;
  $('workspace').classList.remove('is-empty');
  $('empty').hidden = true; cv.hidden = false;
  const gN = gameN();
  $('sizeHint').textContent = $('gameView').checked && S.pix.W > gN
    ? `超过一屏宽（${gN} 格），游戏里需拖动看`
    : $('gameView').checked && S.pix.W < gN * 0.35
    ? `占一屏约 ${Math.round(S.pix.W / gN * 100)}%，可适当加大格数`
    : isSmallGrid(S.pix.W, S.pix.H)
    ? '小图清晰增强已开启'
    : '自动锁定比例';
  syncPlanProgress();
  updateStageClasses();
  draw(); stats(); syncMobTop();
  if (typeof syncDesktopBlueprint === 'function') syncDesktopBlueprint();
}
function codeFor(i) {
  const L = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  if (i < L.length) return L[i];
  const n = i - L.length;
  return L[Math.floor(n / L.length) % L.length] + L[n % L.length];
}
function codes() {
  const cnt = new Map();
  S.res.forEach(p => cnt.set(p, (cnt.get(p) || 0) + 1));
  if (S.overlay) S.overlay.forEach(o => { if (o) cnt.set(o.p, (cnt.get(o.p) || 0) + 1); });
  const arr = [...cnt.entries()].sort((a, b) => (a[0].kind === 'grass') - (b[0].kind === 'grass') || b[1] - a[1]);
  return arr.map(([p, n], i) => ({ p, n, c: p.kind === 'grass' ? '·' : codeFor(i) }));
}
function hlTip() {
  if (!S.hl) return '';
  const p = PAL.find(x => x.id === S.hl);
  return p ? `当前高亮：${p.name}（再次点击材料清单可取消）` : '';
}
function isPureFlower(C) {
  const used = C.filter(c => c.p.kind !== 'grass');
  return used.length > 0 && used.every(c => c.p.kind === 'flower' || (c.p.kind === 'custom' && c.p.style !== 'block'));
}
function stats() {
  const C = codes(), used = C.filter(c => c.p.kind !== 'grass'), laid = used.reduce((s, c) => s + c.n, 0);
  const ovCnt = S.overlay ? S.overlay.reduce((s, o) => s + (o ? 1 : 0), 0) : 0;
  const ovHtml = ovCnt ? `<span>含绿茵印花 <strong>${ovCnt}</strong> 块</span>` : '';
  const flOnly = !ovCnt && isPureFlower(C);
  $('stats').innerHTML = `<span>尺寸 <strong>${S.pix.W} × ${S.pix.H}</strong> 格</span><span>${flOnly ? '要种' : '要铺'} <strong>${laid}</strong> ${flOnly ? '朵' : '块'}</span><span>用到 <strong>${used.length}</strong> ${flOnly ? '种花' : '种路面'}</span>${ovHtml}`;
  $('list').innerHTML = C.map(c => `<button type="button" data-hl="${c.p.id}" class="${S.hl === c.p.id ? 'on' : ''}" title="点击高亮「${c.p.name}」的位置"><i>${c.c}</i><img src="${c.p.tex}" alt=""><span>${c.p.name} × ${c.n}</span></button>`).join('');
}
$('list').onclick = e => {
  const b = e.target.closest('button[data-hl]'); if (!b) return;
  const id = b.dataset.hl;
  S.hl = S.hl === id ? null : id;
  [...$('list').children].forEach(el => el.classList.toggle('on', el.dataset.hl === S.hl));
  $('hov').textContent = S.hl ? hlTip() : (S.tool ? TOOL_TIP[S.tool] : '');
  if (S.img) draw();
};

function drawGridLines(g, W, H, ts) {
  for (let x = 0; x <= W; x++) {
    g.strokeStyle = x % 5 ? 'rgba(0,0,0,.22)' : 'rgba(0,0,0,.62)';
    g.lineWidth = x % 5 ? 1 : 2;
    g.beginPath(); g.moveTo(x * ts + 0.5, 0); g.lineTo(x * ts + 0.5, H * ts); g.stroke();
  }
  for (let y = 0; y <= H; y++) {
    g.strokeStyle = y % 5 ? 'rgba(0,0,0,.22)' : 'rgba(0,0,0,.62)';
    g.lineWidth = y % 5 ? 1 : 2;
    g.beginPath(); g.moveTo(0, y * ts + 0.5); g.lineTo(W * ts, y * ts + 0.5); g.stroke();
  }
}

function drawMinimap() {
  const box = $('minimap');
  if (!S.img || !S.pix || !S.res || !$('mini').checked || (S.view !== 'tile' && S.view !== 'pix')) {
    box.hidden = true; return;
  }
  box.hidden = false;
  const { W, H } = S.pix, maxS = 104, sc = Math.min(maxS / W, maxS / H);
  const mw = Math.max(24, Math.round(W * sc)), mh = Math.max(24, Math.round(H * sc));
  const mcv = $('mcv'); mcv.width = mw; mcv.height = mh;
  const tmp = document.createElement('canvas'); tmp.width = W; tmp.height = H;
  const tg = tmp.getContext('2d'), id = tg.createImageData(W, H);
  S.res.forEach((p, i) => {
    const ov = S.overlay && S.overlay[i];
    if (ov) {
      id.data.set([
        Math.round(p.rgb[0] * 0.35 + 240 * 0.65),
        Math.round(p.rgb[1] * 0.35 + 245 * 0.65),
        Math.round(p.rgb[2] * 0.35 + 248 * 0.65), 255
      ], i * 4);
    } else {
      id.data.set([p.rgb[0], p.rgb[1], p.rgb[2], 255], i * 4);
    }
  });
  tg.putImageData(id, 0, 0);
  const mg = mcv.getContext('2d');
  mg.imageSmoothingEnabled = true; mg.imageSmoothingQuality = 'high';
  mg.drawImage(tmp, 0, 0, mw, mh);
}

// 按游戏里绿茵场白线印花的真实几何形状叠加绘制白线（直线 / 弧线 / 倒角 / T字 / 十字）
function drawFieldStroke(g, X, Y, ts, ov, forPlan) {
  const h = ts / 2, lw = Math.max(1.5, ts * (forPlan ? 0.16 : 0.175));
  g.save();
  g.beginPath(); g.rect(X, Y, ts, ts); g.clip();
  g.translate(X + h, Y + h);
  if (ov.rot) g.rotate(ov.rot * Math.PI / 180);
  const path = () => {
    g.beginPath();
    if (ov.kind === 'line') { g.moveTo(0, -h); g.lineTo(0, h); }
    else if (ov.kind === 'arc') { g.arc(h, h, h, Math.PI, Math.PI * 1.5); }
    else if (ov.kind === 'corner') { g.moveTo(0, h); g.arcTo(0, 0, h, 0, h * 0.34); g.lineTo(h, 0); }
    else if (ov.kind === 'junction') { g.moveTo(0, -h); g.lineTo(0, h); g.moveTo(0, 0); g.lineTo(h, 0); }
    else if (ov.kind === 'cross') { g.moveTo(0, -h); g.lineTo(0, h); g.moveTo(-h, 0); g.lineTo(h, 0); }
  };
  g.lineCap = 'butt'; g.lineJoin = 'round';
  // 极淡底边描边让白线在浅色沙土/石砖与施工图上都清晰利落
  path();
  g.strokeStyle = forPlan ? 'rgba(22,36,24,0.62)' : 'rgba(28,44,32,0.22)';
  g.lineWidth = lw + Math.max(1.2, ts * (forPlan ? 0.08 : 0.04));
  g.stroke();
  path();
  g.strokeStyle = forPlan ? '#ffffff' : 'rgba(239,246,251,0.95)';
  g.lineWidth = lw;
  g.stroke();
  g.restore();
}

// 游戏里大多数路面每格就是一块完整的图案（棋格路每格一个圆圈加一圈框）；
// 少数路面（柏油路、花径砖路……）连成一片时只在整片外圈长一条边：中间铺 inner，哪一边挨着别的东西，就从图标上取那一边的边盖上去；
// 拼花类/海浪类路面则按世界坐标每 span×span 格（如 2.5×2.5 格）无缝循环一整张贴图，用 repeat pattern 按格子裁切还原实铺效果。
const EDGE_F = 0.2;
function drawTiles(g, W, H, ts) {
  const res = S.res;
  g.imageSmoothingEnabled = true;
  const pats = {};
  const hasMatrix = typeof DOMMatrix === 'function';
  res.forEach((p, i) => {
    const x = (i % W) * ts, y = ((i / W) | 0) * ts;
    const tImg = p.span && TILE_TEX[p.id];
    if (tImg && tImg.complete && tImg.naturalWidth) {
      let pat = pats[p.id];
      if (pat === undefined) {
        pat = g.createPattern(tImg, 'repeat');
        if (pat && pat.setTransform && hasMatrix) {
          const sx = (ts * p.span) / tImg.naturalWidth;
          const sy = (ts * p.span) / tImg.naturalHeight;
          pat.setTransform(new DOMMatrix().scale(sx, sy));
        } else {
          pat = null;
        }
        pats[p.id] = pat;
      }
      if (pat) {
        g.fillStyle = pat;
        g.fillRect(x, y, ts, ts);
        return;
      }
    }
    g.drawImage((p.edge && INNER[p.id]) || TEX[p.id], x, y, ts, ts);
  });
  const db = ts * EDGE_F;
  res.forEach((p, i) => {
    if (!p.edge) return;
    const ic = TEX[p.id];
    if (!ic || !ic.complete || !ic.naturalWidth) return;
    const x = i % W, y = (i / W) | 0, X = x * ts, Y = y * ts;
    const s = ic.naturalWidth, sb = s * EDGE_F;
    const same = (dx, dy) => { const nx = x + dx, ny = y + dy; return nx >= 0 && ny >= 0 && nx < W && ny < H && res[ny * W + nx] === p; };
    const t = !same(0, -1), b = !same(0, 1), l = !same(-1, 0), r = !same(1, 0);
    const piece = (sx, sy, sw, sh, dx, dy, dw, dh) => g.drawImage(ic, sx, sy, sw, sh, dx, dy, dw, dh);
    if (t) piece(sb, 0, s - 2 * sb, sb, X + db, Y, ts - 2 * db, db);
    if (b) piece(sb, s - sb, s - 2 * sb, sb, X + db, Y + ts - db, ts - 2 * db, db);
    if (l) piece(0, sb, sb, s - 2 * sb, X, Y + db, db, ts - 2 * db);
    if (r) piece(s - sb, sb, sb, s - 2 * sb, X + ts - db, Y + db, db, ts - 2 * db);
    // 四个角：两边都是外圈用图标的角；只有一边是外圈就接那一边的边；都不是但斜对角不同，补一个小内角
    for (const [cx, cy, v, h] of [[0, 0, t, l], [1, 0, t, r], [0, 1, b, l], [1, 1, b, r]]) {
      const dx = X + cx * (ts - db), dy = Y + cy * (ts - db);
      const sxCorner = cx * (s - sb), syCorner = cy * (s - sb);
      if (v && h) piece(sxCorner, syCorner, sb, sb, dx, dy, db, db);
      else if (v) piece(sb, syCorner, sb, sb, dx, dy, db, db);
      else if (h) piece(sxCorner, sb, sb, sb, dx, dy, db, db);
      else if (!same(cx ? 1 : -1, cy ? 1 : -1)) piece(sxCorner, syCorner, sb, sb, dx, dy, db, db);
    }
  });
  if (S.overlay) {
    S.overlay.forEach((ov, i) => {
      if (ov) drawFieldStroke(g, (i % W) * ts, ((i / W) | 0) * ts, ts, ov, false);
    });
  }
}

function draw() {
  const z = +$('zm').value;
  if (S.view === 'orig') { $('zv').textContent = '原图'; drawMinimap(); drawOrig(); return; }
  const { W, H } = S.pix;
  if (S.comparing) {
    const c = cropBox();
    const dispW = S.view === 'plan' ? Math.max(240, Math.round(Math.min(Math.max(W * Math.max(14, Math.min(30, Math.floor(2400 / W))), 560) + 88, 1200) * z / 8)) : W * z;
    const ew = S.rot % 180 ? c.h : c.w, eh = S.rot % 180 ? c.w : c.h;
    const sc = Math.min(1, 1100 / Math.max(ew, eh));
    cv.width = Math.max(1, Math.round(ew * sc)); cv.height = Math.max(1, Math.round(eh * sc));
    drawTransformedSource(cv.getContext('2d'), c, cv.width, cv.height);
    cv.style.width = dispW + 'px'; cv.style.height = 'auto';
    $('zv').textContent = '原图对比';
    drawMinimap();
    return;
  }
  if (S.view === 'plan') {
    if (S.planMode === 'focus') {
      drawMinimap();
      renderFocusMode();
      return;
    }
    const c = renderPlan(S.hl, { guideRow: S.guideRow, doneRows: S.doneRows });
    cv.width = c.width; cv.height = c.height;
    cv.getContext('2d').drawImage(c, 0, 0);
    const baseW = Math.min(c.width, 1200);
    cv.style.width = Math.max(240, Math.round(baseW * z / 8)) + 'px';
    cv.style.height = 'auto';
    $('zv').textContent = Math.round(z / 8 * 100) + '%';
    drawMinimap();
    return;
  }
  $('zv').textContent = z + ' 倍';
  const showGrid = $('grid').checked;
  if (S.view === 'pix') {
    const ts = showGrid ? (W * H > 12000 ? 8 : 16) : 1;
    cv.width = W * ts; cv.height = H * ts;
    const g = cv.getContext('2d');
    const isLine = S.mode === 'line' && S.lineMask;
    if (ts === 1) {
      const id = g.createImageData(W, H);
      S.pix.px.forEach((p, i) => {
        if (isLine) {
          const onLine = S.lineMask[i] && !(S.mask && S.mask[i] === 1);
          const e = !onLine && S.pix.empty[i];
          id.data.set(e ? [0, 0, 0, 0] : (onLine ? [30, 34, 38, 255] : [245, 248, 243, 255]), i * 4);
        } else {
          const e = S.pix.empty[i];
          id.data.set(e ? [0, 0, 0, 0] : [...p.rgb.map(Math.round), 255], i * 4);
        }
      });
      g.putImageData(id, 0, 0);
    } else {
      g.clearRect(0, 0, cv.width, cv.height);
      S.pix.px.forEach((p, i) => {
        if (isLine) {
          const onLine = S.lineMask[i] && !(S.mask && S.mask[i] === 1);
          if (!onLine && S.pix.empty[i]) return;
          g.fillStyle = onLine ? 'rgb(30,34,38)' : 'rgb(245,248,243)';
        } else {
          if (S.pix.empty[i]) return;
          g.fillStyle = `rgb(${p.rgb.map(Math.round)})`;
        }
        g.fillRect((i % W) * ts, ((i / W) | 0) * ts, ts, ts);
      });
      drawGridLines(g, W, H, ts);
    }
  } else {
    const ts = W * H > 12000 ? 16 : 32;
    cv.width = W * ts; cv.height = H * ts;
    const g = cv.getContext('2d');
    drawTiles(g, W, H, ts);
    if (S.hl) {
      const matchHl = (p, i) => p.id === S.hl || (S.overlay && S.overlay[i] && S.overlay[i].p.id === S.hl);
      g.fillStyle = 'rgba(0,0,0,0.62)';
      S.res.forEach((p, i) => { if (!matchHl(p, i)) g.fillRect((i % W) * ts, ((i / W) | 0) * ts, ts, ts); });
      g.strokeStyle = '#ffdf4d'; g.lineWidth = Math.max(1.5, ts / 12);
      S.res.forEach((p, i) => { if (matchHl(p, i)) g.strokeRect((i % W) * ts + 1, ((i / W) | 0) * ts + 1, ts - 2, ts - 2); });
    }
    if (showGrid) drawGridLines(g, W, H, ts);
  }
  if (S.view === 'tile' && $('gameView').checked) {
    const sw = $('stage').clientWidth || 800;
    cv.style.width = Math.max(W, Math.round(sw * W / gameN())) + 'px';
    $('zv').textContent = '';
  } else cv.style.width = W * z + 'px';
  cv.style.height = 'auto';
  drawMinimap();
}

// ---- 按住对比原图 ----
const startCmp = e => { if (!S.img || S.view === 'orig') return; e.preventDefault(); S.comparing = true; draw(); };
const endCmp = () => { if (!S.comparing) return; S.comparing = false; if (S.img) draw(); };
$('cmp').addEventListener('pointerdown', startCmp);
['pointerup', 'pointerleave', 'pointercancel'].forEach(ev => $('cmp').addEventListener(ev, endCmp));
$('cmp').addEventListener('keydown', e => { if (e.key === ' ' || e.key === 'Enter') startCmp(e); });
$('cmp').addEventListener('keyup', endCmp);

// ---- 原图 + 裁剪框 + 画布指针交互 ----
let drag = null;
function drawOrig() {
  const im = S.img, sc = Math.min(1, 1100 / im.naturalWidth);
  cv.width = Math.max(1, Math.round(im.naturalWidth * sc)); cv.height = Math.max(1, Math.round(im.naturalHeight * sc));
  cv.style.width = cv.width + 'px'; cv.style.height = 'auto';
  const g = cv.getContext('2d'); g.drawImage(im, 0, 0, cv.width, cv.height);
  const c = cropBox(); g.strokeStyle = '#e8665a'; g.lineWidth = 3; g.setLineDash([10, 6]); g.strokeRect(c.x * sc, c.y * sc, c.w * sc, c.h * sc);
  cv.dataset.sc = sc;
}
const pos = e => { const r = cv.getBoundingClientRect(), sc = +cv.dataset.sc; return [(e.clientX - r.left) * cv.width / r.width / sc, (e.clientY - r.top) * cv.height / r.height / sc]; };
let lastCell = -1;
function planRowAt(e) {
  if (!S.planGeo) return -1;
  const r = cv.getBoundingClientRect(), g = S.planGeo;
  const cy = (e.clientY - r.top) * g.ch / r.height;
  const y = Math.floor((cy - g.gy) / g.cs);
  return y < 0 || y >= g.H ? -1 : y;
}
cv.addEventListener('pointerdown', e => {
  if (e.button === 1 || (spaceDown && e.button === 0)) {
    e.preventDefault();
    panState = { x: e.clientX, y: e.clientY, sl: $('stage').scrollLeft, st: $('stage').scrollTop };
    $('stage').classList.add('panning'); cv.setPointerCapture(e.pointerId); return;
  }
  if (e.pointerType === 'mouse' && e.button !== 0) return;
  if (S.view === 'plan' && S.pix) {
    const y = planRowAt(e); if (y < 0) return;
    if ($('planClickDone').checked) {
      if (S.doneRows.has(y)) S.doneRows.delete(y); else S.doneRows.add(y);
    } else {
      S.guideRow = S.guideRow === y ? -1 : y;
    }
    savePlanProgress(); updatePlanBar(); draw(); return;
  }
  const canPaint = S.tool && S.pix && (S.view === 'tile' || (S.view === 'pix' && !TILE_TOOLS.has(S.tool)));
  if (canPaint) {
    const c = cellAt(e); if (c < 0) return;
    if (['brush', 'erase', 'restore'].includes(S.tool)) snap();
    painting = true; lastCell = c; cv.setPointerCapture(e.pointerId); paint(c, -1); return;
  }
  if (S.view !== 'orig') return;
  drag = pos(e); cv.setPointerCapture(e.pointerId);
});
cv.addEventListener('pointermove', e => {
  if (panState) {
    $('stage').scrollLeft = panState.sl - (e.clientX - panState.x);
    $('stage').scrollTop = panState.st - (e.clientY - panState.y);
    return;
  }
  if (painting) {
    const c = cellAt(e);
    if (['brush', 'erase', 'restore'].includes(S.tool) && c >= 0 && c !== lastCell) {
      const prev = lastCell; lastCell = c; paint(c, prev);
    }
    return;
  }
  if (!drag) { showHover(e); return; }
  const [x, y] = pos(e);
  S.crop = { x: Math.max(0, Math.min(x, drag[0])), y: Math.max(0, Math.min(y, drag[1])), w: Math.abs(x - drag[0]), h: Math.abs(y - drag[1]) };
  drawOrig();
});
function showHover(e) {
  if (!S.pix) return;
  if (S.view === 'plan') {
    const y = planRowAt(e);
    if (y >= 0) $('hov').textContent = rowSummary(y);
    return;
  }
  if (S.view !== 'pix' && S.view !== 'tile') return;
  const i = cellAt(e); if (i < 0) return;
  const p = S.res[i], ov = S.overlay && S.overlay[i];
  const ovTxt = ov ? ` + ${ov.p.name}（${ov.desc}）` : '';
  const extra = S.tool ? '　｜　' + TOOL_TIP[S.tool] : (S.hl ? '　｜　' + hlTip() : '');
  $('hov').textContent = `第 ${((i / S.pix.W) | 0) + 1} 行，第 ${i % S.pix.W + 1} 列：${p.name}${ovTxt}${S.over[i] >= 0 ? '（手动改过）' : ''}${extra}`;
}
function finishPointer() {
  if (panState) { panState = null; $('stage').classList.remove('panning'); return; }
  if (painting && ['erase', 'restore', 'wand'].includes(S.tool)) run();
  painting = false; lastCell = -1;
  if (!drag) return;
  drag = null;
  if (!S.crop || S.crop.w < 8 || S.crop.h < 8) S.crop = null;
  sizeFromRatio('w'); run();
}
cv.addEventListener('pointerup', finishPointer);
cv.addEventListener('pointercancel', finishPointer);

// ---- 施工图 ----
function renderPlan(hlId, planState) {
  const { W, H } = S.pix, C = codes(), code = new Map(C.map(c => [c.p, c.c]));
  const cs = Math.max(14, Math.min(30, Math.floor(2400 / W))), m = 44;
  const gridW = W * cs, innerW = Math.max(gridW, 560);
  const gx = m + Math.floor((innerW - gridW) / 2);
  const cols = Math.max(1, Math.min(4, Math.floor(innerW / 240)));
  const legendRows = Math.ceil(C.length / cols);
  const c = document.createElement('canvas');
  c.width = innerW + m * 2;
  c.height = H * cs + m * 2 + 40 + legendRows * 44 + 40;
  if (planState) S.planGeo = { gx, gy: 40 + m, cs, W, H, cw: c.width, ch: c.height };
  const g = c.getContext('2d');
  g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = '#1d2a1a'; g.font = 'bold 20px "Microsoft YaHei",sans-serif';
  const planTitle = (!S.overlay && isPureFlower(C)) ? '花海种植施工图' : '地砖画施工图';
  g.fillText(`${planTitle}  ${W}×${H} 格（上方是北）`, m, 28);
  g.translate(0, 40);
  const doneRows = planState?.doneRows, guideRow = planState ? planState.guideRow : -1;
  S.res.forEach((p, i) => {
    const row = (i / W) | 0, x = gx + (i % W) * cs, y = m + row * cs;
    const ov = S.overlay && S.overlay[i];
    g.fillStyle = `rgb(${p.rgb})`; g.fillRect(x, y, cs, cs);
    const match = !hlId || p.id === hlId || (ov && ov.p.id === hlId);
    const dimmed = !match || (doneRows && doneRows.has(row));
    if (dimmed) { g.fillStyle = 'rgba(255,255,255,0.74)'; g.fillRect(x, y, cs, cs); }
    if (ov) {
      drawFieldStroke(g, x, y, cs, ov, true);
      if (dimmed) { g.fillStyle = 'rgba(255,255,255,0.6)'; g.fillRect(x, y, cs, cs); }
    }
    if (p.kind !== 'grass' && !ov) {
      const sym = code.get(p);
      const lum = .3 * p.rgb[0] + .59 * p.rgb[1] + .11 * p.rgb[2];
      g.fillStyle = dimmed ? 'rgba(0,0,0,.20)' : (lum > 140 ? 'rgba(20,30,18,0.68)' : 'rgba(255,255,255,0.92)');
      const fz = Math.max(8, Math.floor(cs * (sym.length > 1 ? .42 : .54)));
      g.font = `bold ${fz}px sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle';
      g.fillText(sym, x + cs / 2, y + cs / 2 + 0.5);
    } else if (p.kind !== 'grass' && ov && cs >= 20) {
      // 有白线叠加且格子够大时，在左上角标出底砖编号
      const sym = code.get(p);
      const lum = .3 * p.rgb[0] + .59 * p.rgb[1] + .11 * p.rgb[2];
      g.fillStyle = dimmed ? 'rgba(0,0,0,.2)' : (lum > 140 ? 'rgba(20,30,18,0.62)' : 'rgba(255,255,255,0.9)');
      g.font = `bold ${Math.max(7, Math.floor(cs * 0.32))}px sans-serif`;
      g.textAlign = 'left'; g.textBaseline = 'top';
      g.fillText(sym, x + 2, y + 1);
    }
  });
  g.textAlign = 'center'; g.textBaseline = 'middle';
  for (let i = 0; i <= W; i++) { g.strokeStyle = i % 5 ? 'rgba(0,0,0,0.09)' : 'rgba(0,0,0,0.36)'; g.lineWidth = i % 5 ? 1 : 1.5; g.beginPath(); g.moveTo(gx + i * cs, m); g.lineTo(gx + i * cs, m + H * cs); g.stroke(); }
  for (let j = 0; j <= H; j++) { g.strokeStyle = j % 5 ? 'rgba(0,0,0,0.09)' : 'rgba(0,0,0,0.36)'; g.lineWidth = j % 5 ? 1 : 1.5; g.beginPath(); g.moveTo(gx, m + j * cs); g.lineTo(gx + gridW, m + j * cs); g.stroke(); }
  g.font = `${Math.min(13, Math.max(9, cs * .6))}px sans-serif`;
  g.fillStyle = '#333';
  for (let i = 0; i < W; i++) if (cs >= 20 || (i + 1) % 5 === 0 || i === 0) { g.fillText(i + 1, gx + i * cs + cs / 2, m - 10); g.fillText(i + 1, gx + i * cs + cs / 2, m + H * cs + 12); }
  for (let j = 0; j < H; j++) {
    const isDone = doneRows && doneRows.has(j);
    if (isDone || cs >= 20 || (j + 1) % 5 === 0 || j === 0 || j === guideRow) {
      g.fillStyle = isDone ? '#2f6b2a' : (j === guideRow ? '#e8665a' : '#333');
      const lbl = isDone ? '✓' : String(j + 1);
      g.fillText(lbl, gx - 16, m + j * cs + cs / 2);
      g.fillText(lbl, gx + gridW + 16, m + j * cs + cs / 2);
    }
  }
  if (guideRow >= 0 && guideRow < H) {
    const ry = m + guideRow * cs;
    g.fillStyle = 'rgba(0,0,0,0.22)';
    if (guideRow > 0) g.fillRect(gx, m, gridW, guideRow * cs);
    if (guideRow < H - 1) g.fillRect(gx, ry + cs, gridW, (H - 1 - guideRow) * cs);
    g.strokeStyle = '#e8665a'; g.lineWidth = 3;
    g.strokeRect(gx - 28, ry, gridW + 56, cs);
  }
  g.textAlign = 'left'; g.textBaseline = 'middle';
  const ly = m * 2 + H * cs + 14, colW = innerW / cols;
  C.forEach((it, i) => {
    const x = m + (i % cols) * colW, y = ly + ((i / cols) | 0) * 44;
    if (hlId && it.p.id === hlId) { g.fillStyle = 'rgba(127,191,77,.25)'; g.fillRect(x - 4, y - 4, colW - 8, 40); }
    g.drawImage(TEX[it.p.id], x, y, 32, 32);
    g.fillStyle = '#1d2a1a'; g.font = 'bold 16px sans-serif'; g.fillText(it.c, x + 38, y + 16);
    g.font = '15px "Microsoft YaHei",sans-serif'; g.fillText(`${it.p.name} × ${it.n}`, x + 64, y + 16);
  });
  return c;
}

// ---- 视图切换、缩放 ----
$('tabs').onclick = e => {
  const b = e.target.closest('button[data-v]'); if (!b) return;
  const v = b.dataset.v; S.view = v;
  [...$('tabs').children].forEach(el => el.classList.toggle('on', el.dataset.v === v));
  updateStageClasses();
  if (v !== 'plan') $('hov').textContent = S.tool ? TOOL_TIP[S.tool] : (S.hl ? hlTip() : '');
  if (S.img) { updatePlanBar(); draw(); }
};
$('zm').oninput = () => { if ($('gameView').checked) { $('gameView').checked = false; syncGameView(); } S.img && draw(); };

// ---- 游戏视角：按游戏里拉到最远时一屏能看到的格数显示 ----
const gameN = () => Math.max(10, Math.min(300, Math.round(+$('gvN').value) || 140));
function syncGameView() {
  $('gvBox').hidden = !$('gameView').checked;
  lsSet('pt_gameView', $('gameView').checked ? '1' : null);
}
$('gvN').value = Math.max(10, Math.min(300, +lsGet('pt_gameN') || 140));
$('gameView').checked = lsGet('pt_gameView') === '1';
syncGameView();
const setGameN = v => { $('gvN').value = Math.max(10, Math.min(300, v)); lsSet('pt_gameN', String(gameN())); if (S.img) run(true); };
$('gvN').onchange = () => setGameN(gameN());
$('gvMinus').onclick = () => setGameN(gameN() - 10);
$('gvPlus').onclick = () => setGameN(gameN() + 10);
$('gameView').onchange = () => {
  syncGameView();
  if ($('gameView').checked && S.view !== 'tile') $('tabs').querySelector('[data-v=tile]').click();
  else if (S.img) run(true);
};
window.addEventListener('resize', () => { if (S.img && S.view === 'tile' && $('gameView').checked) draw(); });

// ---- 保存、弹窗与工程导出/导入 ----
let lastSaveUrl = null;
function closeModal() { $('modal').classList.remove('on'); }
$('mclose').onclick = closeModal;
$('modal').onclick = e => { if (e.target === $('modal')) closeModal(); };
async function save(canvas, name) {
  const blob = await new Promise(r => canvas.toBlob(r, 'image/png'));
  if (!blob) return;
  if (lastSaveUrl) URL.revokeObjectURL(lastSaveUrl);
  const url = lastSaveUrl = URL.createObjectURL(blob);
  const album = window.PP_ALBUM; // B 站 Toy 版才有：直接存进手机相册
  if (!album) try { const a = document.createElement('a'); a.href = url; a.download = name; document.body.append(a); a.click(); a.remove(); } catch {}
  $('mtitle').textContent = '长按或右键图片保存';
  $('msub').textContent = '已尝试自动下载；若未触发，可长按或右键下方图片保存';
  $('mimg').src = url; $('mimg').hidden = false; $('mtxt').hidden = true; $('modal').classList.add('on');
  if (!album) return;
  $('msub').textContent = '正在存到相册……';
  if (await album(canvas)) { $('mtitle').textContent = '图片已保存'; $('msub').textContent = '已存到手机相册'; }
  else {
    try { const a = document.createElement('a'); a.href = url; a.download = name; document.body.append(a); a.click(); a.remove(); } catch {}
    $('msub').textContent = '手机上长按图片保存；电脑上会自动下载，没反应就点右键另存';
  }
}
function tileCanvas(size) {
  const { W, H } = S.pix, c = document.createElement('canvas'); c.width = W * size; c.height = H * size;
  drawTiles(c.getContext('2d'), W, H, size);
  return c;
}
$('dlPlan').onclick = () => S.img && save(renderPlan(null, null), '地砖画施工图.png');
$('dlTile').onclick = () => { if (!S.img) return; const ts = S.pix.W * S.pix.H > 16000 ? 16 : 32; save(tileCanvas(ts), '地砖画效果图.png'); };
$('dlPix').onclick = () => {
  if (!S.img) return;
  const { W, H } = S.pix, c = document.createElement('canvas'), s = Math.max(4, Math.floor(1200 / W));
  c.width = W * s; c.height = H * s;
  const g = c.getContext('2d'), isLine = S.mode === 'line' && S.lineMask;
  S.pix.px.forEach((p, i) => {
    if (isLine) {
      const onLine = S.lineMask[i] && !(S.mask && S.mask[i] === 1);
      if (!onLine && S.pix.empty[i]) return;
      g.fillStyle = onLine ? 'rgb(30,34,38)' : 'rgb(245,248,243)';
    } else {
      if (S.pix.empty[i]) return;
      g.fillStyle = `rgb(${p.rgb.map(Math.round)})`;
    }
    g.fillRect((i % W) * s, ((i / W) | 0) * s, s, s);
  });
  save(c, isLine ? '线条画像素图.png' : '像素图.png');
};
$('copyList').onclick = async () => {
  if (!S.img) return;
  const t = `地砖画 ${S.pix.W}×${S.pix.H} 格\n` + codes().map(c => `${c.c} ${c.p.name} × ${c.n}`).join('\n');
  try { await navigator.clipboard.writeText(t); $('copyList').textContent = '已复制'; setTimeout(() => $('copyList').textContent = '复制材料清单', 1500); }
  catch {
    $('mtitle').textContent = '材料清单';
    $('msub').textContent = '请手动全选复制以下内容';
    $('mimg').hidden = true; $('mtxt').textContent = t; $('mtxt').hidden = false; $('modal').classList.add('on');
  }
};

// 工程保存与读取（含 RLE 压缩的手动编辑）
function rleEnc(arr) {
  const out = [];
  for (let i = 0; i < arr.length; ) {
    let j = i + 1; while (j < arr.length && arr[j] === arr[i]) j++;
    out.push(arr[i], j - i); i = j;
  }
  return out;
}
function rleDec(rle, out) {
  let k = 0;
  for (let i = 0; i < rle.length && k < out.length; i += 2) {
    const v = rle[i], n = rle[i + 1];
    for (let j = 0; j < n && k < out.length; j++) out[k++] = v;
  }
  return out;
}
$('saveProj').onclick = () => {
  if (!S.img || !S.pix) return;
  const c = document.createElement('canvas'); c.width = S.img.naturalWidth; c.height = S.img.naturalHeight;
  c.getContext('2d').drawImage(S.img, 0, 0);
  const proj = {
    v: 3, img: c.toDataURL('image/png'), crop: S.crop,
    w: S.pix.W, h: S.pix.H, k: +$('k').value, det: +$('det').value,
    bri: +$('bri').value, con: +$('con').value, sat: +$('sat').value,
    flipX: S.flipX, rot: S.rot,
    mode: S.mode, lineSrc: S.lineSrc, lineSens: +$('lineSens').value,
    lineThick: S.lineThick, lineClean: $('lineClean').checked,
    lineStyle: S.lineStyle, fieldCorner: S.fieldCorner, fieldBase: S.fieldBase,
    lineTile: S.lineTile, lineFill: S.lineFill, fieldFloor: S.fieldFloor,
    matMode: S.matMode, custom: CUSTOM.slice(),
    groundKey: S.groundKey, groundRgb: S.groundRgb.slice(),
    gamut: $('gamut').checked, sepTone: $('sepTone').checked, lineart: $('lineart').checked,
    clean: $('clean').checked, clear: $('clear').checked,
    outline: $('outline') ? $('outline').checked : false,
    smallOpt: $('smallOpt') ? $('smallOpt').checked : true,
    dither: $('dither').checked, grass: $('grass').checked,
    bg: $('bg').checked, tol: +$('tol').value,
    on: [...S.on], mask: rleEnc(S.mask), over: rleEnc(S.over),
    blueprint: buildBlueprintPayload()
  };
  const blob = new Blob([JSON.stringify(proj)], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a'); a.href = url; a.download = '地砖画工程.json'; document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
};
$('loadProj').onclick = () => $('projFile').click();
$('projFile').onchange = async e => {
  const f = e.target.files[0]; e.target.value = '';
  if (!f) return;
  try {
    const proj = JSON.parse(await f.text());
    if (!proj || typeof proj.img !== 'string' || !proj.img.startsWith('data:image/')) throw new Error('无效工程文件');
    enterProject();
    $('w').value = Math.max(1, Math.min(MAX_DIM, proj.w | 0 || 48));
    $('h').value = Math.max(1, Math.min(MAX_DIM, proj.h | 0 || 48));
    $('k').value = proj.k ?? 10; $('kv').textContent = $('k').value;
    $('det').value = proj.det ?? 50; $('detv').textContent = $('det').value;
    syncTolValue(proj.tol ?? 13);
    $('bri').value = proj.bri ?? 0; $('briv').textContent = $('bri').value;
    $('con').value = proj.con ?? 0; $('conv').textContent = $('con').value;
    $('sat').value = proj.sat ?? 0; $('satv').textContent = $('sat').value;
    S.flipX = !!proj.flipX; $('flipX').classList.toggle('on', S.flipX);
    S.rot = [0, 90, 180, 270].includes(proj.rot) ? proj.rot : 0;
    $('rot90').textContent = S.rot ? `旋转 ${S.rot}°` : '旋转 90°';
    if (Array.isArray(proj.custom)) {
      CUSTOM.length = 0;
      proj.custom.forEach(x => {
        if (x && typeof x.id === 'string' && typeof x.name === 'string' && Array.isArray(x.rgb) && x.rgb.length === 3) {
          CUSTOM.push({ id: x.id, name: x.name.slice(0, 16), rgb: x.rgb.map(Number), style: x.style === 'block' ? 'block' : 'flower' });
        }
      });
      saveCustom(); rebuildCustomPal();
    }
    if (proj.groundKey) setGround(proj.groundKey, Array.isArray(proj.groundRgb) ? proj.groundRgb : null);
    S.matMode = ['road', 'flower', 'mix'].includes(proj.matMode) ? proj.matMode : 'road';
    S.mode = proj.mode === 'line' ? 'line' : 'color';
    S.lineSrc = ['auto', 'ink', 'edge'].includes(proj.lineSrc) ? proj.lineSrc : 'auto';
    $('lineSens').value = proj.lineSens ?? 50; $('lineSensV').textContent = $('lineSens').value;
    S.lineThick = [1, 2, 3].includes(proj.lineThick) ? proj.lineThick : 1;
    $('lineClean').checked = proj.lineClean !== false;
    S.lineStyle = proj.lineStyle === 'field' ? 'field' : 'road';
    S.fieldCorner = proj.fieldCorner === 'corner' ? 'corner' : 'arc';
    S.fieldBase = proj.fieldBase === 'color' ? 'color' : 'solid';
    if (proj.lineTile && PAL.some(p => p.id === proj.lineTile && p.kind !== 'grass')) S.lineTile = proj.lineTile;
    if (proj.lineFill && PAL.some(p => p.id === proj.lineFill)) S.lineFill = proj.lineFill;
    if (proj.fieldFloor && PAL.some(p => p.id === proj.fieldFloor)) S.fieldFloor = proj.fieldFloor;
    syncLineUI();
    $('gamut').checked = proj.gamut !== false;
    $('sepTone').checked = proj.sepTone !== false;
    $('lineart').checked = proj.lineart !== false;
    $('clean').checked = proj.clean !== false;
    $('clear').checked = !!proj.clear;
    if ($('outline')) $('outline').checked = !!proj.outline;
    if ($('smallOpt')) $('smallOpt').checked = proj.smallOpt !== false;
    $('dither').checked = !!proj.dither;
    $('grass').checked = !!proj.grass;
    $('bg').checked = proj.bg !== false;
    syncBgTolUI();
    if (Array.isArray(proj.on)) { S.on = new Set(proj.on.filter(isValidPalId)); savePal(); refreshPalettePickers(); }
    loadImageUrl(proj.img, false, () => {
      S.crop = proj.crop || null;
      const W = +$('w').value, H = +$('h').value;
      S.maskKey = [W, H, S.imgId, JSON.stringify(S.crop), S.flipX, S.rot].join('|');
      S.mask = rleDec(proj.mask || [], new Uint8Array(W * H));
      S.over = rleDec(proj.over || [], new Int16Array(W * H).fill(-1));
      S.hist = []; S.redo = []; updateUndoUI();
      run();
    });
  } catch {
    $('hov').textContent = '工程文件读取失败，请确认选择了正确的 .json 文件';
  }
};

// ---- 桌面端（Tauri）游戏内蓝图悬浮窗桥接 ----
// 16×16 的贴图颜色，桌面端靠它认出地上铺的是哪种砖。会长边的路面取中间那块，跨格拼花路面取实铺循环整图
const pxCache = new Map();
function tilePx(p) {
  if (pxCache.has(p.id)) return pxCache.get(p.id);
  const im = [INNER[p.id], TILE_TEX[p.id], TEX[p.id]].find(i => i && i.complete && i.naturalWidth);
  if (!im) return [];
  const c = document.createElement('canvas'); c.width = c.height = 16;
  const g = c.getContext('2d', { willReadFrequently: true });
  g.imageSmoothingQuality = 'high';
  g.fillStyle = rgbHex(p.rgb); g.fillRect(0, 0, 16, 16);
  g.drawImage(im, 0, 0, 16, 16);
  const d = g.getImageData(0, 0, 16, 16).data, out = [];
  for (let i = 0; i < d.length; i += 4) out.push(d[i], d[i + 1], d[i + 2]);
  pxCache.set(p.id, out);
  return out;
}
// 印花按游戏里的朝向画成透明底小图，悬浮蓝图直接贴
const stampCache = new Map();
function stampTex(o) {
  const k = o.kind + '|' + (o.rot || 0);
  if (!stampCache.has(k)) {
    const c = document.createElement('canvas'); c.width = c.height = 64;
    drawFieldStroke(c.getContext('2d'), 0, 0, 64, o, true);
    stampCache.set(k, c.toDataURL('image/png'));
  }
  return stampCache.get(k);
}
function buildBlueprintPayload() {
  if (!S.pix || !S.res) return null;
  const { W, H } = S.pix;
  const used = codes().filter(c => c.p.kind !== 'grass');
  const item = (p, code, count) => ({
    id: p.id, code, name: p.name, rgb: p.rgb.map(v => Math.round(v)),
    kind: p.kind || 'road', count, px: tilePx(p), tex: p.tex
  });
  const idxMap = new Map(used.map((c, i) => [c.p, i]));
  const palette = used.map(c => item(c.p, c.c, c.n));
  const cells = S.res.map(p => p.kind !== 'grass' && idxMap.has(p) ? idxMap.get(p) : -1);
  const stamps = S.overlay && S.overlay.some(Boolean)
    ? S.overlay.map(o => o ? { code: idxMap.has(o.p) ? palette[idxMap.get(o.p)].code : '·', name: o.p.name, rot: o.rot || 0, tex: stampTex(o) } : null)
    : null;
  const others = PAL.filter(p => p.kind === 'road' && !idxMap.has(p)).map(p => ({ ...item(p, '', 0), tex: '' }));
  return { v: 1, w: W, h: H, ground_rgb: S.groundRgb.map(v => Math.round(v)), palette, cells: Array.from(cells), stamps, others };
}
window.__PP_BUILD_BLUEPRINT = buildBlueprintPayload;

const IS_DESKTOP = !!(window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function');
let desktopOverlayActive = false;
function tauriInvoke(cmd, args) {
  if (!IS_DESKTOP) return Promise.resolve(null);
  return window.__TAURI_INTERNALS__.invoke(cmd, args || {});
}
let syncTimer;
function syncDesktopBlueprint() {
  if (!IS_DESKTOP || !desktopOverlayActive) return;
  clearTimeout(syncTimer);
  syncTimer = setTimeout(() => {
    const bp = buildBlueprintPayload();
    if (bp) tauriInvoke('sync_overlay_blueprint', { blueprint: bp }).catch(() => {});
  }, 250);
}
if (IS_DESKTOP) {
  const btns = [$('openOverlayBtn'), $('hdrOverlayBtn')];
  btns.forEach(b => { b.hidden = false; });
  const fail = err => {
    desktopOverlayActive = false;
    showUpMsg('打开游戏蓝图失败：' + (err && err.message ? err.message : String(err)), false);
  };
  const launch = async () => {
    // 贴图没加载完就认不准砖，等它们都好
    await Promise.all([...Object.values(TEX), ...Object.values(INNER), ...Object.values(TILE_TEX)].map(i => i.complete ? null : i.decode().catch(() => null)));
    const bp = buildBlueprintPayload();
    if (!bp) { showUpMsg('请先选一张图片，或点「用示例图体验」，再开启游戏蓝图', false); return; }
    try { await tauriInvoke('open_overlay', { blueprint: bp }); desktopOverlayActive = true; } catch (err) { fail(err); }
  };
  btns.forEach(b => { b.onclick = launch; });
  // 上次铺到一半的，不用重新选图就能接着铺
  const resumeBtn = $('resumeOverlayBtn');
  const refreshResume = () => tauriInvoke('saved_progress').then(s => {
    resumeBtn.hidden = !s;
    if (!s) return;
    const ago = s.minutes < 2 ? '刚刚' : s.minutes < 60 ? `${s.minutes} 分钟前` : s.minutes < 1440 ? `${Math.floor(s.minutes / 60)} 小时前` : `${Math.floor(s.minutes / 1440)} 天前`;
    resumeBtn.textContent = s.terrain ? `继续上次的地形（改好 ${s.correct}/${s.total} 格，${ago}）` : `继续上次的铺砖（${s.w}×${s.h}，铺了 ${s.correct}/${s.total} 块，${ago}）`;
  }).catch(() => { resumeBtn.hidden = true; });
  resumeBtn.onclick = async () => {
    try { desktopOverlayActive = false; await tauriInvoke('resume_overlay'); } catch (err) { fail(err); }
  };
  addEventListener('focus', refreshResume);
  refreshResume();
/*site*/
  // 软件内更新：打开时悄悄看一眼，有新版才亮起来；点了才下载
  const upd = $('updBtn'), why = e => (e && e.message) || String(e);
  let here = '', next = '', notes = [], busy = false;
  const label = (t, tip) => { upd.textContent = t; upd.title = tip; upd.classList.toggle('new', !!next); upd.hidden = false; };
  const shortNote = s => { const a = Array.from(String(s)); return a.length > 42 ? a.slice(0, 41).join('') + '…' : s; };
  const look = async asked => {
    if (asked) label('正在检查…', '');
    try {
      const r = await tauriInvoke('check_update');
      if (!r) return;
      here = 'v' + r.here; next = r.version || ''; notes = Array.isArray(r.notes) ? r.notes.filter(Boolean).slice(0, 4) : [];
      if (next) {
        const tip = `现在是 ${here}。点一下自动下载（约 ${Math.round(r.size / 1048576)} MB）、换好、重新打开，铺砖进度不会丢` + (notes.length ? '\n\n新版内容：\n• ' + notes.map(shortNote).join('\n• ') : '');
        label(`更新到 v${next}`, tip);
      } else label(asked ? '已经是最新版' : here, '点一下检查有没有新版');
    } catch (e) { label(asked ? '检查失败，点我重试' : '检查更新', asked ? why(e) : '点一下检查有没有新版'); }
  };
  upd.onclick = async () => {
    if (busy) return;
    if (!next) return look(true);
    const noteText = notes.length ? `\n\nv${next} 更新内容：\n• ${notes.map(shortNote).join('\n• ')}` : '';
    if (S.img && !confirm(`更新完会重新打开软件，铺砖进度会留着。\n现在这张图还没保存工程的话，请先保存。${noteText}\n\n现在更新到 v${next} 吗？`)) return;
    busy = true; upd.textContent = '正在下载…';
    try { await tauriInvoke('install_update'); upd.textContent = '正在重新打开…'; }
    catch (e) {
      busy = false;
      const msg = why(e);
      label('更新失败，点我重试', msg);
      showUpMsg(`更新失败：${msg}。可以再点一次重试，或 `, false);
      [$('upMsg'), $('upMsgSide')].filter(Boolean).forEach(el => {
        const a = document.createElement('a');
        a.href = 'https://xbgd.shadowcary.com';
        a.target = '_blank'; a.rel = 'noopener';
        a.textContent = '去网页手动下载新版';
        a.style.cssText = 'color:inherit;text-decoration:underline;font-weight:700';
        el.appendChild(a);
      });
    }
  };
  const T = window.__TAURI__;
  if (T && T.event) T.event.listen('bp-update', e => { if (busy) upd.textContent = e.payload > 0 ? `正在下载 ${e.payload}%` : '正在重试下载…'; });
  look(false);
/*/site*/
}

// 离开页面前若有手动修改则提醒
const hasEdits = () => !!(S.mask && S.mask.some(Boolean)) || !!(S.over && S.over.some(v => v >= 0));
addEventListener('beforeunload', e => { if (S.img && hasEdits()) { e.preventDefault(); e.returnValue = ''; } });

