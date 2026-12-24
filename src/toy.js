// ---- 只进 B 站 Toy 版：避开手机安全区、把图片存进相册（接口见官方 toy-sdk.js） ----
(() => {
  const call = async (name, arg, ms) => {
    const t = window.toy;
    if (!t || typeof t[name] !== 'function') throw new Error('no ' + name);
    return Promise.race([t[name](arg), new Promise((_, no) => setTimeout(() => no(new Error('timeout')), ms))]);
  };
  // B 站会在页面顶部盖一排按钮。App 会给出安全区；网页预览不给，竖屏就按 88px 留
  let safe = null;
  const apply = () => {
    const top = safe?.top || 0, bottom = safe?.bottom || 0, portrait = innerHeight > innerWidth && innerWidth < 700, css = document.documentElement.style;
    css.setProperty('--st', (portrait && top < 76 ? Math.max(88, top + 44) : top) + 'px');
    css.setProperty('--sb', `max(env(safe-area-inset-bottom,0px),${bottom}px)`);
  };
  const set = s => { safe = s?.safeArea || null; apply(); };
  apply(); addEventListener('resize', apply);
  call('getContainerState', undefined, 5000).then(set).catch(() => {});
  try { window.toy?.onContainerChange?.(set); } catch {}

  // 相册接口一张最多 5MB，太大先换 JPG，再不行就缩小
  const LIMIT = 5 * 1024 * 1024 - 1024;
  function encode(canvas) {
    let url = canvas.toDataURL('image/png');
    for (let k = 1; url.length > LIMIT && k > 0.2; k *= 0.8) {
      const c = document.createElement('canvas'); c.width = canvas.width * k; c.height = canvas.height * k;
      const g = c.getContext('2d'); g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height); g.drawImage(canvas, 0, 0, c.width, c.height);
      url = c.toDataURL('image/jpeg', 0.92);
    }
    return url;
  }
  window.PP_ALBUM = async canvas => {
    try {
      const { abilities = [] } = await call('getAbilities', undefined, 5000);
      if (!abilities.some(a => /save(Image|Media)ToAlbum/.test(a))) return false;
      await call('saveImageToAlbum', { base64Data: encode(canvas), hintMsg: '保存图片到相册' }, 30000); return true;
    } catch { return false; }
  };
})();
