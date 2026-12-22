// The board of a Note: what is on it, how it is stored and the geometry of its pieces. The units are those of a sheet of fixed width, so that an arrow points at the same word in any window.

export const PAINTS = ["ink", "red", "orange", "yellow", "green", "blue", "purple", "pink"] as const;
export type Paint = (typeof PAINTS)[number];
/** Thin, medium or thick; for a text, small, medium or large. */
export type Size = 1 | 2 | 3;
type Box = { x: number; y: number; w: number; h: number };

export type Stroke = { t: "pen" | "marker"; id: number; pts: number[]; color: Paint; size: Size };
export type Line = { t: "line" | "arrow"; id: number; x: number; y: number; x2: number; y2: number; color: Paint; size: Size };
export type Shape = { t: "rect" | "oval"; id: number; color: Paint; size: Size } & Box;
/** `min`: how tall a post-it was pulled. Its words may make it taller, which is its `h`. */
export type Words = { t: "text" | "sticky"; id: number; text: string; color: Paint; size: Size; min?: number } & Box;
export type Photo = { t: "photo"; id: number; file: string } & Box;
export type Item = Stroke | Line | Shape | Words | Photo;

export const WIDTH = 1200;
const SHORTEST = 640;
const ROOM = 240; // always some blank paper under the last piece

export const isStroke = (i: Item): i is Stroke => i.t === "pen" || i.t === "marker";
export const isLine = (i: Item): i is Line => i.t === "line" || i.t === "arrow";
export const isShape = (i: Item): i is Shape => i.t === "rect" || i.t === "oval";
export const isWords = (i: Item): i is Words => i.t === "text" || i.t === "sticky";
export const isPhoto = (i: Item): i is Photo => i.t === "photo";

/** How thick a piece is drawn. */
export const thickness = (i: Stroke | Line | Shape) => (i.t === "marker" ? [16, 26, 40] : [3, 6, 11])[i.size - 1];

export const write = (items: Item[]) => (items.length ? JSON.stringify({ v: 1, items }) : "");

const KINDS = ["pen", "marker", "line", "arrow", "rect", "oval", "text", "sticky", "photo"];
const OWN = /^own-[\d-]+\.(png|jpg|webp)$/; // the names Rust gives; a restored list could hold any text

/** The pieces in the body of a Note. A body that is not a board is shown as a text, so that saving never loses it. */
export function read(body: string): Item[] {
  if (!body.trim()) return [];
  try {
    const { items } = JSON.parse(body) as { items: Item[] };
    return items.filter((i) => KINDS.includes(i.t) && (!isPhoto(i) || OWN.test(i.file))).map((i) => (i.t === "sticky" ? { ...i, min: i.min ?? i.h } : i));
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

/** The piece somewhere else, never wholly off the sheet, where nobody could take it back. */
export function moved<T extends Item>(i: T, dx: number, dy: number): T {
  const b = boundsOf(i);
  const x = Math.min(WIDTH - 20, Math.max(20 - b.w, b.x + dx)) - b.x;
  const y = Math.max(0, b.y + dy) - b.y;
  if (isStroke(i)) return { ...i, pts: i.pts.map((v, n) => tenth(v + (n % 2 ? y : x))) };
  const to = { ...i, x: tenth(i.x + x), y: tenth(i.y + y) };
  return isLine(i) ? { ...to, x2: tenth(i.x2 + x), y2: tenth(i.y2 + y) } : to;
}

/** The piece with its last corner, or the end of its line, taken to a point. A photo keeps its shape. */
export function resized<T extends Item>(i: T, x: number, y: number): T {
  if (isStroke(i)) return i;
  if (isLine(i)) return { ...i, x2: tenth(x), y2: tenth(y) };
  const w = Math.max(isWords(i) ? 80 : 24, x - i.x);
  const h = tenth(isPhoto(i) ? (w * i.h) / i.w : Math.max(24, y - i.y));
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

/** Whether the eraser at this point touches what was drawn. It passes over words and photos. */
export function touches(i: Item, x: number, y: number): boolean {
  if (isWords(i) || isPhoto(i)) return false;
  const near = 9 + thickness(i) / 2;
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
