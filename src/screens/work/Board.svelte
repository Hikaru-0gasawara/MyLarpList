<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { coverUrl } from "../../lib/api";
  import { boundsOf, boxOf, CARD, headOf, heightOf, inside, isDrawn, isGroup, isLine, isPhoto, isShape, isStroke, isWhole, isWords, middleOf, moved, nextId, PAINTS, pathOf, pieceAt, resized, roomAt, stacked, tenth, thickness, tied, toSee, touches, viewOf, WIDTH, zoomed, type Box, type Group, type Item, type Line, type Paint, type Size, type StickerName, type View, type Words } from "../../lib/board";
  import { workMeta } from "../../lib/library";
  import { arrive, leave } from "../../lib/motion";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";
  import { formatScore } from "../../lib/score";
  import { sized } from "../../lib/sized";
  import { app, fail, go, say, shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { WorkCard } from "../../lib/types";
  import StickerPicker from "../canvas/StickerPicker.svelte";
  import StickerShape from "../canvas/StickerShape.svelte";
  import WorkPicker from "../canvas/WorkPicker.svelte";
  import WorkPiece from "../canvas/WorkPiece.svelte";

  // A sheet to write, draw and paste on. `items` is what is on it; `onchange` tells of each change, and `onphoto` stores a photo and answers the name of its file.
  // `onwait`: photos are on their way to the sheet, until the promise ends.
  // `free`: the sheet of a Canvas (see `board.ts`), which fills its place. `view`: where it is seen from; without one it starts with everything on it in sight. `lead`: what comes before the tools.
  let { items = $bindable(), onchange, onphoto, onwait, free = false, view = $bindable(), lead }: { items: Item[]; onchange: () => void; onphoto: (photo: Blob) => Promise<string>; onwait?: (end: Promise<void>) => void; free?: boolean; view?: View; lead?: Snippet } = $props();
  const x = t.notes.board;
  const c = t.canvas;

  type Tool = "select" | "text" | "sticky" | "pen" | "marker" | "line" | "arrow" | "rect" | "oval" | "eraser" | "group";
  const ALL: [Tool, IconName][] = [["select", "pointer"], ["text", "text"], ["sticky", "sticky"], ["pen", "pen"], ["marker", "marker"], ["line", "line"], ["arrow", "arrow"], ["rect", "rect"], ["oval", "oval"], ["eraser", "eraser"], ["group", "group"]];
  const TOOLS = $derived(free ? ALL : ALL.slice(0, -1));
  const names: Record<Tool, string> = $derived({ ...x.tool, ...c.tool, ...(!free && x.tool) });
  const SIZES: Size[] = [1, 2, 3];

  let tool = $state<Tool>("select");
  // Each kind of tool remembers its color: a yellow post-it should not make the pen yellow.
  const paints = $state<Record<"ink" | "sticky" | "marker", Paint>>({ ink: "ink", sticky: "yellow", marker: "yellow" });
  let size = $state<Size>(1);
  let picked = $state<number | null>(null);
  let editing = $state<number | null>(null); // the words being typed
  let draft = $state.raw<Item | null>(null); // what is being drawn
  let width = $state(0);
  let room = $state({ w: 0, h: 0 }); // of the window of a free sheet
  let sheet = $state<HTMLElement>();
  let plane = $state<HTMLElement>(); // what is moved and scaled under the window
  let files = $state<HTMLInputElement>();
  let waiting = $state(false); // for a photo to be stored

  const chosen = $derived(items.find((i) => i.id === picked));
  const kindOf = (of: string) => (of === "sticky" || of === "marker" ? of : "ink");
  const paint = $derived(chosen && "color" in chosen ? chosen.color : paints[kindOf(tool)]);
  const thick = $derived(chosen && "size" in chosen ? chosen.size : size);
  const eye = $derived(view ?? { x: 0, y: 0, z: 1 });
  // Smaller than this, the words could not be read: a narrow window scrolls the sheet sideways.
  const scale = $derived(free ? eye.z : Math.max(0.7, (width || WIDTH) / WIDTH));
  const unit = $derived(free ? 1 / scale : 1); // a pixel of the window, on a free sheet: what is easy to take stays so from far away
  const tall = $derived(heightOf(draft ? [...items, draft] : items));
  const boxes = $derived(stacked(draft ? [...items, draft] : items));
  const drawn = $derived((draft ? [...items, draft] : items).filter(isDrawn));

  const works = $derived(new Map((free ? shownWorks() : []).map((w) => [w.id, w])));
  /** The work of a card as the list has it now. None when it was deleted, or when its type is off. */
  const workOf = (i: Item) => (i.t === "work" && i.work !== null ? works.get(i.work) : undefined);

  let past = $state.raw<Item[][]>([]);
  let future = $state.raw<Item[][]>([]);

  /** Remembers the board as it is, for Undo. Before a change, or once before many small ones. */
  function remember() {
    past = [...past.slice(-99), items];
    future = [];
  }
  function put(next: Item[]) {
    items = tied(next);
    if (first !== null && !items.some((i) => i.id === first)) first = aim = draft = null; // the line had started on what is gone
    onchange();
  }
  const replace = (id: number, change: (i: Item) => Item) => put(items.map((i) => (i.id === id ? change(i) : i)));

  function travel(from: Item[][], to: Item[][]): [Item[][], Item[][]] {
    if (!from.length) return [from, to];
    const now = items;
    put(from[from.length - 1]);
    editing = null;
    void refocus();
    return [from.slice(0, -1), [...to, now]];
  }
  // Not in the middle of a drag, which would go on from what it took.
  const undo = () => void (hold || ([past, future] = travel(past, future)));
  const redo = () => void (hold || ([future, past] = travel(future, past)));

  /** What had the focus may be gone, and the keys are heard on the sheet only. */
  async function refocus() {
    await tick();
    if (document.activeElement === document.body) sheet?.focus({ preventScroll: true });
  }

  /** The focus on a piece, or on the sheet. */
  const land = (id: number | null) => ((id !== null && sheet!.querySelector<HTMLElement>(`[data-id="${id}"]`)) || sheet!).focus({ preventScroll: true });

  function choose(next: Tool) {
    tool = next;
    picked = editing = null;
    first = aim = draft = null;
  }

  function look(change: { color?: Paint; size?: Size }) {
    if (chosen && (change.color ? "color" : "size") in chosen) {
      remember();
      replace(chosen.id, (i) => ({ ...i, ...change }) as Item);
    }
    if (change.color) paints[kindOf(chosen?.t ?? tool)] = change.color;
    if (change.size) size = change.size;
  }

  function remove() {
    if (!chosen || hold) return;
    remember();
    put(items.filter((i) => i.id !== picked));
    picked = editing = null;
    sheet?.focus({ preventScroll: true }); // what had the focus is gone
  }

  /** Where the pointer is, in the units of the sheet. */
  function at(e: { clientX: number; clientY: number }): [number, number] {
    const r = plane!.getBoundingClientRect();
    return [tenth((e.clientX - r.left) / scale), tenth((e.clientY - r.top) / scale)];
  }

  /** The middle of the part of the sheet that is on screen. */
  function middle(): [number, number] {
    const r = sheet!.getBoundingClientRect();
    if (free) return at({ clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 });
    const [top, bottom] = [Math.max(r.top, 0), Math.min(r.bottom, innerHeight)];
    return at({ clientX: r.left + (WIDTH * scale) / 2, clientY: Math.max(top + 40, (top + bottom) / 2) });
  }

  /** What has words of its own. */
  const writes = (i: Item): i is Words | Group | Line => isWords(i) || isGroup(i) || (free && isLine(i));

  async function edit(id: number) {
    const words = items.find((i) => i.id === id);
    if (!words || !writes(words)) return;
    picked = editing = id;
    typed = false;
    await tick();
    sheet?.querySelector<HTMLElement>(`[data-id="${id}"] textarea`)?.focus({ preventScroll: true });
  }

  async function addWords(kind: "text" | "sticky", px: number, py: number) {
    const id = nextId(items);
    const w = kind === "text" ? 420 : 210;
    remember();
    put([...items, { t: kind, id, x: free ? px : Math.min(px, WIDTH - w), y: free ? py : Math.max(0, py), w, h: kind === "text" ? 40 : 170, ...(kind === "sticky" && { min: 170 }), text: "", color: paints[kindOf(kind)], size }]);
    tool = "select";
    await edit(id);
    typed = true; // the piece itself is what Undo takes away
  }

  async function addGroup(b: Box) {
    const id = nextId(items);
    remember();
    put([...items, { t: "group", id, x: b.x, y: b.y, w: b.w, h: b.h, text: "", color: paints.ink }]);
    tool = "select";
    await edit(id);
    typed = true;
  }

  /** A new piece in the middle of what is seen, or beside what is already there. */
  function drop(w: number, h: number, piece: (id: number, box: Box) => Item) {
    const [mx, my] = middle();
    const [px, py] = roomAt(items, mx - w / 2, my - h / 2, w, h);
    const made = piece(nextId(items), { x: px, y: py, w, h });
    remember();
    put([...items, made]);
    choose("select");
    picked = made.id;
    see(made);
    return made.id;
  }
  // The list of works stays open: a Canvas often starts with several.
  function addWork(w: WorkCard) {
    drop(CARD.w, CARD.h, (id, box) => ({ t: "work", id, work: w.id, title: w.title, ...box }));
    say(c.added(w.title));
  }
  async function addSticker(name: StickerName) {
    const id = drop(84, 84, (id, box) => ({ t: "sticker", id, name, ...box }));
    pop = null;
    await tick();
    land(id);
  }
  let pop = $state<"work" | "sticker" | null>(null); // what is open to choose from

  // A line that holds on to pieces: by a drag from one to the other, by a click on each, or by Enter on each.
  const joins = $derived(free && (tool === "line" || tool === "arrow"));
  let first = $state<number | null>(null); // where a new line starts, until its other end is chosen
  let aim = $state<number | null>(null); // what the end of a line would hold on to

  const lineTo = (a: [number, number], b: [number, number], from = pieceAt(items, ...a, b), to = pieceAt(items, ...b, a)) =>
    tied([...items, { t: tool === "line" ? "line" : "arrow", id: nextId(items), x: a[0], y: a[1], x2: b[0], y2: b[1], color: paints.ink, size, from, to }]).at(-1) as Line;
  const lineFrom = (id: number, b: [number, number], to?: number) => lineTo(middleOf(boundsOf(items.find((i) => i.id === id)!)), b, id, to);

  function addLine(made: Line) {
    remember();
    put([...items, made]);
    first = aim = draft = null;
    if ((made.from ?? made.to) === undefined) return; // drawn by itself, as on a Note: another may follow
    choose("select");
    picked = made.id;
    void tick().then(() => land(made.id));
  }

  /** Enter on a piece with that tool: one end, and then the other. */
  function join(id: number) {
    const piece = items.find((i) => i.id === id);
    if (!piece || isStroke(piece) || isLine(piece) || id === first) return;
    if (first !== null) return addLine(lineFrom(first, middleOf(boundsOf(piece)), id));
    first = id;
    say(c.from(nameOf(piece)));
  }

  const zoom = (by: number, px = room.w / 2, py = room.h / 2) => (view = zoomed(eye, by, px, py));
  /** Brings a piece into the window, when it is out of it. */
  const see = (i: Item, end = false) => {
    if (!free || !room.w) return;
    const bar = "color" in i ? 44 : 0; // the colors that show with it are over the top of the sheet
    const to = toSee(boundsOf(i), { ...eye, y: eye.y - bar }, room.w, room.h - bar, end);
    view = { ...to, y: to.y + bar };
  };

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    if (hold?.pan) return;
    if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return void (view = { ...eye, x: eye.x - (e.deltaX || e.deltaY) });
    const r = sheet!.getBoundingClientRect();
    // Two fingers that pinch a touchpad come as many small turns of a wheel with Ctrl.
    zoom(e.ctrlKey && Math.abs(e.deltaY) < 50 ? Math.exp(-e.deltaY / 100) : 1.1 ** (-e.deltaY / 100), e.clientX - r.left, e.clientY - r.top);
  }

  /** The focus came to a piece. From another of this window: Tab may have gone to one that is out of sight. */
  function reach(e: FocusEvent, i: Item) {
    if (editing !== null || hold) return;
    if (picked !== i.id) carried = null;
    picked = i.id;
    if (e.relatedTarget) see(i);
  }

  const dots = $derived(26 * scale * (scale < 0.25 ? 6 : scale < 0.6 ? 2 : 1)); // from far away, fewer of them

  // Undo takes back a whole visit to the words, not each letter: the field has an Undo of its own for those.
  let typed = false;
  function onType(id: number, field: HTMLTextAreaElement) {
    if (!typed) remember();
    typed = true;
    replace(id, (i) => ({ ...i, text: field.value }) as Item);
  }

  // Not when another window takes the focus: this field still has it when the person comes back.
  function onLeave(id: number) {
    if (editing === id) editing = null;
    const left = items.find((i) => i.id === id);
    if (left?.t === "text" && !left.text.trim()) put(items.filter((i) => i !== left)); // nothing to see, and nothing to take it by
  }

  /** The words tell how tall they are; a post-it is never shorter than it was pulled. */
  const measure = (id: number) =>
    sized((el) => {
      const i = items.find((i) => i.id === id);
      // Not a change of the person: it goes along with the next one.
      if (!i || !isWords(i) || Math.abs(el.offsetHeight - i.h) <= 1) return;
      const now = { ...i, h: el.offsetHeight };
      items = tied(items.map((o) => (o === i ? now : o)));
      if (editing === id) see(now, true); // the line being typed stays in sight
    });
  const fit = sized((el) => {
    width = el.clientWidth;
    if (!free) return;
    room = { w: el.clientWidth, h: el.clientHeight };
    view ??= viewOf(items, room.w, room.h);
  });

  // `all`: what goes along, as it was. `word`: the press was on the words of a line. `pan`: the sheet itself is held, and this is its place less that of the pointer.
  const isHeld = (i: Item) => isLine(i) && i.from !== undefined && i.to !== undefined; // by both ends: it goes where they go
  /** What is under the end of a line, other than what it starts from. */
  function endAt(id: number) {
    const line = items.find((i) => i.id === id) as Line;
    const to = pieceAt(items, line.x2, line.y2, [line.x, line.y]);
    return to === line.from ? undefined : to;
  }

  type Hold = { pointer: number; from: [number, number]; was: Item | null; corner: boolean; went: boolean; all?: Map<number, Item>; word?: boolean; pan?: { x: number; y: number } };
  let hold: Hold | null = null;
  let space = $state(false); // held: the sheet moves with any tool
  let panning = $state(false);
  let carried: Set<number> | null = null; // what goes along with a group that the arrow keys move: found once, or it would gather what it passes over

  function onDown(e: PointerEvent) {
    presses++;
    const pan = free && (space || e.button === 1);
    if ((e.button !== 0 && !pan) || (hold && hold.pointer !== e.pointerId)) return; // a second finger, or the palm
    const target = e.target as HTMLElement;
    if (!pan && target.closest("textarea:not([readonly])")) return; // the pointer is in the words being typed
    const from = at(e);
    const id = Number(target.closest<HTMLElement>("[data-id]")?.dataset.id ?? NaN);
    e.preventDefault(); // no selection of text, and the focus goes where it is sent below
    (document.activeElement as HTMLElement | null)?.blur?.(); // the words being typed are kept first
    if (!pan && (tool === "text" || tool === "sticky")) return void addWords(tool, ...from);
    if (!pan && first !== null) {
      if (pieceAt(items, ...from) !== first) return addLine(lineFrom(first, from));
      choose(tool); // the same piece again: no line after all
      return land(null);
    }
    sheet!.setPointerCapture?.(e.pointerId);
    carried = null;
    if (pan || (free && tool === "select" && Number.isNaN(id))) {
      hold = { pointer: e.pointerId, from, was: null, corner: false, went: false, pan: { x: eye.x - e.clientX, y: eye.y - e.clientY } };
      panning = true;
      return sheet!.focus({ preventScroll: true });
    }
    if (tool === "select") {
      const was = items.find((i) => i.id === id) ?? null;
      picked = was?.id ?? null;
      const along = was && isGroup(was) ? inside(items, was) : new Set([id]);
      hold = { pointer: e.pointerId, from, was, corner: !!target.closest(".corner"), went: false, all: new Map(items.filter((i) => along.has(i.id)).map((i) => [i.id, i])), word: !!target.closest(".word") };
      return land(picked);
    }
    hold = { pointer: e.pointerId, from, was: null, corner: false, went: false };
    sheet!.focus({ preventScroll: true });
    if (tool === "eraser") rub(e);
    else if (tool === "pen" || tool === "marker") draft = { t: tool, id: nextId(items), pts: [...from], color: paints[kindOf(tool)], size };
  }

  function onMove(e: PointerEvent) {
    if (!hold && joins) {
      const made = first === null ? null : lineFrom(first, at(e));
      draft = made;
      aim = (made ? made.to : pieceAt(items, ...at(e))) ?? null;
    }
    if (!hold || hold.pointer !== e.pointerId) return;
    if (hold.pan) {
      const [nx, ny] = [hold.pan.x + e.clientX, hold.pan.y + e.clientY];
      hold.went ||= Math.hypot(nx - eye.x, ny - eye.y) >= 3;
      if (hold.went) view = { ...eye, x: nx, y: ny };
      return;
    }
    const [px, py] = at(e);
    const [fx, fy] = hold.from;
    if (tool === "eraser") return rub(e);
    if (tool === "select") {
      const { was, corner, all } = hold;
      if (!was || (!hold.went && Math.hypot(px - fx, py - fy) < 4 * unit)) return;
      if (!corner && isHeld(was)) return;
      if (!hold.went) remember();
      hold.went = true;
      const end = isLine(was) ? [was.x2, was.y2] : isStroke(was) ? [0, 0] : [was.x + was.w, was.y + was.h];
      if (corner) replace(was.id, () => resized(was, end[0] + px - fx, end[1] + py - fy));
      else put(items.map((i) => (all!.has(i.id) ? moved(all!.get(i.id)!, px - fx, py - fy, free) : i)));
      if (corner && free && isLine(was)) aim = endAt(was.id) ?? null;
    } else if (draft && isStroke(draft)) {
      const pts = [...draft.pts];
      for (const c of e.getCoalescedEvents?.() ?? [e]) {
        const [cx, cy] = at(c);
        if (Math.hypot(cx - pts[pts.length - 2], cy - pts[pts.length - 1]) >= 1.5 * unit) pts.push(cx, cy);
      }
      draft = { ...draft, pts };
    } else if (tool === "line" || tool === "arrow") {
      // With Shift, straight across, straight down or halfway between them.
      const turn = e.shiftKey ? Math.round(Math.atan2(py - fy, px - fx) / (Math.PI / 4)) * (Math.PI / 4) : null;
      const long = Math.hypot(px - fx, py - fy);
      const to: [number, number] = [turn === null ? px : tenth(fx + long * Math.cos(turn)), turn === null ? py : tenth(fy + long * Math.sin(turn))];
      if (free) {
        const made = lineTo(hold.from, to);
        [draft, aim] = [made, made.to ?? null];
      } else draft = { t: tool, id: nextId(items), x: fx, y: fy, x2: to[0], y2: to[1], color: paints.ink, size };
    } else if (tool === "group") draft = { t: "group", id: nextId(items), ...boxOf(fx, fy, px, py), text: "", color: paints.ink };
    else if (tool === "rect" || tool === "oval") {
      const side = Math.max(Math.abs(px - fx), Math.abs(py - fy));
      const to = e.shiftKey ? [fx + Math.sign(px - fx) * side, fy + Math.sign(py - fy) * side] : [px, py];
      draft = { t: tool, id: nextId(items), ...boxOf(fx, fy, to[0], to[1]), color: paints.ink, size };
    }
  }

  function onUp(e: PointerEvent) {
    if (!hold || hold.pointer !== e.pointerId) return;
    const held = hold;
    hold = null;
    swept = held.went;
    const made = draft;
    draft = aim = null;
    if (held.pan) {
      panning = false;
      if (!held.went && tool === "select" && e.button === 0 && !space) picked = null; // a click on nothing
    } else if (made) {
      const b = boundsOf(made);
      const small = !isHeld(made) && b.w + b.h < 6 * unit; // between two pieces that are close, a line is that short
      if (made.t === "group") return void addGroup(small ? { ...b, ...ROOMY } : b);
      // A pen leaves a dot where it touches; a shape that small was only a click.
      if (made.t !== "pen" && made.t !== "marker" && small) return void (free && isLine(made) && start(held.from));
      if (free && isLine(made)) return addLine({ ...made, id: nextId(items) });
      remember();
      put([...items, { ...made, id: nextId(items) }]); // a photo may have taken its number meanwhile
    } else if (joins) start(held.from);
    else if (tool === "group") void addGroup({ x: held.from[0], y: held.from[1], ...ROOMY });
    else if (tool === "select" && held.was && held.corner) {
      const to = held.went && free && isLine(held.was) ? endAt(held.was.id) : undefined;
      if (to !== undefined) replace(held.was.id, (i) => ({ ...i, to }) as Item);
    } else if (tool === "select" && held.was && !held.went && (isWords(held.was) || held.word)) void edit(held.was.id); // a press without a move: write
    if (free) void refocus(); // a group that is larger than another now goes under it, and lost the focus on the way
  }
  const ROOMY = { w: 420, h: 300 }; // a group that was only clicked
  /** A click with the tool of the arrows: one end now, and the other at the next click. */
  const start = (from: [number, number]) => (first = pieceAt(items, ...from) ?? null);

  let swept = false; // the last press moved something: a click and a drag right after it also come as two clicks
  let presses = 0; // on this sheet: the first of two clicks may have been on the card that opened it
  /** The sheet has the pointer, so it is not the piece that is told of this. */
  function onTwice() {
    if (swept || !free || tool !== "select" || editing !== null || !chosen) return;
    const work = workOf(chosen);
    if (work) go({ screen: "work", id: work.id });
    else void edit(chosen.id);
  }

  /** The eraser takes whole strokes, all of one pass in one Undo. */
  function rub(e: PointerEvent) {
    const [px, py] = at(e);
    const left = items.filter((i) => !touches(i, px, py, unit));
    if (left.length === items.length) return;
    if (!hold!.went) remember();
    hold!.went = true;
    put(left);
  }

  function onKey(e: KeyboardEvent) {
    if ((e.target as HTMLElement).tagName === "TEXTAREA") {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      (e.target as HTMLElement).blur();
      return land(chosen?.id ?? null); // a text without words is gone by now
    }
    const letter = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && (letter === "z" || letter === "y")) {
      e.preventDefault();
      return void (letter === "y" || e.shiftKey ? redo() : undo());
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const step = { ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[e.key];
    if (!step || e.shiftKey) carried = null;
    if (e.key === "Escape" && (picked !== null || tool !== "select")) {
      choose("select");
      land(null);
    }
    else if ((e.key === "Delete" || e.key === "Backspace") && picked !== null) remove();
    else if (e.key === "Enter" && joins) join(Number((e.target as HTMLElement).closest<HTMLElement>("[data-id]")?.dataset.id));
    else if (e.key === "Enter" && tool === "group") {
      const [mx, my] = middle();
      void addGroup({ x: mx - ROOMY.w / 2, y: my - ROOMY.h / 2, ...ROOMY });
    } else if (e.key === "Enter" && chosen && workOf(chosen)) onTwice();
    else if (e.key === "Enter" && chosen && writes(chosen)) void edit(chosen.id);
    else if (e.key === "Enter" && (tool === "text" || tool === "sticky")) void addWords(tool, ...middle());
    else if (step && chosen) {
      if (hold || isHeld(chosen)) return e.preventDefault();
      if (!e.repeat) remember();
      if (free && e.shiftKey && !isDrawn(chosen)) replace(chosen.id, () => resized(chosen, chosen.x + chosen.w + step[0] + (isWhole(chosen) ? step[1] : 0), chosen.y + chosen.h + step[1])), void refocus(); // of two groups the smaller is on top: this one may have changed its place
      else {
        const along = isGroup(chosen) ? (carried ??= inside(items, chosen)) : new Set([chosen.id]);
        put(items.map((i) => (along.has(i.id) ? moved(i, step[0], step[1], free) : i)));
      }
      if (chosen) see(chosen);
    } else if (free && step) view = { ...eye, x: eye.x - step[0] * 6, y: eye.y - step[1] * 6 };
    else if (free && e.key === " ") space = true;
    else if (free && (e.key === "+" || e.key === "=")) zoom(1.2);
    else if (free && e.key === "-") zoom(1 / 1.2);
    else if (free && e.key === "0") view = viewOf(items, room.w, room.h);
    // Tab would pick the other pieces on its way to the colors.
    else if (free && letter === "c" && colored) sheet!.closest(".view")!.querySelector<HTMLElement>(".looks [aria-pressed=true]")?.focus();
    else return;
    e.preventDefault();
  }

  const addPhotos = (all: Iterable<File>, where = middle()) => {
    const end = store(all, where);
    onwait?.(end);
  };

  async function store(all: Iterable<File>, where: [number, number]) {
    waiting = true;
    for (const file of [...all].filter((f) => f.type.startsWith("image/"))) {
      try {
        const name = await onphoto(file);
        const { width: w, height: h } = await sizeOf(coverUrl(name));
        const wide = Math.min(w, 460);
        const id = nextId(items);
        remember();
        put([...items, { t: "photo", id, x: tenth(free ? where[0] - wide / 2 : Math.max(0, Math.min(WIDTH - wide, where[0] - wide / 2))), y: tenth(free ? where[1] - 60 : Math.max(0, where[1] - 60)), w: wide, h: tenth((wide * h) / w), file: name }]);
        if (!hold && first === null) [tool, picked] = ["select", id]; // not under a pen that is drawing, nor between the two ends of a line
        where = [where[0] + 40, where[1] + 40];
      } catch (e) {
        fail(e);
      }
    }
    waiting = false;
    void refocus(); // the button of the photos was off
  }

  const sizeOf = (url: string) =>
    new Promise<{ width: number; height: number }>((done, no) => {
      const img = new Image();
      img.onload = () => done({ width: img.naturalWidth || 460, height: img.naturalHeight || 300 });
      img.onerror = () => no(x.badPhoto);
      img.src = url;
    });

  function onPaste(e: ClipboardEvent) {
    const photos = [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith("image/"));
    if (!photos.length || e.clipboardData!.getData("text/plain")) return; // a cell of a spreadsheet comes as both: its words go to the field
    e.preventDefault();
    addPhotos(photos);
  }

  function onDrop(e: DragEvent) {
    if (!e.dataTransfer?.files.length) return;
    e.preventDefault();
    if (sheet?.contains(e.target as Node)) addPhotos(e.dataTransfer.files, at(e));
  }

  /** After a click on a button that changes the sheet, the keys are for the sheet again. By the keyboard, the focus stays on the button. */
  const toSheet = (e: MouseEvent) => free && e.detail && sheet?.focus({ preventScroll: true });

  /** What a piece has written on it, or what it is. */
  const nameOf = (i: Item): string => (i.t === "work" ? (workOf(i)?.title ?? i.title) : i.t === "sticker" ? c.stickers[i.name] : ("text" in i && i.text?.trim()) || x.pieces[i.t]);
  function says(i: Item): string {
    if (isLine(i) && (i.from ?? i.to) !== undefined) {
      const [from, to] = [i.from, i.to].map((id) => items.find((o) => o.id === id));
      return c.joined(x.pieces[i.t], from && nameOf(from), to && nameOf(to), i.text?.trim());
    }
    const work = workOf(i);
    const own = nameOf(i) + (work ? `, ${workMeta(work)}${work.score === null ? "" : `, ${formatScore(work.score, app.settings.score_format)}`}` : "");
    return own === x.pieces[i.t] ? own : `${x.pieces[i.t]}: ${own}`;
  }

  // Only what takes a color or a size shows them, on a free sheet.
  const colored = $derived(chosen ? "color" in chosen : tool !== "select" && tool !== "eraser");
  const sizable = $derived(chosen ? "size" in chosen : tool !== "group");
</script>

<svelte:document onpaste={onPaste} ondrop={onDrop} />
<svelte:window onkeyup={(e) => e.key === " " && (space = false)} onblur={() => (space = false)} />

{#snippet looks()}
  <div class="set" role="group" aria-label={free ? c.color : x.color} title={free ? c.color : undefined}>
    {#each PAINTS as p (p)}<button class="paint" data-paint={p} aria-pressed={paint === p} aria-label={x.paint[p]} title={x.paint[p]} onclick={() => look({ color: p })}></button>{/each}
  </div>
  {#if !free || sizable}
    <div class="set" role="group" aria-label={x.size}>
      {#each SIZES as s (s)}<button aria-pressed={thick === s} aria-label={x.sizes[s]} title={x.sizes[s]} onclick={() => look({ size: s })}><i style:--d="{s * 4 + 1}px"></i></button>{/each}
    </div>
  {/if}
{/snippet}

<div class="board" class:free>
  <div class="tools" role="toolbar" aria-label={x.tools}>
    {@render lead?.()}
    <div class="set" role="group" aria-label={x.tools}>
      {#if free}
        <button class="named" aria-haspopup="dialog" aria-expanded={pop === "work"} title={c.addWork} onclick={() => (pop = pop === "work" ? null : "work")}><Icon name="plus" />{c.work}</button>
      {/if}
      {#each TOOLS as [name, icon] (name)}
        <!-- The keys are for the sheet from now on: the space bar would press the tool again, and Tab has a long way to go. -->
        <button aria-pressed={tool === name} aria-label={names[name]} title={names[name]} onclick={() => (choose(name), free && sheet?.focus({ preventScroll: true }))}><Icon name={icon} /></button>
      {/each}
      {#if free}
        <button aria-haspopup="dialog" aria-expanded={pop === "sticker"} aria-label={c.addSticker} title={c.addSticker} onclick={() => (pop = pop === "sticker" ? null : "sticker")}><Icon name="sticker" /></button>
      {/if}
      <button aria-label={x.photo} title={x.photo} disabled={waiting} onclick={() => files?.click()}><Icon name="photo" /></button>
      <input class="sr" type="file" accept="image/png,image/jpeg,image/webp" multiple tabindex="-1" aria-hidden="true" bind:this={files} onchange={(e) => (addPhotos([...(e.currentTarget.files ?? [])]), (e.currentTarget.value = ""))} />
    </div>
    {#if !free}{@render looks()}{/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="set end" onclick={toSheet}>
      <button aria-label={x.remove} title={x.remove} disabled={!chosen} onclick={remove}><Icon name="trash" /></button>
      <button aria-label={x.undo} title={x.undo} aria-disabled={!past.length} onclick={undo}><Icon name="undo" /></button>
      <button aria-label={x.redo} title={x.redo} aria-disabled={!future.length} onclick={redo}><Icon name="redo" /></button>
      {#if free}
        <div class="set zoom" role="group" aria-label={c.zoom}>
          <button aria-label={c.farther} title={c.farther} onclick={() => zoom(1 / 1.2)}><Icon name="dash" /></button>
          <button class="named percent" title={c.actual} aria-label="{Math.round(scale * 100)}%. {c.actual}" onclick={() => zoom(1 / scale)}>{Math.round(scale * 100)}%</button>
          <button aria-label={c.closer} title={c.closer} onclick={() => zoom(1.2)}><Icon name="plus" /></button>
          <button aria-label={c.whole} title={c.whole} onclick={() => (view = viewOf(items, room.w, room.h))}><Icon name="fit" /></button>
        </div>
      {/if}
    </div>
  </div>
  {#if pop === "work"}<WorkPicker on={new Set(items.flatMap((i) => (i.t === "work" && i.work !== null ? i.work : [])))} onpick={addWork} onclose={() => (pop = null)} />
  {:else if pop === "sticker"}<StickerPicker onpick={addSticker} onclose={() => (pop = null)} />{/if}

  <div class="view" {@attach fit}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    {#if free && colored}<div class="looks" onclick={toSheet} onkeydown={(e) => e.key === "Escape" && land(picked)}>{@render looks()}</div>{/if}
    <div class="room" style:height={free ? undefined : `${tall * scale}px`} style:width={free ? undefined : `${WIDTH * scale}px`}>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="sheet" class:draw={tool !== "select"} class:space class:panning data-tool={tool} role="group" aria-label={free ? c.sheet : x.sheet} tabindex="0" bind:this={sheet}
        style:width={free ? undefined : `${WIDTH}px`} style:height={free ? undefined : `${tall}px`} style:transform={free ? undefined : `scale(${scale})`}
        style:background-size={free ? `${dots}px ${dots}px` : undefined} style:background-position={free ? `${eye.x}px ${eye.y}px` : undefined}
        onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={onUp} onlostpointercapture={onUp} onkeydown={onKey}
        ondblclick={() => presses > 1 && onTwice()} onwheel={free ? onWheel : undefined} onmousedown={(e) => free && e.button === 1 && e.preventDefault()}>
        {#if !items.length && !draft}<p class="hint">{free ? c.empty : x.empty}</p>{/if}
        <div class="plane" bind:this={plane} style:transform={free ? `translate(${eye.x}px,${eye.y}px) scale(${scale})` : undefined} style:--z={free ? scale : undefined}>
        {#each boxes as i (i.id)}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          {@const work = workOf(i)}
          <div class="piece {i.t}" in:arrive out:leave class:picked={picked === i.id} class:aim={aim === i.id || first === i.id} data-id={i.id} data-work={work?.id} data-paint={"color" in i ? i.color : undefined} data-size={"size" in i ? i.size : undefined} role="group" aria-label={says(i)} title={work && c.toOpen(work.title)} tabindex="0" onfocus={(e) => reach(e, i)}
            style:left="{i.x}px" style:top="{i.y}px" style:width="{i.w}px" style:height={isWords(i) ? undefined : `${i.h}px`} style:min-height={i.t === "sticky" ? `${i.min}px` : undefined} {@attach isWords(i) && measure(i.id)}>
            {#if isPhoto(i)}
              <img src={coverUrl(i.file)} alt="" draggable="false" />
            {:else if i.t === "work"}
              <WorkPiece title={i.title} {work} w={i.w} />
            {:else if i.t === "sticker"}
              <StickerShape name={i.name} />
            {:else}
              <textarea value={i.text} readonly={editing !== i.id} tabindex="-1" aria-label={x.pieces[i.t]} placeholder={isGroup(i) ? c.groupName : x.write} rows="1" oninput={(e) => onType(i.id, e.currentTarget)} onblur={(e) => document.activeElement !== e.currentTarget && onLeave(i.id)}></textarea>
            {/if}
            {#if picked === i.id}<span class="corner" title={x.resize}></span>{/if}
          </div>
        {/each}
        <svg width={free ? 1 : WIDTH} height={free ? 1 : tall} aria-hidden={!drawn.length}>
          {#each drawn as i (i.id)}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <g class={i.t} class:aim={aim === i.id || first === i.id} data-id={i.id} data-paint={i.color} role="img" aria-label={says(i)} tabindex={isStroke(i) ? -1 : 0} onfocus={(e) => (free || tool === "select") && reach(e, i)} stroke-width={thickness(i)}>
              {#snippet form(cls: string | undefined)}
                {#if isStroke(i)}<path class={cls} d={pathOf(i.pts)} />
                {:else if isLine(i)}<path class={cls} d="M{i.x} {i.y}L{i.x2} {i.y2}{i.t === 'arrow' ? headOf(i) : ''}" />
                {:else if i.t === "rect"}<rect class={cls} x={i.x} y={i.y} width={i.w} height={i.h} rx="6" />
                {:else if i.t === "oval"}<ellipse class={cls} cx={i.x + i.w / 2} cy={i.y + i.h / 2} rx={i.w / 2} ry={i.h / 2} />{/if}
              {/snippet}
              {@render form(undefined)}
              {@render form("hit")}
              {#if picked === i.id}
                {@const b = boundsOf(i)}
                {@const far = 10 * unit}
                <rect class="frame" x={b.x - far} y={b.y - far} width={b.w + 2 * far} height={b.h + 2 * far} rx={4 * unit} />
                {#if !isStroke(i)}<circle class="corner" cx={isLine(i) ? i.x2 : b.x + b.w} cy={isLine(i) ? i.y2 : b.y + b.h} r={8 * unit} />{/if}
              {/if}
            </g>
          {/each}
        </svg>
        {#if free}
          {#each drawn.filter(isLine) as i (i.id)}
            {#if i !== draft && (i.text || editing === i.id || picked === i.id)}
              <div class="word" class:blank={!i.text && editing !== i.id} data-id={i.id} style:left="{(i.x + i.x2) / 2}px" style:top="{(i.y + i.y2) / 2}px">
                <textarea value={i.text ?? ""} readonly={editing !== i.id} tabindex="-1" aria-label={c.word} placeholder={c.word} maxlength="200" rows="1" oninput={(e) => onType(i.id, e.currentTarget)} onblur={(e) => document.activeElement !== e.currentTarget && onLeave(i.id)}></textarea>
              </div>
            {/if}
          {/each}
        {/if}
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .board{border:1px solid var(--line);border-radius:var(--r);background:var(--panel);min-width:0}
  /* At the very top of the page, over the padding that App.svelte gives it. */
  .tools{position:sticky;top:-26px;z-index:3;display:flex;flex-wrap:wrap;gap:6px 14px;padding:8px 10px;border-bottom:1px solid var(--line);border-radius:var(--r) var(--r) 0 0;background:var(--panel)}
  .set{display:flex;flex-wrap:wrap;gap:2px;align-items:center}
  .end{margin-left:auto}
  .zoom{margin-left:12px}
  :is(.tools,.looks) button{display:grid;place-items:center;width:32px;height:32px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim)}
  :is(.tools,.looks) button:hover{color:var(--ink);background:var(--raise)}
  :is(.tools,.looks) button:is([aria-pressed=true],[aria-expanded=true]){color:var(--ink);background:var(--raise);box-shadow:inset 0 0 0 1.5px var(--ramp-2)}
  .tools button:is(:disabled,[aria-disabled=true]){opacity:.4;background:none;cursor:default}
  :is(.tools,.looks) button.paint{width:28px}
  .tools button.named{display:flex;align-items:center;gap:6px;width:auto;padding:0 10px;font-size:.93em}
  .tools button.percent{justify-content:center;min-width:3.9em;padding:0 4px;font-variant-numeric:tabular-nums}
  .paint::before{content:"";width:16px;height:16px;border-radius:50%;background:var(--c);box-shadow:0 0 0 1px color-mix(in srgb,var(--ink) 25%,transparent)}
  :is(.tools,.looks) i{width:var(--d);height:var(--d);border-radius:50%;background:currentColor}
  @media (max-width:900px){.tools{top:-16px}}

  /* The paints of the person, not colors of the program: the same in every theme, but for the ink, which is the color of its text. */
  [data-paint=ink]{--c:var(--ink)}
  [data-paint=red]{--c:oklch(.62 .21 25)}
  [data-paint=orange]{--c:oklch(.72 .17 55)}
  [data-paint=yellow]{--c:oklch(.83 .16 92)}
  [data-paint=green]{--c:oklch(.68 .16 150)}
  [data-paint=blue]{--c:oklch(.64 .16 250)}
  [data-paint=purple]{--c:oklch(.63 .19 300)}
  [data-paint=pink]{--c:oklch(.7 .18 350)}
  @media (forced-colors:active){
    [data-paint=ink]{--c:CanvasText}
    .paint::before,:is(.tools,.looks) i,.sticky,.sticker{forced-color-adjust:none}
    .paint::before{box-shadow:0 0 0 1px CanvasText}
    :is(.tools,.looks) i{background:ButtonText}
    .sticky.picked{outline-color:CanvasText!important}
  }

  .view{overflow-x:auto;overflow-y:hidden}
  /* The sheet has its own units, in pixels, and is scaled whole: words must break in the same place in every window, or the arrows would point at others. */
  .sheet{position:relative;transform-origin:0 0;overflow:clip;font-size:17px;line-height:1.45;background:radial-gradient(color-mix(in srgb,var(--dim) 32%,transparent) 1px,transparent 1.4px) 0 0/26px 26px}
  .sheet:focus-visible{outline-offset:-2px}
  .draw,.piece,g{touch-action:none}
  .draw{cursor:crosshair}
  .draw[data-tool=text]{cursor:text}
  .draw .piece,.draw g{pointer-events:none}
  .hint{position:absolute;inset:200px 0 auto;text-align:center;color:var(--dim);pointer-events:none}

  .piece{position:absolute;cursor:move;border-radius:6px}
  .piece:focus-visible{outline:0}
  /* `--z`: how close a free sheet is seen. What shows and takes a piece stays the same size in the window. */
  .picked{outline:calc(2px/var(--z,1)) solid var(--accent)!important;outline-offset:calc(3px/var(--z,1))}
  .picked:not(.group){z-index:1} /* a group stays under what is in it */
  .aim:not(.picked){outline:calc(2px/var(--z,1)) dashed var(--accent);outline-offset:calc(3px/var(--z,1))}
  .piece textarea{display:block;width:100%;height:100%;min-height:inherit;padding:0;border:0;outline:0;background:none;color:inherit;font:inherit;resize:none;overflow:hidden;field-sizing:content}
  .piece textarea:read-only{pointer-events:none}
  .text{padding:6px 8px;color:var(--c)}
  .text[data-size="2"]{font-size:24px;line-height:1.3}
  .text[data-size="3"]{font-size:36px;line-height:1.2;font-weight:600}
  .sticky{padding:14px;border-radius:2px 2px 14px 2px;background:color-mix(in oklab,var(--c) 58%,#fff);color:#1d1a14;box-shadow:0 1px 2px #0004,0 10px 18px -10px #0008}
  .sticky[data-paint=ink]{background:#f4f1ea}
  .sticky[data-size="2"]{font-size:22px;line-height:1.35}
  .sticky[data-size="3"]{font-size:30px;line-height:1.25;font-weight:600}
  .sticky textarea{min-height:0}
  .sticky textarea::placeholder{color:#1d1a1499}
  .photo img{display:block;width:100%;height:100%;border-radius:4px;box-shadow:0 1px 2px #0004,0 12px 22px -14px #000a}
  span.corner{position:absolute;right:calc(-10px/var(--z,1));bottom:calc(-10px/var(--z,1));width:calc(16px/var(--z,1));height:calc(16px/var(--z,1));border-radius:50%;background:var(--accent);border:calc(2px/var(--z,1)) solid var(--panel);cursor:nwse-resize}
  .group{padding:10px 14px;border:2px dashed color-mix(in srgb,var(--c) 55%,transparent);border-radius:14px;background:color-mix(in srgb,var(--c) 5%,transparent);font-weight:600}
  .group textarea{height:auto}

  svg{position:absolute;inset:0;z-index:2;pointer-events:none;overflow:visible}
  g{fill:none;stroke:var(--c);stroke-linecap:round;stroke-linejoin:round;pointer-events:stroke;cursor:move;outline:0}
  .marker{opacity:.38}
  .hit{stroke:transparent;stroke-width:calc(22px/var(--z,1))}
  g.aim{stroke:var(--accent);outline:0}
  .frame{stroke:var(--accent);stroke-width:calc(1.5px/var(--z,1));stroke-dasharray:calc(5px/var(--z,1));pointer-events:none}
  circle.corner{fill:var(--accent);stroke:var(--panel);stroke-width:calc(2px/var(--z,1));pointer-events:all;cursor:nwse-resize}

  /* The sheet of a Canvas: it fills its place, and what is on it moves and is scaled under it. */
  .free{display:flex;flex-direction:column;flex:1;min-height:0;border:0;border-radius:0;background:none}
  .free .tools{position:relative;top:0;align-items:center;padding:7px 12px;border-radius:0}
  .free .view{position:relative;flex:1;min-height:0;overflow:clip}
  .free .room,.free .sheet{width:100%;height:100%}
  .free .sheet{touch-action:none;cursor:grab}
  .free .draw{cursor:crosshair}
  .free .draw[data-tool=text]{cursor:text}
  .free .space{cursor:grab}
  .free .panning{cursor:grabbing}
  .space :is(.piece,g,.word){pointer-events:none}
  .free .plane{position:absolute;left:0;top:0;width:0;height:0;transform-origin:0 0}
  .looks{position:absolute;z-index:2;top:10px;left:50%;translate:-50%;display:flex;flex-wrap:wrap;justify-content:center;gap:4px 14px;width:max-content;max-width:calc(100% - 20px);padding:4px 8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);box-shadow:var(--shade)}
  .word{position:absolute;z-index:3;width:max-content;transform:translate(-50%,-50%);cursor:text}
  .draw .word{pointer-events:none}
  .word textarea{display:block;width:auto;max-width:260px;padding:2px 9px;border:0;border-radius:10px;outline:0;background:var(--bg);color:var(--ink);font:inherit;font-size:15px;line-height:1.35;text-align:center;resize:none;overflow:hidden;field-sizing:content}
  .word textarea:read-only{pointer-events:none}
  .blank textarea{outline:1px dashed var(--line);outline-offset:-1px}
  .word textarea::placeholder{color:var(--dim)}
</style>
