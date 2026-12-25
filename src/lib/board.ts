// The board of a Note, and the sheet of a Canvas: what is on it, how it is stored and the geometry of its pieces. The units are those of a sheet of fixed width, so that an arrow points at the same word in any window.
// The sheet of a Canvas is `free`: it has no edges, and takes works, stickers, groups and arrows that hold on to other pieces.

export const PAINTS = ["ink", "red", "orange", "yellow", "green", "blue", "purple", "pink"] as const;
export type Paint = (typeof PAINTS)[number];
/** Thin, medium or thick; for a text, small, medium or large. */
export type Size = 1 | 2 | 3;
export type Box = { x: number; y: number; w: number; h: number };
/** Where a free sheet is seen from: how far it was taken, in pixels of the window, and how close. */
export type View = { x: number; y: number; z: number };

export type Stroke = { t: "pen" | "marker"; id: number; pts: number[]; color: Paint; size: Size };
/** `from`, `to`: the pieces that its ends hold on to, on a free sheet. `text`: a word over it, such as "inspired". */
export type Line = { t: "line" | "arrow"; id: number; x: number; y: number; x2: number; y2: number; color: Paint; size: Size; from?: number; to?: number; text?: string };
export type Shape = { t: "rect" | "oval"; id: number; color: Paint; size: Size } & Box;
/** `min`: how tall a post-it was pulled. Its words may make it taller, which is its `h`. */
export type Words = { t: "text" | "sticky"; id: number; text: string; color: Paint; size: Size; min?: number } & Box;
export type Photo = { t: "photo"; id: number; file: string } & Box;
/** A work of the list: null when it was deleted, which leaves only the title it had. */
export type Card = { t: "work"; id: number; work: number | null; title: string } & Box;
export type Sticker = { t: "sticker"; id: number; name: StickerName } & Box;
/** A named area. What is inside it goes along when it is moved. */
export type Group = { t: "group"; id: number; text: string; color: Paint } & Box;
export type Item = Stroke | Line | Shape | Words | Photo | Card | Sticker | Group;

/** The stickers, drawn for this program: a shape in one of the two strong colors of the theme, and the marks on it. */
export const STICKERS = {
  heart: { tone: "accent", shape: "M12 20.6C5.2 15.9 2.4 12.4 2.4 8.7A4.9 4.9 0 0112 6.8a4.9 4.9 0 019.6 1.9c0 3.7-2.8 7.2-9.6 11.9z", marks: "M6 8.6a2 2 0 011.6-1.9" },
  star: { tone: "pop", shape: "M12 2.6l2.9 5.9 6.5.9-4.7 4.6 1.1 6.4-5.8-3-5.8 3 1.1-6.4L2.6 9.4l6.5-.9z", marks: "M10 10.6v.6M14 10.6v.6M10.3 13.6c1 .9 2.4.9 3.4 0" },
  flame: { tone: "pop", shape: "M12.6 2.2c.8 3.9 6.6 6.4 6.6 11.9a7.2 7.2 0 01-14.4 0c0-3 1.7-4.9 3.4-6.6.2 1.6.8 2.7 1.9 3.2-.2-3.2.7-6.3 2.5-8.5z", marks: "M9.3 16.2a2.8 2.8 0 005.4 0" },
  sparkle: { tone: "accent", shape: "M12 2.2l2.7 7.1 7.1 2.7-7.1 2.7-2.7 7.1-2.7-7.1L2.2 12l7.1-2.7z", marks: "M12 9.5v5M9.5 12h5" },
  smile: { tone: "pop", shape: "M12 2.6a9.4 9.4 0 100 18.8 9.4 9.4 0 000-18.8z", marks: "M9 9.3v1.4M15 9.3v1.4M7.8 14c2.3 2.9 6.1 2.9 8.4 0" },
  cry: { tone: "accent", shape: "M12 2.6a9.4 9.4 0 100 18.8 9.4 9.4 0 000-18.8z", marks: "M7.6 10.3c.8-.9 2-.9 2.8 0M13.6 10.3c.8-.9 2-.9 2.8 0M8.6 16.6c1.9-1.9 4.9-1.9 6.8 0M8 12.8v2" },
  shock: { tone: "pop", shape: "M12 2.6a9.4 9.4 0 100 18.8 9.4 9.4 0 000-18.8z", marks: "M8.7 8.6v1.4M15.3 8.6v1.4M12 13a1.9 2.3 0 100 4.6 1.9 2.3 0 000-4.6z" },
  question: { tone: "accent", shape: "M5 3.4h14a2.4 2.4 0 012.4 2.4v9.4a2.4 2.4 0 01-2.4 2.4h-6.4l-4.8 4v-4H5a2.4 2.4 0 01-2.4-2.4V5.8A2.4 2.4 0 015 3.4z", marks: "M9.7 8.4a2.3 2.3 0 114 1.6c-.9.7-1.7 1.1-1.7 2.2M12 14.5v.1" },
  bang: { tone: "pop", shape: "M5 3.4h14a2.4 2.4 0 012.4 2.4v9.4a2.4 2.4 0 01-2.4 2.4h-2.6v4l-4.8-4H5a2.4 2.4 0 01-2.4-2.4V5.8A2.4 2.4 0 015 3.4z", marks: "M12 6.8v5M12 14.5v.1" },
  check: { tone: "accent", shape: "M12 2.6a9.4 9.4 0 100 18.8 9.4 9.4 0 000-18.8z", marks: "M7.7 12.4l3 3 5.6-6.4" },
  crown: { tone: "pop", shape: "M3 6.4l4.7 4L12 3.8l4.3 6.6 4.7-4-1.8 12.8H4.8z", marks: "M7.6 15.8h8.8" },
  skull: { tone: "accent", shape: "M12 2.6c-5.2 0-8.9 3.4-8.9 8.2 0 2.7 1.3 4.7 3.5 5.9v4.3h10.8v-4.3c2.2-1.2 3.5-3.2 3.5-5.9 0-4.8-3.7-8.2-8.9-8.2z", marks: "M8.7 10.3v1.6M15.3 10.3v1.6M10.3 18.2V21M13.7 18.2V21M12 14v.6" },
} as const;
export type StickerName = keyof typeof STICKERS;

/** The size a work comes with. */
export const CARD = { w: 250, h: 100 };
export const WIDTH = 1200;
const SHORTEST = 640;
const ROOM = 240; // always some blank paper under the last piece

export const isStroke = (i: Item): i is Stroke => i.t === "pen" || i.t === "marker";
export const isLine = (i: Item): i is Line => i.t === "line" || i.t === "arrow";
export const isShape = (i: Item): i is Shape => i.t === "rect" || i.t === "oval";
export const isWords = (i: Item): i is Words => i.t === "text" || i.t === "sticky";
export const isPhoto = (i: Item): i is Photo => i.t === "photo";
export const isGroup = (i: Item): i is Group => i.t === "group";
export const isDrawn = (i: Item): i is Stroke | Line | Shape => isStroke(i) || isLine(i) || isShape(i);
/** What keeps its shape when its corner is pulled. */
export const isWhole = (i: Item): i is Photo | Card | Sticker => isPhoto(i) || i.t === "work" || i.t === "sticker";

const layer = (i: Item) => (isGroup(i) ? 0 : isPhoto(i) ? 1 : i.t === "sticker" ? 3 : 2);
const areaOf = (b: Box) => b.w * b.h;
/** The pieces that are boxes, the one underneath first: words are over photos, and a group is under what is in it, also another group. The drawings are over them all. */
export const stacked = (items: Item[]) => items.filter((i) => !isDrawn(i)).sort((a, b) => layer(a) - layer(b) || (isGroup(a) && isGroup(b) ? areaOf(b) - areaOf(a) : 0)) as (Words | Photo | Card | Sticker | Group)[];

/** How thick a piece is drawn. */
export const thickness = (i: Stroke | Line | Shape) => (i.t === "marker" ? [16, 26, 40] : [3, 6, 11])[i.size - 1];

export const write = (items: Item[]) => (items.length ? JSON.stringify({ v: 1, items }) : "");

const KINDS = ["pen", "marker", "line", "arrow", "rect", "oval", "text", "sticky", "photo", "work", "sticker", "group"];
const OWN = /^own-[\d-]+\.(png|jpg|webp)$/; // the names Rust gives; a restored list could hold any text

/** The pieces in the body of a Note. A body that is not a board is shown as a text, so that saving never loses it. */
export function read(body: string): Item[] {
  if (!body.trim()) return [];
  try {
    const { items } = JSON.parse(body) as { items: Item[] };
    return tied(items.filter((i) => KINDS.includes(i.t) && (!isPhoto(i) || OWN.test(i.file)) && (i.t !== "sticker" || Object.hasOwn(STICKERS, i.name))).map((i) => (i.t === "sticky" ? { ...i, min: i.min ?? i.h } : i)));
  } catch {
    return [{ t: "text", id: 1, x: 40, y: 40, w: 700, h: 40, text: body, color: "ink", size: 1 }];
  }
}

export const nextId = (items: Item[]) => items.reduce((a, i) => Math.max(a, i.id), 0) + 1;

/** The first words on the board, from top to bottom: what a Note without a title is called. */
export const firstWords = (items: Item[]) => items.filter(isWords).filter((i) => i.text.trim()).sort((a, b) => a.y - b.y)[0]?.text.trim().split("\n")[0] ?? "";

export function boundsOf(i: Item): Box {
  const xs = isStroke(i) ? i.pts.filter((_, n) => n % 2 === 0) : isLine(i) ? [i.x, i.x2] : [i.x, i.x + i.w];
  const ys = isStroke(i) ? i.pts.filter((_, n) => n % 2 === 1) : isLine(i) ? [i.y, i.y2] : [i.y, i.y + i.h];
  // Not Math.min(...xs): a long stroke has more points than a call takes.
  const [x, y] = [xs.reduce((a, b) => Math.min(a, b)), ys.reduce((a, b) => Math.min(a, b))];
  return { x, y, w: xs.reduce((a, b) => Math.max(a, b)) - x, h: ys.reduce((a, b) => Math.max(a, b)) - y };
}

/** How tall the sheet is: it grows with what is on it. */
export const heightOf = (items: Item[]) =>
  items.reduce((a, i) => {
    const b = boundsOf(i);
    return Math.max(a, b.y + b.h + ROOM);
  }, SHORTEST);

/** The piece somewhere else, never wholly off a sheet that has edges, where nobody could take it back. */
export function moved<T extends Item>(i: T, dx: number, dy: number, free = false): T {
  const b = boundsOf(i);
  const x = free ? dx : Math.min(WIDTH - 20, Math.max(20 - b.w, b.x + dx)) - b.x;
  const y = free ? dy : Math.max(0, b.y + dy) - b.y;
  if (isStroke(i)) return { ...i, pts: i.pts.map((v, n) => tenth(v + (n % 2 ? y : x))) };
  const to = { ...i, x: tenth(i.x + x), y: tenth(i.y + y) };
  return isLine(i) ? { ...to, x2: tenth(i.x2 + x), y2: tenth(i.y2 + y) } : to;
}

/** The piece with its last corner, or the end of its line, taken to a point. A photo keeps its shape, and so does a work or a sticker. */
export function resized<T extends Item>(i: T, x: number, y: number): T {
  if (isStroke(i)) return i;
  if (isLine(i)) return { ...i, x2: tenth(x), y2: tenth(y), to: undefined };
  const w = Math.max(i.t === "work" ? 130 : isWords(i) || isGroup(i) ? 80 : 24, x - i.x);
  const h = tenth(isWhole(i) ? (w * i.h) / i.w : Math.max(isGroup(i) ? 60 : 24, y - i.y));
  return { ...i, w: tenth(w), h, ...(i.t === "sticky" && { min: h }) };
}

/** A box from any corner to the one across. */
export const boxOf = (x: number, y: number, x2: number, y2: number): Box => ({ x: tenth(Math.min(x, x2)), y: tenth(Math.min(y, y2)), w: tenth(Math.abs(x2 - x)), h: tenth(Math.abs(y2 - y)) });

export const tenth = (v: number) => Math.round(v * 10) / 10;

/** A smooth path: each point bends the line, and the line passes halfway to the next. */
export function pathOf(pts: number[]): string {
  if (pts.length < 6) return `M${pts[0]} ${pts[1]}L${pts.length > 2 ? `${pts[2]} ${pts[3]}` : `${pts[0] + 0.1} ${pts[1]}`}`;
  let d = `M${pts[0]} ${pts[1]}`;
  for (let n = 2; n < pts.length - 2; n += 2) d += `Q${pts[n]} ${pts[n + 1]} ${tenth((pts[n] + pts[n + 2]) / 2)} ${tenth((pts[n + 1] + pts[n + 3]) / 2)}`;
  return `${d}L${pts[pts.length - 2]} ${pts[pts.length - 1]}`;
}

/** The two strokes of the point of an arrow. */
export function headOf({ x, y, x2, y2, size }: Line): string {
  const turn = Math.atan2(y2 - y, x2 - x);
  const long = [16, 24, 36][size - 1];
  const end = (by: number) => `${tenth(x2 - long * Math.cos(turn + by))} ${tenth(y2 - long * Math.sin(turn + by))}`;
  return `M${end(0.5)}L${x2} ${y2}L${end(-0.5)}`;
}

function toSegment(px: number, py: number, x: number, y: number, x2: number, y2: number) {
  const [dx, dy] = [x2 - x, y2 - y];
  const at = Math.max(0, Math.min(1, ((px - x) * dx + (py - y) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(px - x - at * dx, py - y - at * dy);
}

const GAP = 8; // between the end of an arrow and the piece it points at
export const middleOf = (b: Box): [number, number] => [b.x + b.w / 2, b.y + b.h / 2];
const holds = (b: Box, x: number, y: number) => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h;

const meet = (a: Box, b: Box) => a.x - GAP < b.x + b.w + GAP && b.x - GAP < a.x + a.w + GAP && a.y - GAP < b.y + b.h + GAP && b.y - GAP < a.y + a.h + GAP;

/** Where a line from the middle of a box to a point leaves the box. The middle itself when the point is inside. */
function edgeOf(b: Box, [x, y]: [number, number]): [number, number] {
  const [cx, cy] = middleOf(b);
  if (holds(b, x, y)) return [cx, cy];
  const [dx, dy] = [x - cx, y - cy];
  const at = Math.min(1, (b.w / 2 + GAP) / (Math.abs(dx) || 1e-6), (b.h / 2 + GAP) / (Math.abs(dy) || 1e-6));
  return [tenth(cx + dx * at), tenth(cy + dy * at)];
}

/** The pieces with each line that holds on to others taken to where they are now. One whose piece is gone goes with it. */
export function tied(items: Item[]): Item[] {
  if (!items.some((i) => isLine(i) && (i.from ?? i.to) !== undefined)) return items;
  const boxes = new Map(items.filter((i) => !isLine(i)).map((i) => [i.id, i]));
  return items.flatMap((i) => {
    if (!isLine(i) || (i.from ?? i.to) === undefined) return i;
    const [a, b] = [i.from, i.to].map((id) => (id === undefined ? undefined : boxes.get(id)));
    if ((i.from !== undefined && !a) || (i.to !== undefined && !b)) return [];
    const [p, q] = [a && boundsOf(a), b && boundsOf(b)];
    // Over one another, their edges would turn the arrow around: it goes from middle to middle.
    const over = p && q && meet(p, q);
    const [x, y] = !p ? [i.x, i.y] : over ? middleOf(p) : edgeOf(p, q ? middleOf(q) : [i.x2, i.y2]);
    const [x2, y2] = !q ? [i.x2, i.y2] : over ? middleOf(q) : edgeOf(q, p ? middleOf(p) : [i.x, i.y]);
    if (x === x2 && y === y2) return i; // no arrow at all: it stays as it was
    return x === i.x && y === i.y && x2 === i.x2 && y2 === i.y2 ? i : { ...i, x, y, x2, y2 };
  });
}

/** The piece that the end of a line at this point holds on to: the one on top, and a shape or a group, which have others in them, only when there is nothing else. Never one that has the other end in it too: the line is then drawn inside it. */
export function pieceAt(items: Item[], x: number, y: number, other?: [number, number]): number | undefined {
  const here = <T extends Box>(i: T) => holds(i, x, y) && !(other && holds(i, ...other));
  const top = stacked(items).filter((i) => !isGroup(i) && here(i)).at(-1);
  return (top ?? items.filter((i) => isGroup(i) || isShape(i)).filter(here).sort((a, b) => areaOf(a) - areaOf(b))[0])?.id;
}

/** The numbers of a group and of what goes along with it: whatever is smaller and has its middle in it, and all that goes along with a group in it. */
export function inside(items: Item[], g: Group, all = new Set([g.id])): Set<number> {
  for (const i of items) {
    const b = boundsOf(i);
    if (all.has(i.id) || areaOf(b) >= areaOf(g) || !holds(g, ...middleOf(b))) continue;
    all.add(i.id);
    if (isGroup(i)) inside(items, i, all);
  }
  return all;
}

/** The nearest place to a point, to its right and then below, where a new piece covers no other. */
export function roomAt(items: Item[], x: number, y: number, w: number, h: number): [number, number] {
  const taken = items.filter((i) => !isGroup(i) && !isStroke(i) && !isLine(i)).map(boundsOf);
  const covers = (px: number, py: number) => taken.some((b) => px < b.x + b.w + 10 && px + w + 10 > b.x && py < b.y + b.h + 10 && py + h + 10 > b.y);
  for (let n = 0; n < 60; n++) {
    const at: [number, number] = [tenth(x + (n % 3) * (w + 24)), tenth(y + Math.floor(n / 3) * (h + 24))];
    if (!covers(...at)) return at;
  }
  return [tenth(x), tenth(y)];
}

const [CLOSEST, FARTHEST] = [4, 0.1];
export const nearness = (z: number) => Math.min(CLOSEST, Math.max(FARTHEST, z));

/** The view closer or farther by a factor, with the point of the window at `px`, `py` still over the same words. */
export function zoomed(v: View, by: number, px: number, py: number): View {
  const z = nearness(v.z * by);
  return { x: px - ((px - v.x) * z) / v.z, y: py - ((py - v.y) * z) / v.z, z };
}

/** The view that shows all of these pieces in a window of this size, never closer than they are. */
export function viewOf(items: Item[], w: number, h: number): View {
  if (!items.length || !w || !h) return { x: 0, y: 0, z: 1 };
  const all = items.map(boundsOf);
  const [x, y] = [Math.min(...all.map((b) => b.x)), Math.min(...all.map((b) => b.y))];
  const [r, b] = [Math.max(...all.map((b) => b.x + b.w)), Math.max(...all.map((b) => b.y + b.h))];
  const z = nearness(Math.min(1, (w - 80) / (r - x || 1), (h - 120) / (b - y || 1)));
  return { x: (w - (r - x) * z) / 2 - x * z, y: (h - (b - y) * z) / 2 - y * z, z };
}

/** How far to take the view so that a piece of the sheet is in the window, if it is not. `end`: its last lines before its first, when it is too tall. */
export function toSee(b: Box, v: View, w: number, h: number, end = false): View {
  const by = (from: number, long: number, room: number, last = false) => {
    const over = from + long - (room - 24);
    return over > 0 ? -(last ? over : Math.min(over, from - 24)) : Math.max(0, 24 - from);
  };
  return { ...v, x: v.x + by(b.x * v.z + v.x, b.w * v.z, w), y: v.y + by(b.y * v.z + v.y, b.h * v.z, h, end) };
}

/** Whether the eraser at this point touches what was drawn. It passes over words and photos. `unit`: how much of the sheet a pixel of the window is. */
export function touches(i: Item, x: number, y: number, unit = 1): boolean {
  if (!isDrawn(i)) return false;
  const near = 9 * unit + thickness(i) / 2;
  const line = (a: number, b: number, c: number, d: number) => toSegment(x, y, a, b, c, d) <= near;
  if (isLine(i)) return line(i.x, i.y, i.x2, i.y2);
  if (isStroke(i)) {
    if (i.pts.length < 4) return Math.hypot(x - i.pts[0], y - i.pts[1]) <= near;
    for (let n = 0; n < i.pts.length - 2; n += 2) if (line(i.pts[n], i.pts[n + 1], i.pts[n + 2], i.pts[n + 3])) return true;
    return false;
  }
  const [r, b] = [i.x + i.w, i.y + i.h];
  if (i.t === "rect") return line(i.x, i.y, r, i.y) || line(r, i.y, r, b) || line(r, b, i.x, b) || line(i.x, b, i.x, i.y);
  const [rx, ry] = [i.w / 2 || 1, i.h / 2 || 1];
  // Near enough for an eraser: how far the point is from the edge along the line to the middle.
  const out = Math.hypot((x - i.x - rx) / rx, (y - i.y - ry) / ry);
  return Math.abs(out - 1) * Math.min(rx, ry) <= near;
}
