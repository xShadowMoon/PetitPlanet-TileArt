// ---- 颜色：sRGB → Lab & CIEDE2000 ----
const lin = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
const LIN = Array.from({ length: 256 }, (_, c) => lin(c));
const lab = ([r, g, b]) => {
  const R = lin(r), G = lin(g), B = lin(b);
  let x = (R * .4124 + G * .3576 + B * .1805) / .95047;
  let y = R * .2126 + G * .7152 + B * .0722;
  let z = (R * .0193 + G * .1192 + B * .9505) / 1.08883;
  const f = t => t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116;
  x = f(x); y = f(y); z = f(z);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
};
const labI = (r, g, b) => {
  const R = LIN[r], G = LIN[g], B = LIN[b];
  let x = (R * .4124 + G * .3576 + B * .1805) / .95047;
  let y = R * .2126 + G * .7152 + B * .0722;
  let z = (R * .0193 + G * .1192 + B * .9505) / 1.08883;
  const f = t => t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116;
  x = f(x); y = f(y); z = f(z);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
};
const d2 = (a, b) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;
const RAD2DEG = 180 / Math.PI, DEG2RAD = Math.PI / 180, POW25_7 = 6103515625;
function de2000sq(p1, p2) {
  const L1 = p1[0], a1 = p1[1], b1 = p1[2], L2 = p2[0], a2 = p2[1], b2 = p2[2];
  const C1 = Math.hypot(a1, b1), C2 = Math.hypot(a2, b2);
  const Cbar = (C1 + C2) * 0.5, Cbar7 = Cbar ** 7;
  const G = 0.5 * (1 - Math.sqrt(Cbar7 / (Cbar7 + POW25_7)));
  const a1p = (1 + G) * a1, a2p = (1 + G) * a2;
  const C1p = Math.hypot(a1p, b1), C2p = Math.hypot(a2p, b2);
  let h1p = (a1p === 0 && b1 === 0) ? 0 : Math.atan2(b1, a1p) * RAD2DEG;
  if (h1p < 0) h1p += 360;
  let h2p = (a2p === 0 && b2 === 0) ? 0 : Math.atan2(b2, a2p) * RAD2DEG;
  if (h2p < 0) h2p += 360;
  const dLp = L2 - L1, dCp = C2p - C1p, Cprod = C1p * C2p;
  let dhp = 0;
  if (Cprod !== 0) {
    dhp = h2p - h1p;
    if (dhp > 180) dhp -= 360;
    else if (dhp < -180) dhp += 360;
  }
  const dHp = 2 * Math.sqrt(Cprod) * Math.sin(dhp * 0.5 * DEG2RAD);
  const Lbp = (L1 + L2) * 0.5, Cbp = (C1p + C2p) * 0.5;
  let hbp = h1p + h2p;
  if (Cprod !== 0) {
    if (Math.abs(h1p - h2p) <= 180) hbp *= 0.5;
    else hbp = hbp < 360 ? (hbp + 360) * 0.5 : (hbp - 360) * 0.5;
  }
  const T = 1
    - 0.17 * Math.cos((hbp - 30) * DEG2RAD)
    + 0.24 * Math.cos(2 * hbp * DEG2RAD)
    + 0.32 * Math.cos((3 * hbp + 6) * DEG2RAD)
    - 0.20 * Math.cos((4 * hbp - 63) * DEG2RAD);
  const dTheta = 30 * Math.exp(-(((hbp - 275) / 25) ** 2));
  const Cbp7 = Cbp ** 7;
  const RC = 2 * Math.sqrt(Cbp7 / (Cbp7 + POW25_7));
  const L50sq = (Lbp - 50) ** 2;
  const SL = 1 + (0.015 * L50sq) / Math.sqrt(20 + L50sq);
  const SC = 1 + 0.045 * Cbp;
  const SH = 1 + 0.015 * Cbp * T;
  const RT = -Math.sin(2 * dTheta * DEG2RAD) * RC;
  const tL = dLp / SL, tC = dCp / SC, tH = dHp / SH;
  return tL * tL + tC * tC + tH * tH + RT * tC * tH;
}
