// The covers of the demo, drawn here: a picture of someone else could not be published with it.
// Each is a motif in five colors, varied by a seed, with the title over it. The same work always gets the same cover.

/** Background, three colors of the drawing, and the ink of the words. */
const HUES = {
  dusk: ["#1b1436", "#4a2a6b", "#a83f6f", "#f0795b", "#ffe2b0"],
  sea: ["#06263a", "#0d4a63", "#1b7f8c", "#63c1b0", "#f4f0d0"],
  ember: ["#1c0f12", "#5a1720", "#b3322c", "#f07a2e", "#ffe0a3"],
  moss: ["#10201a", "#1f4434", "#4b7a4a", "#a9b665", "#f3eecb"],
  ice: ["#0f1d3a", "#274c86", "#5c93c9", "#b4d8ec", "#ffffff"],
  sand: ["#3a2416", "#8a4b2a", "#c98446", "#ecc27e", "#fff3d6"],
  plum: ["#1d0d26", "#4b1f55", "#8c3a86", "#d983b5", "#ffe3ee"],
  noir: ["#0c0c0f", "#25262d", "#5b5d68", "#b8b9c2", "#f5f2ea"],
  candy: ["#2a1055", "#6a2fb5", "#f0478f", "#ffb03a", "#fff4d4"],
  mint: ["#0d2b2b", "#17605a", "#39ab92", "#a4e3c1", "#fdfbe9"],
  neon: ["#05060f", "#1a1446", "#5b2df0", "#12d6df", "#f6f7ff"],
  blood: ["#120507", "#3a0a12", "#8e1224", "#e5383b", "#f7e7d8"],
  paper: ["#f3ead8", "#dccbab", "#c9533b", "#2f4a5f", "#1c1b1a"],
  sky: ["#e9f1f4", "#b9d7e2", "#5fa0bd", "#e5704b", "#18303d"],
  rose: ["#fbe6df", "#f2b8ab", "#d9636b", "#7d2f4f", "#2c1326"],
  lemon: ["#fdf3c9", "#f7d25c", "#ee8e3c", "#36685f", "#17302f"],
} as const;
export type Hue = keyof typeof HUES;

/** Fonts that a computer already has, and how wide a letter of each is, in its own size. */
const FACES = {
  serif: ["Georgia,'Times New Roman',serif", 700, 0.56, false],
  slab: ["Rockwell,'Roboto Slab',Georgia,serif", 700, 0.57, false],
  heavy: ["Impact,'Arial Narrow',sans-serif", 400, 0.5, true],
  wide: ["'Segoe UI Black','Arial Black',Arial,sans-serif", 900, 0.64, false],
  thin: ["'Segoe UI Light','Segoe UI',Helvetica,sans-serif", 300, 0.66, true],
  mono: ["Consolas,'Courier New',monospace", 700, 0.57, false],
  hand: ["'Segoe Print','Comic Sans MS',cursive", 700, 0.64, false],
} as const;
export type Face = keyof typeof FACES;

type Paint = readonly string[];
type Draw = (w: number, h: number, p: Paint, r: () => number) => string;

/** Numbers from 0 to 1 that are always the same for the same text. */
export function seeded(text: string) {
  let a = [...text].reduce((h, c) => Math.imul(h ^ c.codePointAt(0)!, 16777619), 2166136261) >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const n = (v: number) => Math.round(v * 10) / 10;
const times = (count: number, draw: (i: number) => string) => Array.from({ length: Math.ceil(count) }, (_, i) => draw(i)).join("");
const rect = (x: number, y: number, w: number, h: number, fill: string, more = "") => `<rect x="${n(x)}" y="${n(y)}" width="${n(w)}" height="${n(h)}" fill="${fill}" ${more}/>`;
const disc = (x: number, y: number, r: number, fill: string, more = "") => `<circle cx="${n(x)}" cy="${n(y)}" r="${n(r)}" fill="${fill}" ${more}/>`;
const ring = (x: number, y: number, r: number, stroke: string, width: number, more = "") => `<circle cx="${n(x)}" cy="${n(y)}" r="${n(r)}" fill="none" stroke="${stroke}" stroke-width="${n(width)}" ${more}/>`;
const poly = (points: number[], fill: string, more = "") => `<polygon points="${points.map(n).join(" ")}" fill="${fill}" ${more}/>`;
const path = (d: string, fill: string, more = "") => `<path d="${d}" fill="${fill}" ${more}/>`;
const curve = (d: string, stroke: string, width: number, more = "") => path(d, "none", `stroke="${stroke}" stroke-width="${n(width)}" stroke-linecap="round" ${more}`);
const fade = (id: string, from: string, to: string, more = 'x1="0" y1="0" x2="0" y2="1"') => `<linearGradient id="${id}" ${more}><stop offset="0" stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient>`;
const sky = (w: number, h: number, from: string, to: string) => fade("s", from, to) + rect(0, 0, w, h, "url(#s)");
const stars = (count: number, w: number, h: number, fill: string, r: () => number) => times(count, () => disc(r() * w, r() * h, 0.4 + r() * 1.1, fill, `opacity="${n(0.3 + r() * 0.7)}"`));
/** A line of hills across the picture, filled down to its bottom. */
function hills(w: number, h: number, y: number, tall: number, fill: string, r: () => number) {
  const [a, b, c] = [r() * 6, 1.2 + r() * 1.6, r() * 6];
  let d = `M0 ${h}`;
  for (let x = 0; x <= w + 8; x += 8) d += `L${x} ${n(y - tall * (0.6 * Math.sin(a + (x / w) * b * 3) + 0.4 * Math.sin(c + (x / w) * b * 7)))}`;
  return path(`${d}L${w} ${h}Z`, fill);
}
/** Someone small, seen from behind. */
const figure = (x: number, y: number, s: number, fill: string) => disc(x, y - s * 0.86, s * 0.15, fill) + path(`M${n(x - s * 0.2)} ${n(y)}L${n(x - s * 0.16)} ${n(y - s * 0.62)}Q${n(x)} ${n(y - s * 0.78)} ${n(x + s * 0.16)} ${n(y - s * 0.62)}L${n(x + s * 0.2)} ${n(y)}Z`, fill);

const MOTIFS = {
  moon: (w, h, p, r) => sky(w, h, p[0], p[1]) + stars(46, w, h * 0.6, p[4], r) + disc(w * (0.35 + r() * 0.35), h * 0.37, w * 0.23, p[3]) + disc(w * 0.5, h * 0.33, w * 0.05, p[2], 'opacity=".25"') + hills(w, h, h * 0.66, 16, p[2], r) + hills(w, h, h * 0.76, 14, p[1], r) + hills(w, h, h * 0.87, 10, p[0], r),
  city: (w, h, p, r) => {
    const row = (y: number, fill: string, light: string, wide: number) => times(w / wide + 1, (i) => {
      const [tall, x] = [h * (0.12 + r() * 0.26), i * wide - 6];
      return rect(x, y - tall, wide - 2, h, fill) + times(16, (k) => (r() > 0.55 ? rect(x + 4 + (k % 3) * (wide / 3.4), y - tall + 7 + Math.floor(k / 3) * 11, 3.4, 5, light, `opacity="${n(0.4 + r() * 0.6)}"`) : ""));
    });
    return sky(w, h, p[1], p[2]) + disc(w * (0.3 + r() * 0.4), h * 0.42, w * 0.2, p[3]) + row(h * 0.78, p[1], p[2], 26) + row(h * 0.92, p[0], p[3], 36);
  },
  waves: (w, h, p, r) => {
    const s = w / (4 + Math.floor(r() * 2));
    return rect(0, 0, w, h, p[1]) + disc(w * 0.68, h * 0.26, w * 0.17, p[3]) + times((h * 0.62) / (s / 2) + 2, (y) => times(w / s + 2, (x) => [1, 0.76, 0.52, 0.28].map((k, i) => disc(x * s + (y % 2 ? 0 : -s / 2), h * 0.44 + (y * s) / 2, (s / 2) * k, [p[4], p[2], p[0], p[3]][i])).join("")));
  },
  arches: (w, h, p, r) => {
    const flip = r() > 0.5;
    return rect(0, 0, w, h, p[0]) + times(6, (i) => {
      const a = w * (0.47 - i * 0.075);
      return path(`M${n(w / 2 - a)} ${h}V${n(h * 0.3 + a)}A${n(a)} ${n(a)} 0 01${n(w / 2 + a)} ${n(h * 0.3 + a)}V${h}Z`, [p[1], p[2], p[3], p[4], p[2], p[0]][flip ? 5 - i : i]);
    }) + figure(w / 2, h * 0.96, w * 0.16, flip ? p[0] : p[3]);
  },
  rays: (w, h, p, r) => {
    const [x, y, turn] = [w / 2, h * 0.5, r()];
    return rect(0, 0, w, h, p[1]) + times(20, (i) => {
      const [a, b] = [((i + turn) * Math.PI) / 10, ((i + turn + 0.5) * Math.PI) / 10];
      return poly([x, y, x + Math.cos(a) * h, y + Math.sin(a) * h, x + Math.cos(b) * h, y + Math.sin(b) * h], i % 2 ? p[2] : p[0], 'opacity=".75"');
    }) + disc(x, y, w * 0.29, p[3]) + disc(x, y, w * 0.215, p[4]) + disc(x, y, w * 0.13, p[2]) + disc(x, y, w * 0.05, p[0]);
  },
  orbit: (w, h, p, r) => sky(w, h, p[0], p[1]) + stars(70, w, h, p[4], r) + times(4, (i) => {
    const [a, t] = [w * (0.24 + i * 0.13), r() * 6.28];
    const [x, y] = [Math.cos(t) * a, Math.sin(t) * a * 0.36];
    return `<g transform="translate(${n(w / 2)} ${n(h * 0.46)}) rotate(-24)"><ellipse rx="${n(a)}" ry="${n(a * 0.36)}" fill="none" stroke="${p[3]}" stroke-width=".9" opacity=".6"/>${disc(x, y, 4 + r() * 8, p[2 + (i % 3)])}</g>`;
  }) + disc(w / 2, h * 0.46, w * 0.13, p[3]) + path(`M${n(w * 0.37)} ${n(h * 0.46)}a${n(w * 0.13)} ${n(w * 0.13)} 0 00${n(w * 0.26)} 0z`, p[2]),
  forest: (w, h, p, r) => sky(w, h, p[3], p[1]) + disc(w * 0.5, h * 0.36, w * 0.16, p[4], 'opacity=".85"') + [p[2], p[1], p[0]].map((fill, k) => times(9 - k * 2, (i) => {
    const [x, tall, half] = [((i + r() * 0.7) * w) / (8 - k * 2), h * (0.2 + k * 0.07 + r() * 0.12), w * (0.07 + k * 0.022)];
    const y = h * (0.74 + k * 0.13);
    return poly([x, y - tall, x + half, y, x - half, y], fill) + rect(x - half, y - 1, half * 2, h, fill);
  }) + rect(0, h * (0.74 + k * 0.13) - 2, w, h, fill)).join("") + figure(w * 0.5, h * 0.96, w * 0.11, p[3]),
  cubes: (w, h, p, r) => {
    const s = w / (7 + Math.floor(r() * 3));
    return rect(0, 0, w, h, p[0]) + times(h / (s * 1.5) + 2, (j) => times(w / (s * 1.732) + 2, (i) => {
      const [x, y, dx] = [i * s * 1.732 + (j % 2 ? s * 0.866 : 0), j * s * 1.5, s * 0.866];
      if (r() < 0.16) return "";
      const warm = r() < 0.16;
      return poly([x, y - s, x + dx, y - s / 2, x, y, x - dx, y - s / 2], warm ? p[4] : p[3]) + poly([x - dx, y - s / 2, x, y, x, y + s, x - dx, y + s / 2], warm ? p[3] : p[2]) + poly([x + dx, y - s / 2, x, y, x, y + s, x + dx, y + s / 2], p[1]);
    }));
  },
  eye: (w, h, p, r) => {
    const y = h * 0.46;
    const lid = (k: number) => `M${n(w * (0.5 - k))} ${n(y)}Q${n(w / 2)} ${n(y - w * k * 0.95)} ${n(w * (0.5 + k))} ${n(y)}Q${n(w / 2)} ${n(y + w * k * 0.95)} ${n(w * (0.5 - k))} ${n(y)}Z`;
    return rect(0, 0, w, h, p[0]) + times(7, (i) => path(lid(0.95 - i * 0.08), i % 2 ? p[0] : p[1])) + path(lid(0.4), p[4]) + disc(w / 2, y, w * 0.17, p[2]) + times(24, (i) => `<path d="M${n(w / 2)} ${n(y)}v${n(-w * 0.165)}" stroke="${p[3]}" stroke-width="${n(0.6 + r())}" transform="rotate(${i * 15} ${n(w / 2)} ${n(y)})"/>`) + disc(w / 2, y, w * 0.08, p[0]) + disc(w * 0.54, y - w * 0.05, w * 0.024, p[4]);
  },
  stairs: (w, h, p, r) => {
    const steps = 7 + Math.floor(r() * 3);
    const [a, b] = [w / steps, (h * 0.46) / steps];
    return sky(w, h, p[1], p[2]) + disc(w * 0.76, h * 0.27, w * 0.2, p[3]) + times(steps, (i) => rect(i * a, h * 0.9 - (i + 1) * b, a + 0.5, h, i % 2 ? p[0] : p[1]) + rect(i * a, h * 0.9 - (i + 1) * b, a + 0.5, 3, p[3])) + figure(a * (steps - 1.5), h * 0.9 - (steps - 1) * b, w * 0.17, p[4]);
  },
  petals: (w, h, p, r) => {
    const count = 10 + Math.floor(r() * 5);
    const [x, y] = [w / 2, h * 0.45];
    const round = (k: number, fill: string, by: number) => times(count, (i) => `<ellipse cx="${n(x)}" cy="${n(y - w * k)}" rx="${n(w * k * 0.42)}" ry="${n(w * k * 0.92)}" fill="${fill}" opacity=".88" transform="rotate(${n(((i + by) * 360) / count)} ${n(x)} ${n(y)})"/>`);
    return rect(0, 0, w, h, p[0]) + round(0.3, p[1], 0) + round(0.225, p[2], 0.5) + round(0.14, p[3], 0) + disc(x, y, w * 0.075, p[4]);
  },
  lighthouse: (w, h, p, r) => sky(w, h, p[0], p[1]) + stars(40, w, h * 0.6, p[4], r) + poly([w * 0.62, h * 0.33, -w * 0.3, h * 0.16, -w * 0.3, h * 0.46], p[4], 'opacity=".28"') + poly([w * 0.62, h * 0.33, w * 1.3, h * 0.24, w * 1.3, h * 0.42], p[4], 'opacity=".16"') + hills(w, h, h * 0.76, 7, p[2], r) + poly([w * 0.55, h * 0.37, w * 0.69, h * 0.37, w * 0.735, h * 0.82, w * 0.505, h * 0.82], p[4]) + times(3, (i) => poly([w * (0.541 - i * 0.0145), h * (0.45 + i * 0.13), w * (0.699 + i * 0.0145), h * (0.45 + i * 0.13), w * (0.7055 + i * 0.0145), h * (0.51 + i * 0.13), w * (0.5345 - i * 0.0145), h * (0.51 + i * 0.13)], p[3])) + rect(w * 0.565, h * 0.305, w * 0.11, h * 0.065, p[3]) + poly([w * 0.545, h * 0.305, w * 0.62, h * 0.255, w * 0.695, h * 0.305], p[0]) + hills(w, h, h * 0.84, 9, p[1], r) + hills(w, h, h * 0.92, 6, p[0], r),
  blocks: (w, h, p, r) => {
    const s = w / 4;
    return rect(0, 0, w, h, p[0]) + times(h / s, (j) => times(4, (i) => {
      const [x, y, k] = [i * s, j * s, Math.floor(r() * 6)];
      const [a, b] = [p[1 + Math.floor(r() * 3)], p[1 + Math.floor(r() * 4)]];
      const turn = `transform="rotate(${Math.floor(r() * 4) * 90} ${n(x + s / 2)} ${n(y + s / 2)})"`;
      const quarter = (z: number, fill: string) => path(`M${n(x)} ${n(y)}h${n(z)}a${n(z)} ${n(z)} 0 01${n(-z)} ${n(z)}z`, fill, turn);
      return (k > 4 ? "" : rect(x, y, s, s, k ? a : p[0])) + (k === 0 ? disc(x + s / 2, y + s / 2, s * 0.36, b) : k < 4 ? quarter(s, b) + (k === 2 ? quarter(s * 0.5, p[0]) : "") : poly([x, y, x + s, y, x, y + s], b, turn));
    }));
  },
  blade: (w, h, p, r) => {
    const tilt = r() > 0.5 ? 1 : -1;
    return sky(w, h, p[0], p[1]) + disc(w / 2, h * 0.42, w * 0.34, p[3]) + `<g transform="rotate(${n(tilt * (24 + r() * 12))} ${n(w / 2)} ${n(h * 0.42)})">${poly([w * 0.485, -h * 0.1, w * 0.53, -h * 0.02, w * 0.52, h * 0.68, w * 0.485, h * 0.68], p[4]) + poly([w * 0.485, -h * 0.1, w * 0.5, -h * 0.02, w * 0.5, h * 0.68, w * 0.485, h * 0.68], p[2], 'opacity=".45"') + rect(w * 0.42, h * 0.68, w * 0.165, h * 0.018, p[2]) + rect(w * 0.482, h * 0.698, w * 0.042, h * 0.17, p[0])}</g>` + times(9, () => path(`M${n(r() * w)} ${n(h * (0.1 + r() * 0.7))}q5 -5 10 0q-5 5 -10 0z`, p[2 + Math.floor(r() * 2)])) + hills(w, h, h * 0.93, 5, p[0], r);
  },
  vinyl: (w, h, p, r) => {
    const [x, y, s] = [w * (0.36 + r() * 0.28), h * 0.45, Math.min(w, h) * 0.42];
    return rect(0, 0, w, h, p[2]) + rect(0, h * (0.35 + r() * 0.2), w, h, p[1]) + disc(x, y, s, p[0]) + times(7, (i) => ring(x, y, s * (0.92 - i * 0.075), p[1], 0.9)) + disc(x, y, s * 0.36, p[3]) + path(`M${n(x - s * 0.36)} ${n(y)}a${n(s * 0.36)} ${n(s * 0.36)} 0 00${n(s * 0.72)} 0z`, p[4]) + disc(x, y, s * 0.05, p[0]);
  },
  bars: (w, h, p, r) => {
    const count = 17;
    const s = w / count;
    return rect(0, 0, w, h, p[0]) + times(count, (i) => {
      const tall = h * (0.05 + 0.26 * Math.abs(Math.sin(i * 0.5 + r() * 1.4)));
      return rect(i * s + s * 0.18, h * 0.44 - tall, s * 0.64, tall * 2, i % 3 ? p[2] : p[3], `rx="${n(s * 0.32)}"`);
    }) + rect(0, h * 0.44 - 0.7, w, 1.4, p[4], 'opacity=".5"');
  },
  door: (w, h, p, r) => {
    const x = w * (0.4 + r() * 0.2);
    const [a, y, b] = [w * 0.12, h * 0.6, h * 0.27];
    return rect(0, 0, w, h, p[0]) + rect(0, y, w, h, p[1]) + times(5, (i) => rect(0, i * h * 0.12, w, 1, p[1])) + poly([x - a, y, x + a, y, x + a * 3.6, h, x - a * 3.6, h], p[3], 'opacity=".6"') + rect(x - a - 5, y - b - 5, a * 2 + 10, b + 5, p[2]) + rect(x - a, y - b, a * 2, b, p[4]) + figure(x, y + h * 0.05, w * 0.27, p[0]);
  },
  peaks: (w, h, p, r) => sky(w, h, p[1], p[3]) + disc(w * (0.25 + r() * 0.5), h * 0.27, w * 0.12, p[4]) + [0, 1, 2, 3].map((i) => {
    const [x, y, half] = [w * (0.12 + i * 0.27 + r() * 0.08), h * (0.32 + r() * 0.2), w * (0.34 + r() * 0.1)];
    const base = h * 0.86;
    return poly([x, y, x + half, base, x - half, base], p[1]) + poly([x, y, x + half, base, x + half * 0.12, base, x - half * 0.1, (y + base) / 2], p[2]) + poly([x, y, x + half * 0.24, y + (base - y) * 0.24, x + half * 0.04, y + (base - y) * 0.18, x - half * 0.12, y + (base - y) * 0.27, x - half * 0.22, y + (base - y) * 0.22], p[4]);
  }).join("") + hills(w, h, h * 0.86, 8, p[0], r),
  whale: (w, h, p, r) => sky(w, h, p[1], p[0]) + rect(0, 0, w, h * 0.24, p[3]) + path(`M0 ${n(h * 0.24)}q${n(w * 0.125)} -7 ${n(w * 0.25)} 0t${n(w * 0.25)} 0t${n(w * 0.25)} 0t${n(w * 0.25)} 0v9H0z`, p[2]) + path(`M${n(w * 0.4)} ${n(h * 0.225)}h${n(w * 0.17)}l-6 9h-${n(w * 0.11)}z`, p[0]) + poly([w * 0.48, h * 0.13, w * 0.48, h * 0.215, w * 0.56, h * 0.215], p[4]) + path(`M${n(w * 0.06)} ${n(h * 0.52)}C${n(w * 0.1)} ${n(h * 0.36)} ${n(w * 0.62)} ${n(h * 0.33)} ${n(w * 0.8)} ${n(h * 0.53)}q${n(w * 0.05)} -${n(h * 0.09)} ${n(w * 0.17)} -${n(h * 0.08)}q-${n(w * 0.05)} ${n(h * 0.13)} -${n(w * 0.17)} ${n(h * 0.13)}C${n(w * 0.6)} ${n(h * 0.68)} ${n(w * 0.12)} ${n(h * 0.68)} ${n(w * 0.06)} ${n(h * 0.52)}Z`, p[2]) + path(`M${n(w * 0.07)} ${n(h * 0.55)}C${n(w * 0.2)} ${n(h * 0.6)} ${n(w * 0.5)} ${n(h * 0.6)} ${n(w * 0.66)} ${n(h * 0.6)}C${n(w * 0.45)} ${n(h * 0.68)} ${n(w * 0.12)} ${n(h * 0.66)} ${n(w * 0.07)} ${n(h * 0.55)}Z`, p[4]) + disc(w * 0.2, h * 0.505, 2.6, p[0]) + times(16, () => disc(r() * w, h * (0.3 + r() * 0.6), 0.8 + r() * 2.4, p[3], 'opacity=".5"')),
  hexes: (w, h, p, r) => {
    const s = w / 8.6;
    return rect(0, 0, w, h, p[0]) + times(h / (s * 1.5) + 1, (j) => times(6, (i) => {
      const [x, y] = [i * s * 1.732 + (j % 2 ? s * 0.866 : 0), j * s * 1.5 + s * 0.4];
      const six = (k: number) => [0, 1, 2, 3, 4, 5].flatMap((a) => [x + Math.sin((a * Math.PI) / 3) * s * k, y + Math.cos((a * Math.PI) / 3) * s * k]);
      const k = r();
      return poly(six(0.94), k < 0.3 ? p[1] : k < 0.6 ? p[2] : k < 0.85 ? p[3] : p[4]) + (r() < 0.3 ? poly(six(0.44), p[0]) : "");
    }));
  },
  dots: (w, h, p, r) => {
    const [x, y, s] = [w * (0.3 + r() * 0.4), h * 0.42, w / 15];
    return sky(w, h, p[1], p[0]) + times(h / s, (j) => times(16, (i) => {
      const at = [i * s + (j % 2 ? s / 2 : 0), j * s];
      const k = 1 - Math.hypot(at[0] - x, at[1] - y) / (w * 0.62);
      return k > 0.06 ? disc(at[0], at[1], s * 0.62 * k + 0.4, k > 0.62 ? p[4] : k > 0.34 ? p[3] : p[2]) : "";
    }));
  },
  maze: (w, h, p, r) => {
    const s = w / 9;
    return rect(0, 0, w, h, p[0]) + times(h / s, (j) => times(9, (i) => {
      const [x, y] = [i * s, j * s];
      const [half, one] = [s / 2, r() > 0.5];
      const d = one ? `M${n(x + half)} ${n(y)}a${n(half)} ${n(half)} 0 01${n(-half)} ${n(half)}M${n(x + s)} ${n(y + half)}a${n(half)} ${n(half)} 0 00${n(-half)} ${n(half)}` : `M${n(x + half)} ${n(y)}a${n(half)} ${n(half)} 0 00${n(half)} ${n(half)}M${n(x)} ${n(y + half)}a${n(half)} ${n(half)} 0 01${n(half)} ${n(half)}`;
      return curve(d, [p[2], p[3], p[3], p[1]][Math.floor(r() * 4)], s * 0.3);
    }));
  },
  birds: (w, h, p, r) => sky(w, h, p[0], p[1]) + disc(w * 0.5, h * 0.4, w * 0.3, p[2]) + times(7, (i) => {
    const s = w * (0.09 + r() * 0.1);
    return `<g transform="translate(${n(w * (0.12 + r() * 0.76))} ${n(h * (0.14 + i * 0.095))}) rotate(${n(-20 + r() * 40)})">${poly([0, 0, -s * 1.3, -s * 0.9, -s * 0.1, -s * 0.2], p[3]) + poly([0, 0, s * 1.2, -s, s * 0.1, -s * 0.1], p[4]) + poly([-s * 0.5, s * 0.25, s * 0.95, s * 0.1, 0, -s * 0.24], p[3], 'opacity=".8"')}</g>`;
  }) + hills(w, h, h * 0.9, 8, p[0], r),
  rain: (w, h, p, r) => sky(w, h, p[1], p[0]) + times(70, () => {
    const [x, y, s] = [r() * w * 1.1, r() * h, 8 + r() * 16];
    return curve(`M${n(x)} ${n(y)}l${n(-s * 0.3)} ${n(s)}`, p[3], 0.9, `opacity="${n(0.25 + r() * 0.5)}"`);
  }) + path(`M${n(w * 0.17)} ${n(h * 0.5)}A${n(w * 0.33)} ${n(w * 0.33)} 0 01${n(w * 0.83)} ${n(h * 0.5)}q${n(-w * 0.055)} -11 ${n(-w * 0.11)} 0t${n(-w * 0.11)} 0t${n(-w * 0.11)} 0t${n(-w * 0.11)} 0t${n(-w * 0.11)} 0t${n(-w * 0.11)} 0z`, p[2]) + path(`M${n(w * 0.39)} ${n(h * 0.5)}Q${n(w * 0.42)} ${n(h * 0.34)} ${n(w * 0.5)} ${n(h * 0.281)}Q${n(w * 0.58)} ${n(h * 0.34)} ${n(w * 0.61)} ${n(h * 0.5)}q${n(-w * 0.055)} -11 ${n(-w * 0.11)} 0t${n(-w * 0.11)} 0z`, p[4]) + curve(`M${n(w / 2)} ${n(h * 0.5)}V${n(h * 0.72)}`, p[4], 2.4) + figure(w * 0.53, h * 0.84, w * 0.33, p[0]) + rect(0, h * 0.84, w, h, p[0]),
  cup: (w, h, p, r) => rect(0, 0, w, h, p[1]) + disc(w / 2, h * 0.44, w * 0.4, p[2]) + times(3, (i) => curve(`M${n(w * (0.4 + i * 0.1))} ${n(h * 0.38)}q${n(-9 - r() * 6)} -13 0 -26t0 -26`, p[4], 3.4, 'opacity=".85"')) + path(`M${n(w * 0.22)} ${n(h * 0.44)}h${n(w * 0.56)}q0 ${n(h * 0.18)} ${n(-w * 0.17)} ${n(h * 0.2)}h${n(-w * 0.22)}q${n(-w * 0.17)} ${n(-h * 0.02)} ${n(-w * 0.17)} ${n(-h * 0.2)}z`, p[4]) + path(`M${n(w * 0.225)} ${n(h * 0.48)}h${n(w * 0.55)}l-3 ${n(h * 0.035)}h${n(-w * 0.52)}z`, p[3]) + rect(w * 0.36, h * 0.64, w * 0.28, h * 0.02, p[0]) + curve(`M${n(w * 0.66)} ${n(h * 0.42)}L${n(w * 0.9)} ${n(h * 0.2)}M${n(w * 0.7)} ${n(h * 0.42)}L${n(w * 0.95)} ${n(h * 0.23)}`, p[0], 3),
  tracks: (w, h, p, r) => sky(w, h, p[0], p[2]) + stars(26, w, h * 0.36, p[4], r) + hills(w, h, h * 0.52, 9, p[1], r) + rect(0, h * 0.54, w, h, p[0]) + times(11, (i) => {
    const k = (i / 10) ** 2;
    return rect(w * (0.47 - k * 0.42), h * (0.54 + k * 0.46), w * (0.06 + k * 0.84), 1 + k * 8, p[1]);
  }) + poly([w * 0.485, h * 0.54, w * 0.495, h * 0.54, w * 0.2, h, w * 0.12, h], p[3]) + poly([w * 0.505, h * 0.54, w * 0.515, h * 0.54, w * 0.88, h, w * 0.8, h], p[3]) + rect(w * 0.41, h * 0.4, w * 0.18, h * 0.15, p[1], 'rx="7"') + rect(w * 0.44, h * 0.42, w * 0.12, h * 0.05, p[3], 'rx="3"') + disc(w / 2, h * 0.51, w * 0.03, p[4]) + disc(w / 2, h * 0.51, w * 0.12, p[4], 'opacity=".2"'),
  boat: (w, h, p, r) => sky(w, h, p[2], p[3]) + disc(w * 0.5, h * 0.42, w * 0.25, p[4]) + rect(0, h * 0.57, w, h, p[1]) + times(12, (i) => {
    const a = w * (0.34 - i * 0.02) * (0.5 + r() * 0.6);
    return rect(w * 0.5 - a, h * (0.585 + i * 0.026), a * 2, 2.6, p[3], 'rx="1.3" opacity=".7"');
  }) + poly([w * 0.51, h * 0.27, w * 0.51, h * 0.54, w * 0.72, h * 0.54], p[0]) + poly([w * 0.49, h * 0.32, w * 0.49, h * 0.54, w * 0.35, h * 0.54], p[2]) + path(`M${n(w * 0.29)} ${n(h * 0.555)}h${n(w * 0.45)}q${n(-w * 0.03)} ${n(h * 0.05)} ${n(-w * 0.09)} ${n(h * 0.052)}h${n(-w * 0.27)}q${n(-w * 0.06)} 0 ${n(-w * 0.09)} ${n(-h * 0.052)}z`, p[0]),
  cat: (w, h, p, r) => rect(0, 0, w, h, p[2]) + disc(w * (0.3 + r() * 0.4), h * 0.27, w * 0.24, p[3]) + path(`M${n(w * 0.16)} ${h}V${n(h * 0.55)}Q${n(w * 0.17)} ${n(h * 0.41)} ${n(w * 0.21)} ${n(h * 0.29)}L${n(w * 0.38)} ${n(h * 0.38)}Q${n(w * 0.5)} ${n(h * 0.36)} ${n(w * 0.62)} ${n(h * 0.38)}L${n(w * 0.79)} ${n(h * 0.29)}Q${n(w * 0.83)} ${n(h * 0.41)} ${n(w * 0.84)} ${n(h * 0.55)}V${h}Z`, p[0]) + [0.36, 0.64].map((x) => `<ellipse cx="${n(w * x)}" cy="${n(h * 0.52)}" rx="${n(w * 0.085)}" ry="${n(w * 0.075)}" fill="${p[3]}"/><ellipse cx="${n(w * x)}" cy="${n(h * 0.52)}" rx="${n(w * 0.02)}" ry="${n(w * 0.066)}" fill="${p[0]}"/>`).join("") + path(`M${n(w * 0.47)} ${n(h * 0.59)}h${n(w * 0.06)}l${n(-w * 0.03)} 6z`, p[2]) + times(6, (i) => curve(`M${n(w * (i < 3 ? 0.4 : 0.6))} ${n(h * 0.61)}l${n(w * (i < 3 ? -0.3 : 0.3))} ${((i % 3) - 1) * 9}`, p[4], 1, 'opacity=".7"')),
  mask: (w, h, p, r) => {
    const y = h * 0.44;
    const half = (side: 0 | 1, fill: string) => path(`M${n(w / 2)} ${n(y - w * 0.44)}Q${n(w * (side ? 0.88 : 0.12))} ${n(y - w * 0.42)} ${n(w * (side ? 0.86 : 0.14))} ${n(y)}Q${n(w * (side ? 0.8 : 0.2))} ${n(y + w * 0.46)} ${n(w / 2)} ${n(y + w * 0.52)}Z`, fill);
    return sky(w, h, p[1], p[0]) + times(12, (i) => curve(`M0 ${n(i * h * 0.09 + r() * 6)}H${w}`, p[1], 1)) + half(0, p[4]) + half(1, p[2]) + disc(w * 0.34, y - w * 0.02, w * 0.09, p[0]) + disc(w * 0.34, y - w * 0.02, w * 0.035, p[3]) + rect(w * 0.575, y - w * 0.06, w * 0.18, w * 0.08, p[3], 'rx="3"') + poly([w * 0.5, y + w * 0.02, w * 0.56, y + w * 0.2, w * 0.5, y + w * 0.2], p[0]) + rect(w * 0.34, y + w * 0.29, w * 0.32, w * 0.035, p[0]) + times(5, (i) => rect(w * (0.375 + i * 0.06), y + w * 0.26, 1.6, w * 0.095, p[0]));
  },
  key: (w, h, p, r) => {
    const [x, y] = [w / 2, h * 0.38];
    const hole = (k: number, fill: string) => path(`M${n(x - w * 0.075 * k)} ${n(y + w * 0.1 * k)}L${n(x - w * 0.17 * k)} ${n(y + w * 0.62 * k)}H${n(x + w * 0.17 * k)}L${n(x + w * 0.075 * k)} ${n(y + w * 0.1 * k)}Z`, fill) + disc(x, y, w * 0.17 * k, fill);
    return rect(0, 0, w, h, p[0]) + times(9, (i) => ring(x, y + w * 0.18, w * (0.3 + i * 0.09), p[1], 2, `stroke-dasharray="${n(6 + r() * 30)} ${n(4 + r() * 9)}"`)) + hole(1.24, p[2]) + hole(1, p[4]) + figure(x, y + w * 0.6, w * 0.34, p[0]);
  },
  tower: (w, h, p, r) => sky(w, h, p[2], p[3]) + disc(w * (0.28 + r() * 0.44), h * 0.3, w * 0.2, p[4], 'opacity=".9"') + hills(w, h, h * 0.76, 12, p[2], r) + times(5, (i) => {
    const [half, y] = [w * (0.13 + i * 0.045), h * (0.3 + i * 0.115)];
    return rect(w / 2 - half * 0.68, y, half * 1.36, h * 0.116, p[1]) + times(3, (k) => rect(w / 2 - half * 0.45 + k * half * 0.36, y + h * 0.045, half * 0.18, h * 0.035, p[4])) + path(`M${n(w / 2 - half * 1.35)} ${n(y + 4)}Q${n(w / 2 - half * 0.7)} ${n(y - 1)} ${n(w / 2 - half * 0.4)} ${n(y - h * 0.035)}H${n(w / 2 + half * 0.4)}Q${n(w / 2 + half * 0.7)} ${n(y - 1)} ${n(w / 2 + half * 1.35)} ${n(y + 4)}Z`, p[0]);
  }) + rect(w / 2 - 1.5, h * 0.2, 3, h * 0.08, p[0]) + hills(w, h, h * 0.89, 6, p[0], r),
} satisfies Record<string, Draw>;
export type Motif = keyof typeof MOTIFS;

/** The title in lines that fit, as large as they can be. */
function fitted(title: string, wide: number, tall: number, most: number, each: number) {
  for (let size = most; ; size -= 1) {
    const lines: string[] = [];
    for (const word of title.split(" ")) {
      const last = lines.at(-1);
      if (last !== undefined && (last.length + 1 + word.length) * each * size <= wide) lines[lines.length - 1] = `${last} ${word}`;
      else lines.push(word);
    }
    if (size <= 9 || (lines.length * size * 1.08 <= tall && lines.every((l) => l.length * each * size <= wide))) return { size, lines };
  }
}
const plain = (text: string) => text.replace(/[&<>]/g, (c) => `&#${c.charCodeAt(0)};`);
const asFile = (w: number, h: number, body: string) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${w * 2}" height="${h * 2}" viewBox="0 0 ${w} ${h}">${body}</svg>`)}`;

export type Art = { title: string; by: string; art: Motif; hue: Hue; face?: Face };

/** `shape`: a poster, the square of an album, or the frame of a video. */
export function cover({ title, by, art, hue, face = "serif" }: Art, shape: "tall" | "square" | "wide") {
  const [w, h] = shape === "tall" ? [200, 300] : shape === "square" ? [240, 240] : [320, 180];
  const [p, r] = [HUES[hue], seeded(title)];
  const [family, weight, each, upper] = FACES[face];
  const words = upper ? title.toUpperCase() : title;
  const { size, lines } = fitted(words, w - 28, h * (shape === "tall" ? 0.3 : 0.42), shape === "tall" ? 34 : 36, each);
  const top = shape === "tall" && r() > 0.62;
  const block = lines.length * size * 1.08;
  const first = top ? 16 + size * 0.86 : h - 27 - block + size * 0.9;
  const shade = top ? 'x1="0" y1="0" x2="0" y2="1"' : 'x1="0" y1="1" x2="0" y2="0"';
  const deep = block + 62;
  const say = (text: string, y: number, font: string) => `<text x="${w / 2}" y="${n(y)}" text-anchor="middle" fill="${p[4]}" ${font}>${plain(text)}</text>`;
  return asFile(w, h, MOTIFS[art](w, h, p, r)
    + `<linearGradient id="t" ${shade}><stop offset="0" stop-color="${p[0]}" stop-opacity=".96"/><stop offset=".62" stop-color="${p[0]}" stop-opacity=".82"/><stop offset="1" stop-color="${p[0]}" stop-opacity="0"/></linearGradient>`
    + rect(0, top ? 0 : h - deep, w, deep, "url(#t)")
    + lines.map((line, i) => say(line, first + i * size * 1.08, `font-family="${family}" font-weight="${weight}" font-size="${size}"${face === "thin" ? ' letter-spacing=".06em"' : ""}`)).join("")
    + say(by.toUpperCase(), h - 13, `font-family="'Segoe UI',Helvetica,Arial,sans-serif" font-weight="600" font-size="7" letter-spacing=".16em" opacity=".85"`));
}

/** The same drawing without words, wide: the top of the page of a work, or a photo on a board. */
export const scene = ({ title, art, hue }: Pick<Art, "title" | "art" | "hue">, w = 640, h = 220) => asFile(w, h, MOTIFS[art](w, h, HUES[hue], seeded(title)));

/** Someone who does not exist. */
export function portrait(name: string) {
  const r = seeded(name);
  const one = <T>(all: readonly T[]) => all[Math.floor(r() * all.length)];
  const [skin, hair, cloth, back] = [one(["#f3d3b8", "#e0ac83", "#c68a5e", "#8d5a3b", "#5f3a28"]), one(["#1d1a1f", "#3a2418", "#7a4a24", "#c9a063", "#b4b4bb", "#8c2f2a"]), one(["#2f4a5f", "#8e1224", "#1f4434", "#4b1f55", "#c98446", "#25262d"]), one(["#b9d7e2", "#f2b8ab", "#ecc27e", "#a4e3c1", "#d9c9ee", "#cfd3da"])];
  const long = r() > 0.5;
  return asFile(120, 120, rect(0, 0, 120, 120, back) + (long ? path("M30 52Q30 18 60 18T90 52V92H30Z", hair) : "") + path("M14 120Q16 88 60 86T106 120Z", cloth) + rect(50, 70, 20, 22, skin, 'rx="8"') + `<ellipse cx="60" cy="54" rx="22" ry="27" fill="${skin}"/>` + path(long ? "M37 52Q36 26 60 25T83 52Q74 36 58 35T37 52Z" : one(["M36 50Q32 22 60 22T84 50Q78 36 60 36T36 50Z", "M36 46Q38 18 66 21T85 46Q66 44 56 33Q48 44 36 46Z"]), hair));
}
