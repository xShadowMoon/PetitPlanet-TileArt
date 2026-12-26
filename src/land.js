// ---- 电脑版：谷地工坊蓝图投影。支持整岛存档（地形 + 物品）和区域蓝图包（petitmaker.blueprint）----
// 存档里每格写成 t1:层数（地）、t2:层数（水）、_（最低的一层：草地、沙滩和海都是它）；带 P 的是崖角的斜切角，真正的地面看后面的 B 几
const ITEMS_DB = (() => {
  const el = $('items');
  if (!el) return { items: {}, alias: {} };
  try { return JSON.parse(el.textContent); } catch { return { items: {}, alias: {} }; }
})();
const PAL_MAP = new Map(BASE_PAL.filter(p => p.kind !== 'grass').map(p => [p.id, p]));
const CAT_GROUP = {
  p: 'road', road: 'road',
  b: 'struct', g: 'struct', r: 'struct', a: 'struct',
  building: 'struct', bridge: 'struct', ramp: 'struct', facility: 'struct',
  f: 'decor', d: 'decor', o: 'decor', x: 'decor', u: 'decor', e: 'decor',
  furniture: 'decor', decoration: 'decor', outdoor: 'decor', fixture: 'decor', utility: 'decor', other: 'decor',
  t: 'plant', l: 'plant', v: 'plant', c: 'plant',
  tree: 'plant', flora: 'plant', greenery: 'plant', crop: 'plant',
};
const ITEM_GROUPS = [
  { key: 'struct', label: '建筑 / 桥 / 斜坡', color: '#f59e0b', rgb: [245, 158, 11] },
  { key: 'road', label: '路面 / 印花', color: '#0ea5e9', rgb: [14, 165, 233] },
  { key: 'decor', label: '家具与装饰', color: '#a855f7', rgb: [168, 85, 247] },
  { key: 'plant', label: '树 / 花 / 作物', color: '#22c55e', rgb: [34, 197, 94] },
];
const GROUP_RGB = Object.fromEntries(ITEM_GROUPS.map(g => [g.key, g.rgb]));

function decodeCellStr(str) {
  let s = '';
  for (const run of str.split(',')) {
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
  return s;
}
function decodeCellArr(arr) {
  let s = '';
  for (const c of arr) {
    if (!c) { s += '0'; continue; }
    if (typeof c === 'string') { s += decodeCellStr(c); continue; }
    const l = Math.max(0, Math.min(9, Math.round(Number(c.patchOnly ? (c.patchBase != null ? c.patchBase : 0) : c.rise) || 0)));
    s += c.type === 't2' ? String.fromCharCode(97 + l) : String(l);
  }
  return s;
}
function resolveCatalog(rawId, catalogInfo) {
  const id = (ITEMS_DB.alias && ITEMS_DB.alias[rawId]) || rawId;
  const info = catalogInfo && (catalogInfo[rawId] || catalogInfo[id]);
  const row = ITEMS_DB.items && ITEMS_DB.items[id];
  const pal = PAL_MAP.get(id);
  const name = (info && info.name) || (row && row[0]) || (pal && pal.name) || id;
  const cat = (info && info.category) || (row && row[1]) || (pal ? 'p' : 'd');
  const group = CAT_GROUP[cat] || 'decor';
  const bw = (info && +info.w > 0 ? +info.w : (row && row[2]) || 1);
  const bh = (info && +info.h > 0 ? +info.h : (row && row[3]) || 1);
  const isSpan = !!(row && row[4]);
  const tile = pal ? id : '';
  return { id, name, group, bw, bh, isSpan, tile };
}
function normalizeObjects(rawList, catalogInfo, wLimit, hLimit) {
  if (!Array.isArray(rawList)) return [];
  const out = [];
  for (const o of rawList) {
    if (!o || typeof o.catalogId !== 'string') continue;
    const x = Number(o.x), y = Number(o.y);
    if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
    const meta = resolveCatalog(o.catalogId, catalogInfo);
    const rot = (((Math.round(Number(o.rotation) || 0) % 360) + 360) % 360);
    let bw = meta.bw, bh = meta.bh;
    const span = Number(o.spanLength);
    if (meta.isSpan && Number.isFinite(span) && span > 0) bh = span;
    const swap = rot === 90 || rot === 270;
    const w = swap ? bh : bw, h = swap ? bw : bh;
    const rawLv = o.elevation != null ? Number(o.elevation) : (o.rise != null ? Number(o.rise) : 0);
    const lv = Math.max(0, Math.min(9, Number.isFinite(rawLv) ? Math.round(rawLv) : 0));
    if (wLimit && hLimit && (x < -1 || y < -1 || x > wLimit + 1 || y > hLimit + 1)) continue;
    const item = { id: meta.id, name: meta.name, group: meta.group, x, y, w, h, lv, rot };
    if (meta.tile) item.tile = meta.tile;
    out.push(item);
  }
  return out;
}
function parseBlueprintPack(o) {
  const recs = [];
  for (const r of o.records) {
    if (!r || !r.body) continue;
    const b = r.body;
    const bw = Math.round(Number(b.w)), bh = Math.round(Number(b.h));
    if (!(bw > 0 && bh > 0 && bw <= 300 && bh <= 300)) continue;
    let cells = '', w = bw + 1, h = bh + 1;
    if (typeof b.cells === 'string' && b.cells.trim()) {
      cells = decodeCellStr(b.cells);
    } else if (Array.isArray(b.cells) && b.cells.length) {
      cells = decodeCellArr(b.cells);
    }
    if (!cells) {
      cells = '0'.repeat(w * h);
    } else if (cells.length === bw * bh) {
      w = bw; h = bh;
    } else if (cells.length !== w * h) {
      continue;
    }
    const items = normalizeObjects(b.objects, r.catalogInfo || o.catalogInfo, w, h);
    recs.push({
      w, h, cells, items, regional: true, tpl: '',
      title: r.name || '区域蓝图',
      author: typeof r.author === 'string' ? r.author : '',
      at: Date.parse(r.updatedAt || r.createdAt || '') || 0,
    });
  }
  if (!recs.length) throw new Error('这份蓝图包里没有可用的蓝图');
  const first = recs[0];
  return recs.length > 1 ? { ...first, records: recs, recIdx: 0 } : first;
}
function parseLand(text) {
  let o; try { o = JSON.parse(text); } catch { throw new Error('这不是存档文件'); }
  if (!o || typeof o !== 'object') throw new Error('这不是谷地工坊的存档或蓝图');
  if (o.format === 'petitmaker.blueprint' && Array.isArray(o.records)) return parseBlueprintPack(o);
  if (typeof o.cells !== 'string') throw new Error(typeof o.img === 'string' ? '这是地砖画工程，要选谷地工坊导出的存档或蓝图' : '这不是谷地工坊的存档或蓝图');
  const s = decodeCellStr(o.cells);
  let w = 169, h = 140;
  if (s.length !== w * h) {
    const ow = Math.round(Number(o.w)), oh = Math.round(Number(o.h));
    if (ow > 0 && oh > 0 && s.length === ow * oh) { w = ow; h = oh; }
    else throw new Error('这张岛的大小还不支持，目前只支持 169×140 格的岛或区域蓝图');
  }
  const items = normalizeObjects(o.objects, o.catalogInfo, w, h);
  const title = (o.notes && typeof o.notes.title === 'string' && o.notes.title.trim()) || '';
  return { w, h, cells: s, items, title, at: o.metadata && Date.parse(o.metadata.savedAt) || 0, tpl: typeof o.templateId === 'string' ? o.templateId : '' };
}
// 豆豆星刚开局时的地形：没有「现在的地形」就从这份开始。A~J 是第几层的地，a~j 是水，前面的数字是连着几格
const HOME_LAND = '1724A18B148A23B8A6B19A7B14A4B14A11B62A11B6C11B3A8B16A10B13A6B12A12B57A11B27C4B3C5A5C2A14B10A7B11A14B55A11B28C4B21C13B3A29C12B48A10B100C11B47A9B102C12B46A8B8C2D5E89C12B45A7B5C6D18E77C12B44A7B3C5D24E3D45C8D19C11B44A6B3C5D25E5D42C10D4C9F6C10B44A5B4C4D26E7D5C5D19CD7FC13D2C10F2D5C10B43A5B3C3D33E4D3C6D16C2D6FG2F7E3D4E12F2D5C9B43A5B3C2D36E7D5E13C3D3F6GF13E13F4D4C8B42A5B4C39E5D6E13CD4F4H3G2F9E16F2E2D5C7B41A5B4C47E4F11C7F7H28F2E2D4C7B41A5B4C46E6F10C5F17H21F2E2D4C6B41A5B4C41E11F10C5F18H23F2D4C4B42A4B5C41E11F10C5F18HG22F2D4C4B42A4B6C37E14F11C6F16H2G22F5C4B42A4B6C37E13F14CD4F15H2G22F6C3B42A4B7C36E12F16C2D2F15H2G23F5C3B41A5B7C36E12F17CD3F10HF4G25F4C3B41A5B7C40E8F17C2D2F8H32F4C2B42A5B7C42E7F16C2D4F2H36F4C2B42A5B7C46E3F18CD13F7D21F4C2B42A5B6C42E5D3F20C11F9D3E17F4CB45A3B6C34E14D23C10F9D7E13F5C45A3B6C34E2C8D30C18D6E12F5C45A3B6C33E43C5D6C7D5E11F5C45A3B5C31E28C3D27C7D5E9F6C45A3B4C27E32C5D27C7D5E8F6C45A2B5C25E22C3D9C8D28C4D4E8F6C46AB5C24E22C5D7C14D24C7D4F4E6C46AB5C24E21C6D7C18D20C7D4F4E6C46AB5C23E22C6D8C18D19C12D3E6C46A6C21E26C3D11C2B6D2C6D21C12D7C46A6C13E48C8B2C6D24C9D8C44A7C12E48C9B4C4D25C7D9C44A7C12E34C6B5C8b5B4C3D27C5D9C42A2B7C12E32C8B14b6B2C4D5C6D29C41A2B8C12E28CB2b3B23b3B2C20D24C41A2B8C12E8C6D14C30b2B3C8D7F5D23C41A2B9C9ED8C2D3E2D13C31b2B3C4D2E11F4D22C42A2B9C8ED7C2D5ED12C15b10B7b3B2C3D2E14F3D21C43AB9C8ED7C2D5ED12C9b26B2C3DE6F5f6F2D20C43AB9C8E2D6CD6E2D10C8b28B4CDE5F8f4F3D19C44A9C3D5E2D4C3D6E2D7C3B5b31B4CD5F10f3F2E2D18CB43A9C3D5E2D4C3D6E3D6C2B5b32B4CD4F12f3FE3D15C3B43A9C3D4E2D5C4D3E5D5C7b34B4C4F12f3F2E2D15C3B43A9C3D4E2D5C13D3C8b35B3C3F14f3FE2D15C3B43A9C3D3E2D6C13DCB9b37B2C2F14f3FE2D15C3B43A9C8D5C14DCB7b39B2C2F14f5F2D13C5B42A8C10D4C15DB4b42B2C3F14f4F3D11C6B41A9C10D4C15D4b43B3C3F14f4F3D10C6B40AB9C9D7C4D2C6D5b44B2C5F6f2F4f4F3D10C6B39A2B10C8D13C6D5b45B2C5F3f5F3f4F3D10C6B38A2B12C6D14C6D5b46B3CD2F3f5F3f4F5D8C6B38A2B31C6D6b49B3D3dD3EF2f4FE5D8C6B38A2B29C5B8b52B5b4E3eE2FE5D8C6B39A2B27C2B11b54B5b2ED3dD4E4D9C5B39A2B26C2B11b55B5bC2D3dD5E4D9C4B40AB26C12b56B5bC2D3dD5E4D10C3B41A26C9b59B5bc5d3D3E4D10C3B42A24C9b60B5bc4d12D10C2B42A23C9b61B5bC4d12D10CB45A2C3A5B8C3B7b63B5bC16D10C51A5B7C4B6b64B5b3C15D9C51A6B4C7B5b63B5b4C18D6C51A6B3C76B5b4C18D6C51A85B5b5C17D6C51A17B4b64B5b5C17D7C51A16B4b64B5b5C17D7C52A15B4b64B6b3C18D7C53A14B4b64B6b3C18D7C54A13B4b64B5bB3C19D6C56A11B4b64B5bB2C21D3C62A7B4b64B5bB2C22D2B63A6B4b64B6b2C22D2B65A4B4b62B7b2C23D2B65A4B4b61B7b2C24D2B59A4a3A3B4b60B8bC25D2B58A7a2A2B4b59B9bC24D3B58A8aAB5b58B9b2C24D4B56A9aAB5b57B9b2C25D4B56A10a5b58B8b2C26D4B56A10a5b58B7b2C27D4B56A10a5b58B6b2C28D4B56A9aAB4b58B5bB2C27D5B57A7a2AB5b57B5bB2C27D4B58A7a2AB6b56B5b2BC26D5B59A5a2A2B6b56B6b2B26D5B65A3B6b56B6b3B25D4B63A6B6b65B25D4B62A8B5b65B25D4B62A78B25D4B63A78B23D4B65A78B21D70A17B20A6B10A25B21D72A10B51A19B16DB136A17B14D5B139A12B13D6B140A12B8D9B141A28B142A27B143A25B151A17B153A15B155A13B157A12B163A5B3241A';
// 豆豆星能改地形的范围，就是游戏里那圈虚线：交替写着「几格在外面、几格在里面」
// 和游戏截图核对过：虚线的每个拐角都对得上。地形格和放东西的格子错开半格，这里按错开以后的地形格写
const HOME_AREA = 'xj 3 a a a 4 7 1 9 2 w 5 f 1 1k 1s 8 6 e 14 10 3q y 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3s x 3s x 3s x 3s w 3t w 3t w 3t w 3t w 3t w 3u u 3v u 3v u 3u v 3u v 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t x 3t w 3t w 3t w 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3s x 3r x 3s x 3s w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t w 3t v 3u v 3u v 3v u 3v u 3v u 3v v 3u v 3u v 3u v 3u v 3u v 3u v 3v u 3v u 3v u 3v u 3v u 3u v 3u u 3v u 3v u 3v u 3v u 3v v 3u v 3u v 3u v 3u v 3u v 3u v 3v u 3v u 3v u 3v u 3v u 3v u 3v u 3u v 3u v 3u v 3u v 3u u 3v u 3v u 3v u 3v v 3u v 3u v 3u w 3t 12 2 8 4 5 34 1y 4 l 8 b 1j 3d 1b 3q 7 l 4 1pl';
const homeArea = () => HOME_AREA.split(' ').map((n, i) => String(i % 2).repeat(parseInt(n, 36))).join('');
const homeLand = () => ({ tpl: 'hexia', w: 169, h: 140, cells: HOME_LAND.replace(/(\d*)([A-Ja-j])/g, (_, n, c) => (c < 'a' ? String(c.charCodeAt(0) - 65) : c).repeat(+n || 1)), at: 0, name: '豆豆星原来的样子（自带）', rough: true, items: [] });
// 整座岛铲平到第 l 层（0 是最低的那层）：虚线以内全是这一层，外面改不了
const flatLand = l => { const h = homeLand(); return { ...h, cells: homeArea().replace(/1/g, l), name: `全岛铲平，都是第 ${l + 1} 层`, flat: l }; };
// 知道可改范围的话，把外面那些改不了的从目标里去掉。返回 [目标, 范围, 去掉几格]
function fitLand(a, b) {
  if (b.regional) return [b.cells, null, 0];
  if (a.tpl !== 'hexia' || b.tpl && b.tpl !== 'hexia' || a.w !== 169 || a.h !== 140) return [b.cells, null, 0];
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
function summarizeItems(items) {
  const byGroup = { struct: [], road: [], decor: [], plant: [] };
  const map = new Map();
  for (const it of items || []) {
    const g = byGroup[it.group] ? it.group : 'decor';
    const k = g + '|' + it.id;
    let e = map.get(k);
    if (!e) { e = { id: it.id, name: it.name, group: g, count: 0 }; map.set(k, e); byGroup[g].push(e); }
    e.count++;
  }
  for (const g of Object.keys(byGroup)) byGroup[g].sort((a, b) => b.count - a.count || a.name.localeCompare(b.name, 'zh-CN'));
  return byGroup;
}
function formatItemList(items, title) {
  const total = (items && items.length) || 0;
  const byGroup = summarizeItems(items);
  const lines = [`【谷地工坊备货清单】${title ? title + ' · ' : ''}共 ${total} 件`];
  for (const g of ITEM_GROUPS) {
    const list = byGroup[g.key];
    if (!list.length) continue;
    const sum = list.reduce((s, x) => s + x.count, 0);
    lines.push('', `[${g.label}]（${list.length} 种，共 ${sum} 件）`);
    for (const x of list) lines.push(`- ${x.name} × ${x.count}`);
  }
  return lines.join('\n');
}
function buildRoadPalette(items) {
  const counts = new Map();
  for (const it of items || []) {
    if (it.tile && PAL_MAP.has(it.tile)) counts.set(it.tile, (counts.get(it.tile) || 0) + 1);
  }
  const pal = [];
  for (const [id, count] of counts) {
    const p = PAL_MAP.get(id);
    pal.push({ id: p.id, code: '', name: p.name, rgb: p.rgb.map(v => Math.round(v)), kind: p.kind || 'road', count, px: [], tex: p.tex });
  }
  return pal;
}
function landPayload(a, b) {
  const items = Array.isArray(b.items) ? b.items : [];
  const base = b.regional ? { w: b.w, h: b.h, cells: '0'.repeat(b.w * b.h), rough: false, tpl: '' } : a;
  const [goal, area] = fitLand(base, b);
  return {
    v: 1, w: base.w, h: base.h,
    ground_rgb: S.groundRgb.map(v => Math.round(v)),
    palette: buildRoadPalette(items),
    cells: new Array(base.w * base.h).fill(-1),
    stamps: null, others: [],
    terrain: {
      now: base.cells, goal,
      ...(base.rough ? { rough: true } : {}),
      ...(area ? { area } : {}),
      ...(items.length ? { items } : {}),
    },
  };
}
window.__PP_LAND = { parseLand, diffLand, landPayload, homeLand, flatLand, homeArea, fitLand, summarizeItems, formatItemList };

if (IS_DESKTOP && $('landModal')) {
  const got = { now: null, goal: null }, key = 'pt_land';
  try { const o = JSON.parse(lsGet(key) || 'null'); if (o) for (const k of ['now', 'goal']) if (o[k] && o[k].cells && o[k].cells.length === o[k].w * o[k].h) got[k] = o[k]; } catch { /* 存坏了就当没有 */ }
  got.now = got.now || homeLand();
  // 以前的版本把「第 1 层」当成沙滩，存下来的铲平地形是错的，换成新的
  if (got.now.rough && !got.now.tpl) got.now = got.now.flat == null ? homeLand() : flatLand(0);
  const save = () => { try { localStorage.setItem(key, JSON.stringify(got)); } catch { /* 存不下也不影响用 */ } };
  const LAND = l => [96 + l * 14, 138 + l * 12, 72 + l * 14];
  function activeGoal() {
    const b = got.goal;
    if (!b) return null;
    if (Array.isArray(b.records) && b.records.length) {
      const idx = Math.max(0, Math.min(b.records.length - 1, b.recIdx || 0));
      return { ...b.records[idx], name: b.name };
    }
    return b;
  }
  function render() {
    const b = activeGoal();
    const regional = !!(b && b.regional);
    $('landPick_now').hidden = regional;
    $('landBaseBox').hidden = regional;
    for (const k of ['now', 'goal']) {
      const g = k === 'goal' ? b : got[k];
      const tag = k === 'goal' && g ? (g.regional ? `区域蓝图 ${g.w}×${g.h}` : (g.title && g.title !== g.name ? g.title : '')) : '';
      $('landName_' + k).textContent = g ? `${g.name}${tag ? ` · ${tag}` : ''}${g.at ? ` · ${new Date(g.at).toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })}` : ''}` : '还没选';
      $('landPick_' + k).classList.toggle('has', !!g);
    }
    const recBox = $('landRecBox'), recSel = $('landRec');
    if (got.goal && Array.isArray(got.goal.records) && got.goal.records.length > 1) {
      recBox.hidden = false;
      recSel.innerHTML = '';
      got.goal.records.forEach((r, i) => {
        const opt = document.createElement('option');
        opt.value = i;
        opt.textContent = `${i + 1}. ${r.title}${r.author ? `（${r.author}）` : ''} · ${r.w}×${r.h} · ${r.items.length} 件物品`;
        recSel.appendChild(opt);
      });
      recSel.value = got.goal.recIdx || 0;
    } else {
      recBox.hidden = true;
    }
    const a = regional ? { w: b.w, h: b.h, cells: '0'.repeat(b.w * b.h), rough: false, tpl: '' } : got.now;
    const ready = !!(a && b && a.w === b.w && a.h === b.h);
    const other = !regional && a.rough && b && b.tpl && b.tpl !== 'hexia';
    const [goal, zone, cut] = ready ? fitLand(a, b) : ['', null, 0];
    const n = ready ? diffLand(a.cells, goal) : null;
    const items = (b && Array.isArray(b.items)) ? b.items : [];
    const hasWork = !!(ready && ((n && n.all) || items.length));
    const c = $('landMap');
    $('landSwap').hidden = !ready || !!a.rough || regional;
    $('landRough').hidden = regional || !a.rough;
    $('landExport').hidden = !items.length;
    $('landHome').classList.toggle('on', !!a.rough && a.flat == null);
    $('landFlat').classList.toggle('on', a.flat != null);
    if (a.flat != null) $('landFlatTo').value = a.flat;
    $('landRough').textContent = a.flat != null ? `先在游戏里把水填平，再把虚线以内全部挖到第 ${a.flat + 1} 层${a.flat ? '' : '（最低，挖不动为止）'}。留着没铲的地方，进游戏后拿 1 格的地砖画笔指一下，会自动改成实际的层数。` : '先按豆豆星原来的样子算。你已经改过的地方，进游戏后拿 1 格的地砖画笔指一下，会自动改成实际的层数。';
    c.hidden = !(a || b);
    $('landGo').disabled = !hasWork || other;
    const itemNote = items.length ? `；另有 ${items.length} 件物品/道路可一并立体投影` : '';
    $('landSum').textContent = other
      ? '自带的原始地形只有豆豆星的。这张岛要自己选一份「现在的地形」。'
      : !b ? '选好谷地工坊导出的整岛存档或区域蓝图（.json），就能看到地形和物品预览。'
      : !ready ? `两份存档大小不一致（${a.w}×${a.h} 和 ${b.w}×${b.h}），请重新选择。`
      : !n.all && !items.length ? '地形一模一样且没有可投影的物品。是不是选了同一份？'
      : !n.all ? `地形无需改动，共包含 ${items.length} 件物品/道路，可直接投到游戏里照着摆。`
      : `地形一共要改 ${n.all} 格：垫高 ${n.up} 格（蓝），挖低 ${n.down} 格（红）${n.water ? `，水有变化 ${n.water} 格（青）` : ''}${itemNote}。${cut ? `另有 ${cut} 格在虚线外已自动跳过。` : ''}`;
    const chipBox = $('landItems');
    if (items.length) {
      const cnt = { struct: 0, road: 0, decor: 0, plant: 0 };
      for (const it of items) cnt[cnt[it.group] != null ? it.group : 'decor']++;
      chipBox.innerHTML = '';
      for (const g of ITEM_GROUPS) {
        if (!cnt[g.key]) continue;
        const sp = document.createElement('span');
        const dot = document.createElement('i'); dot.style.background = g.color;
        sp.appendChild(dot);
        sp.appendChild(document.createTextNode(`${g.label} ${cnt[g.key]}`));
        chipBox.appendChild(sp);
      }
      chipBox.hidden = false;
    } else {
      chipBox.hidden = true;
    }
    if (c.hidden) return;
    const s = b || a, g = c.getContext('2d'), im = g.createImageData(s.w, s.h), lv = ch => ch >= 'a' ? ch.charCodeAt(0) - 97 : +ch;
    c.width = s.w; c.height = s.h;
    for (let i = 0; i < s.cells.length; i++) {
      const v = ready ? goal[i] : s.cells[i], o = ready ? a.cells[i] : v;
      const p = o !== v ? lv(v) > lv(o) ? [47, 140, 255] : lv(v) < lv(o) ? [240, 84, 60] : [22, 190, 210] : v >= 'a' ? [120, 170, 205] : zone && zone[i] === '0' ? [222, 206, 160] : LAND(+v);
      im.data.set([...p, 255], i * 4);
    }
    // 在预览小图上叠加物品分布点
    for (const it of items) {
      const rgb = GROUP_RGB[it.group] || GROUP_RGB.decor;
      const x0 = Math.max(0, Math.floor(it.x + 0.5)), x1 = Math.min(s.w - 1, Math.ceil(it.x + 0.5 + it.w) - 1);
      const y0 = Math.max(0, Math.floor(it.y + 0.5)), y1 = Math.min(s.h - 1, Math.ceil(it.y + 0.5 + it.h) - 1);
      for (let yy = y0; yy <= y1; yy++) for (let xx = x0; xx <= x1; xx++) im.data.set([...rgb, 255], (yy * s.w + xx) * 4);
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
      try {
        const parsed = parseLand(await file.text());
        if (k === 'now' && parsed.regional) throw new Error('区域蓝图请选到右边「工坊蓝图 / 目标存档」');
        got[k] = { ...parsed, name: file.name.replace(/\.json$/i, '') };
        save();
      } catch (e) {
        $('landErr').textContent = `「${file.name}」读不了：${e.message}`; $('landErr').hidden = false;
      }
      render();
    };
  }
  $('landRec').onchange = () => { if (got.goal && Array.isArray(got.goal.records)) { got.goal.recIdx = +$('landRec').value || 0; save(); render(); } };
  const flat = () => { got.now = flatLand(+$('landFlatTo').value); save(); render(); };
  $('landFlat').onclick = flat; $('landFlatTo').onchange = flat;
  $('landHome').onclick = () => { got.now = homeLand(); save(); render(); };
  $('landSwap').onclick = () => { [got.now, got.goal] = [got.goal, got.now]; save(); render(); };
  $('landExport').onclick = () => {
    const b = activeGoal();
    if (!b || !b.items || !b.items.length) return;
    const text = formatItemList(b.items, b.title || b.name);
    if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).catch(() => {});
    $('mtitle').textContent = '谷地工坊备货清单';
    $('msub').textContent = '已尝试自动复制到剪贴板；也可以直接全选下方文字复制';
    $('mimg').hidden = true; $('mtxt').textContent = text; $('mtxt').hidden = false; $('modal').classList.add('on');
  };
  const open = () => { $('landErr').hidden = true; render(); $('landModal').classList.add('on'); };
  const shut = () => $('landModal').classList.remove('on');
  for (const id of ['hdrLandBtn', 'landEmptyBtn']) { $(id).hidden = false; $(id).onclick = open; }
  $('landClose').onclick = shut;
  $('landModal').onclick = e => { if (e.target === $('landModal')) shut(); };
  addEventListener('keydown', e => { if (e.key === 'Escape' && !$('modal').classList.contains('on')) shut(); });
  $('landGo').onclick = async () => {
    const b = activeGoal();
    if (!b) return;
    // 换成谷地工坊蓝图以后，主界面那张地砖画不再同步过去
    desktopOverlayActive = false;
    try { await tauriInvoke('open_overlay', { blueprint: landPayload(got.now, b) }); shut(); }
    catch (e) { $('landErr').textContent = '打开失败：' + (e && e.message ? e.message : String(e)); $('landErr').hidden = false; }
  };
}
