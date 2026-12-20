#!/usr/bin/env node
'use strict';
/*
 * Cakra demo video generator (murni Node.js, tanpa library native).
 * Menggambar frame terminal sendiri (font tertanam) lalu mengalirkannya ke ffmpeg.
 *
 * Termux:   pkg install nodejs ffmpeg
 * Pakai:    node cakra-demo.js                 -> cakra-demo.mp4 (1280x720)
 *           node cakra-demo.js --gif           -> cakra-demo.gif (lebih kecil, 800px)
 *           node cakra-demo.js --still         -> cakra-demo.png (pratinjau 1 frame, tanpa ffmpeg)
 *           node cakra-demo.js --png-dir out   -> semua frame PNG (tanpa ffmpeg)
 * Opsi:     --out FILE  --fps 30  --scale 0.75  --fast (encode lebih cepat)  --help
 */
const fs = require('fs');
const zlib = require('zlib');
const { spawn, spawnSync } = require('child_process');

// ---------------------------------------------------------------- argumen
const argv = process.argv.slice(2);
const has = (n) => argv.includes('--' + n);
const val = (n, d) => { const i = argv.indexOf('--' + n); return i >= 0 && argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[i + 1] : d; };
if (has('help') || has('h')) { console.log(fs.readFileSync(__filename, 'utf8').split('*/')[0].replace('#!/usr/bin/env node\n', '')); process.exit(0); }
const FPS = Math.max(5, Math.min(60, +val('fps', 30) || 30));
const GIF = has('gif') || /\.gif$/i.test(val('out', ''));
const OUT = val('out', GIF ? 'cakra-demo.gif' : 'cakra-demo.mp4');
const SCALE = Math.max(0.25, Math.min(1, +val('scale', 1) || 1));

// ---------------------------------------------------------------- font tertanam
const FONT = {"cw": 14, "ch": 28, "chars": " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\u25c6\u2713\u276f\u26a0\u00b7\u2026\u2191\u2193\u25cf\u25cb\u2014\u2013\u2019\u201c\u201d", "reg": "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", "bold": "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"};
const CW = FONT.cw, CH = FONT.ch;
const inflate = (b) => zlib.inflateSync(Buffer.from(b, 'base64'));
const REG = inflate(FONT.reg), BOLD = inflate(FONT.bold);
const IDX = new Map([...FONT.chars].map((c, i) => [c, i]));
const FALLBACK = { '\u2026': '...' };

// ---------------------------------------------------------------- kanvas
const W = 1280, H = 720;
const FB = Buffer.alloc(W * H * 3);
const C = {
  bg: [18, 20, 28], bar: [11, 13, 19], panel: [30, 32, 48], ink: [230, 233, 239], dim: [128, 137, 160],
  acc: [255, 176, 74], ok: [95, 211, 141], warn: [255, 209, 102], code: [160, 205, 230], black: [20, 17, 10],
};
const lerp = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));

function rect(x, y, w, h, c, a = 1) {
  x = Math.round(x); y = Math.round(y); w = Math.round(w); h = Math.round(h);
  const x0 = Math.max(0, x), y0 = Math.max(0, y), x1 = Math.min(W, x + w), y1 = Math.min(H, y + h);
  if (x1 <= x0 || y1 <= y0) return;
  const r = c[0], g = c[1], b = c[2];
  for (let yy = y0; yy < y1; yy++) {
    let o = (yy * W + x0) * 3;
    for (let xx = x0; xx < x1; xx++, o += 3) {
      if (a >= 1) { FB[o] = r; FB[o + 1] = g; FB[o + 2] = b; }
      else { FB[o] = FB[o] + (r - FB[o]) * a; FB[o + 1] = FB[o + 1] + (g - FB[o + 1]) * a; FB[o + 2] = FB[o + 2] + (b - FB[o + 2]) * a; }
    }
  }
}
function rrect(x, y, w, h, r, c) {
  for (let yy = 0; yy < h; yy++) {
    let inset = 0;
    if (yy < r) { const dy = r - yy - 0.5; inset = r - Math.sqrt(Math.max(0, r * r - dy * dy)); }
    else if (yy >= h - r) { const dy = yy - (h - r) + 0.5; inset = r - Math.sqrt(Math.max(0, r * r - dy * dy)); }
    rect(x + inset, y + yy, w - 2 * inset, 1, c);
  }
}
function stroke(x, y, w, h, t, c) { rect(x, y, w, t, c); rect(x, y + h - t, w, t, c); rect(x, y, t, h, c); rect(x + w - t, y, t, h, c); }

function glyph(ch, x, y, fg, bold, s) {
  const i = IDX.get(ch); if (i === undefined || ch === ' ') return;
  const A = bold ? BOLD : REG, off = i * CW * CH, r = fg[0], g = fg[1], b = fg[2];
  for (let gy = 0; gy < CH; gy++) {
    for (let gx = 0; gx < CW; gx++) {
      const a = A[off + gy * CW + gx]; if (!a) continue;
      if (s === 1) {
        const px = x + gx, py = y + gy; if (px < 0 || py < 0 || px >= W || py >= H) continue;
        const o = (py * W + px) * 3, k = a / 255;
        FB[o] = FB[o] + (r - FB[o]) * k; FB[o + 1] = FB[o + 1] + (g - FB[o + 1]) * k; FB[o + 2] = FB[o + 2] + (b - FB[o + 2]) * k;
      } else rect(x + gx * s, y + gy * s, s, s, fg, a / 255);
    }
  }
}

// ---------------------------------------------------------------- grid terminal
const COLS = 78, ROWS = 22, WX = 80, WY = 22, WW = 1120, WH = 676, TB = 44;
const GX = WX + (WW - COLS * CW) / 2, GY = WY + TB;
const cx = (c) => GX + c * CW, cy = (r) => GY + r * CH;
function text(col, row, str, fg, o = {}) {
  let c = col;
  for (let ch of [...str]) {
    if (!IDX.has(ch) && FALLBACK[ch]) { text(c, row, FALLBACK[ch], fg, o); c += FALLBACK[ch].length; continue; }
    if (o.bg) rect(cx(c), cy(row), CW, CH, o.bg);
    glyph(ch, cx(c), cy(row), fg, o.bold, 1); c++;
  }
  return c;
}
const right = (row, str, fg, o) => text(COLS - 1 - [...str].length, row, str, fg, o);
const center = (row, str, fg, o) => text(Math.floor((COLS - [...str].length) / 2), row, str, fg, o);
function fillCells(c0, r0, cols, rows, c) { rect(cx(c0), cy(r0), cols * CW, rows * CH, c); }

// ---------------------------------------------------------------- logo CAKRA (dari sel blok)
const L = {
  C: [' ██████╗', '██╔════╝', '██║     ', '██║     ', '╚██████╗', ' ╚═════╝'],
  A: [' █████╗ ', '██╔══██╗', '███████║', '██╔══██║', '██║  ██║', '╚═╝  ╚═╝'],
  K: ['██╗  ██╗', '██║ ██╔╝', '█████╔╝ ', '██╔═██╗ ', '██║  ██╗', '╚═╝  ╚═╝'],
  R: ['██████╗ ', '██╔══██╗', '██████╔╝', '██╔══██╗', '██║  ██║', '╚═╝  ╚═╝'],
};
const LOGO = [0, 1, 2, 3, 4].map((r) => [L.C, L.A, L.K, L.R, L.A].map((l) => l[r].padEnd(8)).join(' '));
function drawLogo(x, y, cw, ch) {
  LOGO.forEach((line, r) => {
    const col = lerp([255, 107, 53], [255, 220, 90], r / 4);
    [...line].forEach((c, i) => { if (c === '█') rect(x + i * cw, y + r * ch, cw, ch + 1, col); });
  });
}
const LOGO_COLS = LOGO[0].length;

// ---------------------------------------------------------------- latar & jendela (di-cache)
const BASE = Buffer.alloc(W * H * 3), BASE_WIN = Buffer.alloc(W * H * 3);
(function buildBase() {
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const o = (y * W + x) * 3, t = y / H, v = 1 - Math.hypot(x - W / 2, y - H / 2) / 900;
    BASE[o] = 14 + 10 * t + 8 * v; BASE[o + 1] = 17 + 8 * t + 7 * v; BASE[o + 2] = 28 + 12 * t + 12 * v;
  }
  BASE.copy(FB);
  for (let i = 10; i >= 1; i--) rrect(WX - i, WY - i + 14, WW + 2 * i, WH + 2 * i, 14 + i, [Math.max(0, 10 - i), Math.max(0, 12 - i), Math.max(0, 18 - i)]);
  rrect(WX, WY, WW, WH, 14, C.bg);
  rrect(WX, WY, WW, TB, 14, C.bar); rect(WX, WY + 14, WW, TB - 14, C.bar);
  text(2, -1, 'cakra   ~/toko-kopi', C.dim);
  FB.copy(BASE_WIN);
})();

// ---------------------------------------------------------------- komponen TUI
const CMDS = [
  ['/help', 'Bantuan & shortcut'], ['/new', 'Sesi baru (bersihkan percakapan)'], ['/sessions', 'Daftar sesi / lanjutkan sesi lama'],
  ['/models', 'Pilih model dari provider aktif'], ['/connect', 'Hubungkan / ganti provider (API key)'],
  ['/disconnect', 'Hapus API key tersimpan'], ['/mode', 'Ganti mode PLAN / BUILD (juga Tab)'],
  ['/plan', 'Mode PLAN: read-only'], ['/build', 'Mode BUILD: boleh edit & jalankan'], ['/theme', 'Ganti tema warna'],
  ['/skills', 'Daftar skill terpasang'], ['/skill install <sumber>', 'Pasang skill (URL git/GitHub, folder)'],
  ['/skill remove <nama>', 'Hapus skill'], ['/init', 'Buat / perbarui AGENTS.md'], ['/export', 'Ekspor percakapan ke Markdown'],
  ['/quit', 'Keluar dari Cakra'],
];
const SKILLS = [
  ['banner-design', 'Design banners for social media, ads, website heroes'], ['brand', 'Brand voice, visual identity, messaging frameworks'],
  ['design', 'Comprehensive design skill: brand identity, tokens, UI'], ['design-system', 'Token architecture, component specifications'],
  ['rust-review', 'Review kode Rust (ownership, error handling, unsafe)'], ['slides', 'Create strategic HTML presentations with Chart.js'],
  ['ui-styling', 'Create accessible user interfaces with shadcn/ui, Tailwind'], ['ui-ux-pro-max', 'UI/UX design intelligence for web, mobile, and desktop'],
];
const rank = (q) => {
  q = q.toLowerCase(); const pre = [], con = [], desc = [];
  for (const s of SKILLS) { const n = s[0]; if (n.startsWith(q)) pre.push(s); else if (n.includes(q)) con.push(s); else if (q && s[1].toLowerCase().includes(q)) desc.push(s); }
  return [...pre, ...con, ...desc].map((s) => ['@' + s[0], s[1]]);
};

function wrap(str, width) {
  const out = []; let line = '';
  for (const w of str.split(' ')) {
    if (line && [...(line + ' ' + w)].length > width) { out.push(line); line = w; } else line = line ? line + ' ' + w : w;
  }
  if (line) out.push(line); return out;
}
// teks dengan @skill disorot
function richText(col, row, str, fg, o = {}) {
  let c = col;
  for (const tok of str.split(/(\s+)/)) {
    const isSkill = /^@[a-z0-9-]+$/.test(tok) && SKILLS.some((s) => '@' + s[0] === tok);
    c = text(c, row, tok, isSkill ? C.acc : fg, { ...o, bold: isSkill || o.bold });
  }
  return c;
}

function inputBox(c0, r0, cols, st, cursorOn) {
  fillCells(c0, r0, cols, 4, C.panel);
  rect(cx(c0), cy(r0), 6, 4 * CH, C.acc);
  const tc = c0 + 2;
  if (!st.input) { text(tc, r0 + 1, 'Ketik pesan...  "/" perintah · "@" skill · "!" shell', C.dim); if (cursorOn) rect(cx(tc), cy(r0 + 1) + 4, 3, CH - 8, C.ink); }
  else { const end = richText(tc, r0 + 1, st.input, C.ink); if (cursorOn) rect(cx(end), cy(r0 + 1) + 4, 3, CH - 8, C.ink); }
  const e = text(tc, r0 + 2, 'Build', C.acc, { bold: true });
  text(e + 3, r0 + 2, 'Anthropic · claude-sonnet-5-5', C.dim);
}

function popup(c0, r0, cols, items, sel, title, hint) {
  const vis = Math.min(6, items.length), rows = vis + 2;
  fillCells(c0, r0, cols, rows, C.bg);
  stroke(cx(c0) + CW / 2, cy(r0) + CH / 2, (cols - 1) * CW, (rows - 1) * CH, 2, C.acc);
  const top = Math.min(Math.max(0, sel - vis + 1), Math.max(0, items.length - vis));
  text(c0 + 2, r0, ` ${title} ${sel + 1}/${items.length} `, C.dim, { bg: C.bg });
  text(c0 + 2, r0 + rows - 1, hint, C.dim, { bg: C.bg });
  for (let i = 0; i < vis; i++) {
    const it = items[top + i], row = r0 + 1 + i, on = top + i === sel;
    if (on) fillCells(c0 + 1, row, cols - 2, 1, C.acc);
    const fg = on ? C.black : C.ink;
    text(c0 + 2, row, it[0].slice(0, 24), fg, { bold: on });
    text(c0 + 2 + 26, row, it[1].slice(0, cols - 2 - 26 - 2), fg, { bold: on });
  }
}
const SP = ['|', '/', '-', '\\'];

function chatLines(entries, width) {
  const out = [];
  for (const e of entries) {
    if (e.k === 'user') { out.push({ bg: true }); for (const l of wrap(e.t, width - 3)) out.push({ bg: true, bar: true, t: l, rich: true }); out.push({ bg: true }); }
    else if (e.k === 'sys') for (const l of wrap('· ' + e.t, width)) out.push({ t: l, fg: C.dim });
    else if (e.k === 'asst') wrap(e.t, width - 2).forEach((l, i) => out.push({ t: (i ? '  ' : '◆ ') + l, glyph: i ? 0 : 2, fg: C.ink }));
    else if (e.k === 'tool') { out.push({ t: '✓ ' + e.t, tool: true }); for (const l of (e.out || '').split('\n').filter(Boolean)) out.push({ t: '  ' + l, fg: C.dim }); }
    out.push({});
  }
  return out;
}

function drawHome(st, cursorOn) {
  drawLogo(cx((COLS - LOGO_COLS) / 2), cy(1), CW, CH);
  center(7, 'roda berputar, kode berjalan', C.dim);
  inputBox(6, 9, COLS - 12, st, cursorOn);
  text(1, ROWS - 1, '~/toko-kopi', C.dim); right(ROWS - 1, 'v0.1.0', C.dim);
  if (st.pop) popup(6, 13, COLS - 12, st.pop.items, st.pop.sel, st.pop.title, st.pop.hint || ' ↑↓ pilih · Tab lengkapi · Enter jalankan ');
}
function drawChat(st, cursorOn) {
  const body = 17, lines = chatLines(st.entries, COLS - 4);
  if (st.busy) lines.push({ t: SP[st.spin % 4] + ' ' + st.busy, fg: C.dim });
  const vis = lines.slice(-body);
  vis.forEach((ln, i) => {
    const row = body - vis.length + i;
    if (ln.bg) fillCells(1, row, COLS - 2, 1, C.panel);
    if (ln.bar) rect(cx(1), cy(row), 6, CH, C.acc);
    if (ln.rich) richText(3, row, ln.t, C.ink);
    else if (ln.tool) { text(1, row, '✓', C.ok); text(3, row, ln.t.slice(2), C.warn); }
    else if (ln.glyph) { text(1, row, '◆', C.acc, { bold: true }); text(3, row, ln.t.slice(2), C.ink); }
    else if (ln.t) text(1, row, ln.t, ln.fg || C.ink);
  });
  inputBox(1, body, COLS - 2, st, cursorOn);
  text(1, ROWS - 1, '~/toko-kopi', C.dim);
  right(ROWS - 1, st.busy ? 'bekerja · esc batal' : 'tab mode · / perintah · @ skill', C.dim);
  if (st.pop) popup(1, body - 8, COLS - 2, st.pop.items, st.pop.sel, st.pop.title, ' ↑↓ pilih · Tab/Enter sisipkan · Esc tutup ');
  if (st.perm) {
    const c0 = 6, r0 = 3, cols = COLS - 12, rows = 8;
    fillCells(c0, r0, cols, rows, C.bg);
    stroke(cx(c0) + CW / 2, cy(r0) + CH / 2, (cols - 1) * CW, (rows - 1) * CH, 2, C.warn);
    text(c0 + 2, r0, ' izin diperlukan ', C.warn, { bg: C.bg, bold: true });
    text(c0 + 3, r0 + 1, '⚠', C.warn); text(c0 + 5, r0 + 1, 'Tulis file?', C.ink, { bold: true });
    text(c0 + 3, r0 + 3, 'index.html', C.code); text(c0 + 3, r0 + 4, '<!doctype html>', C.code); text(c0 + 3, r0 + 5, '<title>Kopi Senja</title>', C.code);
    const on = st.perm === 'y'; let c = c0 + 3;
    c = text(c, r0 + 6, '[y]', on ? C.black : C.ok, { bg: on ? C.ok : null, bold: on }); c = text(c, r0 + 6, ' izinkan  ', C.ink);
    c = text(c, r0 + 6, '[a]', C.acc); c = text(c, r0 + 6, ' izinkan sesi ini  ', C.ink);
    c = text(c, r0 + 6, '[n]', [255, 107, 107]); text(c, r0 + 6, ' tolak', C.ink);
  }
}
function drawExit() {
  drawLogo(cx(2), cy(3), CW, CH);
  const rows = [['Sesi      ', 'buat landing page toko kopi', true], ['Lanjutkan ', 'cakra -s ses_1c483f017618'], ['Terakhir  ', 'cakra -c   (sesi terakhir di folder ini)']];
  rows.forEach((r, i) => { text(2, 10 + i * 2, r[0], C.dim); text(12, 10 + i * 2, r[1], C.ink, { bold: !!r[2] }); });
}

function card(st) {
  BASE.copy(FB);
  const lw = LOGO_COLS * CW * 2, lx = (W - lw) / 2;
  drawLogo(lx, 170, CW * 2, CH * 2);
  const put = (y, s, fg, scale = 1) => { const n = [...s].length; let x = (W - n * CW * scale) / 2; for (const ch of s) { glyph(ch, x, y, fg, false, scale); x += CW * scale; } };
  if (st.card === 'intro') {
    put(170 + 5 * CH * 2 + 34, 'roda berputar, kode berjalan', C.ink, 2);
    put(170 + 5 * CH * 2 + 120, 'AI coding agent untuk terminal', C.dim);
  } else {
    put(170 + 5 * CH * 2 + 34, 'Pasang sekarang', C.ink, 2);
    put(170 + 5 * CH * 2 + 120, 'curl -fsSL https://raw.githubusercontent.com/zyvex-star/cakra/main/install.sh | sh', C.acc);
    put(170 + 5 * CH * 2 + 160, 'pipx install cakra-cli          github.com/zyvex-star/cakra', C.dim);
  }
  if (st.fade < 1) for (let i = 0; i < FB.length; i++) FB[i] = FB[i] * st.fade;
}

function draw(st, cursorOn) {
  if (st.card) return card(st);
  BASE_WIN.copy(FB);
  if (st.cap) right(-1, st.cap, C.acc, { bold: true });
  if (st.exit) return drawExit();
  if (st.scene === 'chat') drawChat(st, cursorOn); else drawHome(st, cursorOn);
}

// ---------------------------------------------------------------- naskah (timeline)
const KF = [];
const st = { scene: 'home', input: '', pop: null, entries: [], busy: null, perm: null, cap: '', typing: false, spin: 0, exit: false };
const push = (d, over = {}) => KF.push({ s: structuredClone({ ...st, ...over }), d });
const typeText = (s, per) => { st.typing = true; for (const ch of s) { st.input += ch; push(per); } st.typing = false; };
const fades = (kind, up) => (up ? [0.15, 0.4, 0.7, 1] : [0.7, 0.4, 0.15]).forEach((f) => KF.push({ s: { card: kind, fade: f }, d: 0.07 }));

fades('intro', true); KF.push({ s: { card: 'intro', fade: 1 }, d: 1.9 }); fades('intro', false);

st.cap = '1/4  Perintah dengan /';
push(1.0);
st.input = '/'; st.pop = { title: 'perintah', items: CMDS, sel: 0 }; push(0.9);
for (let i = 1; i <= 11; i++) { st.pop.sel = i; push(i < 4 ? 0.28 : 0.16); }
push(0.5); st.input = ''; st.pop = null; push(0.6);

st.cap = '2/4  Memuat skill dengan @';
st.input = '@'; st.pop = { title: 'skill', items: rank(''), sel: 0 }; push(1.0);
st.input = '@u'; st.pop.items = rank('u'); push(0.4);
st.input = '@ui'; st.pop.items = rank('ui'); push(0.5);
st.pop.sel = 1; push(0.7);
st.input = '@ui-ux-pro-max '; st.pop = null; push(0.6);
typeText('buat landing page toko kopi', 0.055); push(0.6);

st.scene = 'chat'; st.cap = '3/4  Agent bekerja, kamu yang memberi izin';
st.entries.push({ k: 'user', t: st.input }, { k: 'sys', t: 'skill dimuat: ui-ux-pro-max' }); st.input = '';
st.busy = 'berpikir...'; for (let i = 0; i < 13; i++) { st.spin = i; push(0.1); }
st.busy = null; st.entries.push({ k: 'asst', t: 'Aku jalankan pencarian design system dari skill dulu, lalu menulis halamannya.' }); push(1.2);
st.entries.push({ k: 'tool', t: '$ python3 scripts/search.py "coffee shop" --design-system', out: 'Pola: hero + menu + lokasi\nPalet: espresso #3b2a20, krem #f4ead8\n[exit code: 0]' }); push(1.8);
st.perm = 'ask'; push(2.0); st.perm = 'y'; push(0.7); st.perm = null;
st.entries.push({ k: 'tool', t: 'write index.html', out: 'ditulis 8120 byte ke ~/toko-kopi/index.html' }); push(1.1);
st.entries.push({ k: 'asst', t: 'Selesai. Buka index.html di browser untuk melihat halamannya.' }); push(2.6);

st.exit = true; st.cap = '4/4  Lanjutkan sesi kapan saja'; push(4.4);
fades('outro', true); KF.push({ s: { card: 'outro', fade: 1 }, d: 3.2 }); fades('outro', false);

// ---------------------------------------------------------------- PNG
const CRC = new Int32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
const crc32 = (b) => { let c = -1; for (let i = 0; i < b.length; i++) c = CRC[(c ^ b[i]) & 255] ^ (c >>> 8); return (c ^ -1) >>> 0; };
function png(buf) {
  const raw = Buffer.alloc((W * 3 + 1) * H);
  for (let y = 0; y < H; y++) buf.copy(raw, y * (W * 3 + 1) + 1, y * W * 3, (y + 1) * W * 3);
  const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc32(td)); return Buffer.concat([l, td, c]); };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(W, 0); ihdr.writeUInt32BE(H, 4); ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw, { level: 4 })), chunk('IEND', Buffer.alloc(0))]);
}

// ---------------------------------------------------------------- render
const TOTAL = KF.reduce((n, k) => n + Math.max(1, Math.round(k.d * FPS)), 0);
async function frames(sink) {
  let prev = null, f = 0;
  for (let ki = 0; ki < KF.length; ki++) {
    const k = KF[ki], n = Math.max(1, Math.round(k.d * FPS));
    for (let j = 0; j < n; j++, f++) {
      const cur = k.s.typing ? true : Math.floor((f / FPS) * 2) % 2 === 0, key = ki + ':' + cur;
      if (key !== prev) { draw(k.s, cur); prev = key; }
      await sink(FB, f);
    }
  }
}
const bar = (f) => process.stdout.write(`\r  frame ${f + 1}/${TOTAL}  (${Math.round(((f + 1) / TOTAL) * 100)}%)   `);

(async () => {
  if (has('still')) {
    const i = KF.findIndex((k) => k.s.perm === 'y'); draw(KF[i].s, true);
    const f = typeof val('still', true) === 'string' ? val('still') : 'cakra-demo.png';
    fs.writeFileSync(f, png(FB)); console.log('pratinjau ditulis:', f); return;
  }
  if (has('png-dir')) {
    const dir = val('png-dir', 'frames'); fs.mkdirSync(dir, { recursive: true });
    await frames(async (b, f) => { fs.writeFileSync(`${dir}/f${String(f).padStart(5, '0')}.png`, png(b)); if (f % 15 === 0) bar(f); });
    console.log(`\nselesai: ${TOTAL} frame di ${dir}/  (gabungkan: ffmpeg -framerate ${FPS} -i ${dir}/f%05d.png -pix_fmt yuv420p out.mp4)`); return;
  }
  if (spawnSync('ffmpeg', ['-version']).status !== 0) {
    console.error('ffmpeg tidak ditemukan. Di Termux: pkg install ffmpeg\nAtau: node cakra-demo.js --still (pratinjau) / --png-dir frames'); process.exit(1);
  }
  const sc = SCALE < 1 ? `scale=trunc(iw*${SCALE}/2)*2:-2:flags=lanczos` : null;
  const vf = GIF
    ? `fps=15,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160[p];[b][p]paletteuse=dither=bayer:bayer_scale=4`
    : [sc, 'format=yuv420p'].filter(Boolean).join(',');
  const enc = GIF ? [] : ['-c:v', 'libx264', '-preset', has('fast') ? 'ultrafast' : 'veryfast', '-crf', has('fast') ? '24' : '19', '-movflags', '+faststart'];
  const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', `${W}x${H}`, '-r', String(FPS), '-i', '-', '-vf', vf, ...enc, OUT], { stdio: ['pipe', 'inherit', 'inherit'] });
  const done = new Promise((res) => ff.on('close', res));
  ff.stdin.on('error', () => {});
  console.log(`Merender ${TOTAL} frame (${(TOTAL / FPS).toFixed(1)} detik, ${FPS} fps) -> ${OUT}`);
  await frames((b, f) => new Promise((res) => { ff.stdin.write(b, res); if (f % 15 === 0) bar(f); }));
  ff.stdin.end(); const code = await done; console.log('\n' + (code === 0 ? `selesai: ${OUT}` : `ffmpeg gagal (kode ${code})`));
  process.exit(code);
})();
