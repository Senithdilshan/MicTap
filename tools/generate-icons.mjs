// MicTap icon generator — self-contained, no external dependencies.
// Renders a microphone glyph with anti-aliasing (supersampling) and writes:
//   - app icons: 32x32.png, 128x128.png, 128x128@2x.png, icon.png, icon.ico, icon.icns
//   - tray icons: tray-active.png, tray-muted.png
// PNG/ICO/ICNS containers are written by hand using Node's built-in zlib only.
//
// Run:  node tools/generate-icons.mjs
import zlib from "node:zlib";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const OUT = path.join(__dirname, "..", "src-tauri", "icons");
fs.mkdirSync(OUT, { recursive: true });

// ---------- geometry helpers (normalized 0..1 coordinates) ----------
function sdSegment(px, py, ax, ay, bx, by) {
  const pax = px - ax, pay = py - ay;
  const bax = bx - ax, bay = by - ay;
  const h = Math.max(0, Math.min(1, (pax * bax + pay * bay) / (bax * bax + bay * bay)));
  const dx = pax - bax * h, dy = pay - bay * h;
  return Math.hypot(dx, dy);
}

// Is a normalized point inside the microphone body/cradle/stem/base?
function insideMic(x, y) {
  // body capsule
  if (sdSegment(x, y, 0.5, 0.26, 0.5, 0.38) < 0.12) return true;
  // cradle: lower half of a ring hugging the body
  const dr = Math.hypot(x - 0.5, y - 0.42);
  if (y >= 0.42 && Math.abs(dr - 0.2) < 0.028) return true;
  // stem
  if (sdSegment(x, y, 0.5, 0.62, 0.5, 0.75) < 0.028) return true;
  // base
  if (sdSegment(x, y, 0.36, 0.79, 0.64, 0.79) < 0.028) return true;
  return false;
}

function insideSlash(x, y) {
  return sdSegment(x, y, 0.2, 0.2, 0.8, 0.8) < 0.055;
}

// Rounded-square background mask with corner radius r (normalized).
function insideRoundedSquare(x, y, r) {
  const qx = Math.abs(x - 0.5) - (0.5 - r);
  const qy = Math.abs(y - 0.5) - (0.5 - r);
  const ax = Math.max(qx, 0), ay = Math.max(qy, 0);
  const outside = Math.hypot(ax, ay) + Math.min(Math.max(qx, qy), 0);
  return outside < r;
}

// ---------- rasterizer ----------
// opts: { mic:[r,g,b], slash:[r,g,b]|null, bg:{c1,c2,radius}|null }
function render(size, opts) {
  const ss = 4; // supersampling factor
  const rgba = Buffer.alloc(size * size * 4);
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      let bgCov = 0, micCov = 0, slashCov = 0;
      for (let sy = 0; sy < ss; sy++) {
        for (let sx = 0; sx < ss; sx++) {
          const x = (px + (sx + 0.5) / ss) / size;
          const y = (py + (sy + 0.5) / ss) / size;
          if (opts.bg && insideRoundedSquare(x, y, opts.bg.radius)) bgCov++;
          if (insideMic(x, y)) micCov++;
          if (opts.slash && insideSlash(x, y)) slashCov++;
        }
      }
      const n = ss * ss;
      // composite layers back-to-front: bg, mic, slash
      let r = 0, g = 0, b = 0, a = 0;
      if (opts.bg) {
        const t = py / size; // vertical gradient
        const c1 = opts.bg.c1, c2 = opts.bg.c2;
        const br = c1[0] + (c2[0] - c1[0]) * t;
        const bg = c1[1] + (c2[1] - c1[1]) * t;
        const bb = c1[2] + (c2[2] - c1[2]) * t;
        [r, g, b, a] = over(r, g, b, a, br, bg, bb, bgCov / n);
      }
      [r, g, b, a] = over(r, g, b, a, opts.mic[0], opts.mic[1], opts.mic[2], micCov / n);
      if (opts.slash) {
        [r, g, b, a] = over(r, g, b, a, opts.slash[0], opts.slash[1], opts.slash[2], slashCov / n);
      }
      const i = (py * size + px) * 4;
      rgba[i] = Math.round(r);
      rgba[i + 1] = Math.round(g);
      rgba[i + 2] = Math.round(b);
      rgba[i + 3] = Math.round(a * 255);
    }
  }
  return rgba;
}

// alpha "over" compositing (src over dst), alphas in 0..1, colors 0..255
function over(dr, dg, db, da, sr, sg, sb, sa) {
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return [0, 0, 0, 0];
  const r = (sr * sa + dr * da * (1 - sa)) / outA;
  const g = (sg * sa + dg * da * (1 - sa)) / outA;
  const b = (sb * sa + db * da * (1 - sa)) / outA;
  return [r, g, b, outA];
}

// ---------- PNG encoder ----------
const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crc]);
}
function encodePNG(size, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // color type RGBA
  ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  // raw scanlines with filter byte 0
  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, y * stride + stride);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", idat), chunk("IEND", Buffer.alloc(0))]);
}

// ---------- ICO (PNG-embedded) ----------
function encodeICO(pngs) {
  // pngs: [{size, buf}]
  const count = pngs.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // type icon
  header.writeUInt16LE(count, 4);
  const entries = Buffer.alloc(16 * count);
  let offset = 6 + 16 * count;
  const bodies = [];
  pngs.forEach((p, i) => {
    const e = i * 16;
    entries[e] = p.size >= 256 ? 0 : p.size;
    entries[e + 1] = p.size >= 256 ? 0 : p.size;
    entries[e + 2] = 0; // palette
    entries[e + 3] = 0; // reserved
    entries.writeUInt16LE(1, e + 4); // planes
    entries.writeUInt16LE(32, e + 6); // bpp
    entries.writeUInt32LE(p.buf.length, e + 8);
    entries.writeUInt32LE(offset, e + 12);
    offset += p.buf.length;
    bodies.push(p.buf);
  });
  return Buffer.concat([header, entries, ...bodies]);
}

// ---------- ICNS (PNG-embedded) ----------
function encodeICNS(map) {
  // map: [{type:'ic07', buf}]
  const parts = [];
  for (const m of map) {
    const len = 8 + m.buf.length;
    const head = Buffer.alloc(8);
    head.write(m.type, 0, "ascii");
    head.writeUInt32BE(len, 4);
    parts.push(head, m.buf);
  }
  const body = Buffer.concat(parts);
  const header = Buffer.alloc(8);
  header.write("icns", 0, "ascii");
  header.writeUInt32BE(8 + body.length, 4);
  return Buffer.concat([header, body]);
}

// ---------- palette ----------
const INDIGO_1 = [88, 101, 242];   // #5865F2
const INDIGO_2 = [71, 82, 196];    // #4752C4
const WHITE = [255, 255, 255];
const GREEN = [59, 165, 93];       // #3BA55D live
const RED = [237, 66, 69];         // #ED4245 muted

const appOpts = { mic: WHITE, slash: null, bg: { c1: INDIGO_1, c2: INDIGO_2, radius: 0.22 } };

function png(size, opts) {
  return encodePNG(size, render(size, opts));
}
function write(name, buf) {
  fs.writeFileSync(path.join(OUT, name), buf);
  console.log("  wrote", name, `(${buf.length} bytes)`);
}

console.log("Rendering app icons...");
const sizes = [16, 32, 48, 64, 128, 256, 512, 1024];
const appPngs = {};
for (const s of sizes) appPngs[s] = png(s, appOpts);

// Tauri-convention PNG names
write("32x32.png", appPngs[32]);
write("128x128.png", appPngs[128]);
write("128x128@2x.png", appPngs[256]);
write("icon.png", appPngs[512]);

console.log("Building icon.ico...");
write("icon.ico", encodeICO([16, 32, 48, 64, 128, 256].map((s) => ({ size: s, buf: appPngs[s] }))));

console.log("Building icon.icns...");
write(
  "icon.icns",
  encodeICNS([
    { type: "icp4", buf: appPngs[16] },
    { type: "icp5", buf: appPngs[32] },
    { type: "ic07", buf: appPngs[128] },
    { type: "ic08", buf: appPngs[256] },
    { type: "ic09", buf: appPngs[512] },
    { type: "ic10", buf: appPngs[1024] },
    { type: "ic11", buf: appPngs[32] },
    { type: "ic12", buf: appPngs[64] },
    { type: "ic13", buf: appPngs[256] },
    { type: "ic14", buf: appPngs[512] },
  ])
);

console.log("Rendering tray icons...");
write("tray-active.png", png(64, { mic: GREEN, slash: null, bg: null }));
write("tray-muted.png", png(64, { mic: RED, slash: WHITE, bg: null }));

console.log("Done. Icons written to", OUT);
