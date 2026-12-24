<script lang="ts">
  import { tick } from "svelte";
  import { coverUrl } from "../../lib/api";
  import { boundsOf, boxOf, headOf, heightOf, isLine, isPhoto, isShape, isStroke, isWords, moved, nextId, PAINTS, pathOf, resized, tenth, thickness, touches, WIDTH, type Item, type Paint, type Size } from "../../lib/board";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";
  import { sized } from "../../lib/sized";
  import { fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";

  // A sheet to write, draw and paste on. `items` is what is on it; `onchange` tells of each change, and `onphoto` stores a photo and answers the name of its file.
  // `onwait`: photos are on their way to the sheet, until the promise ends.
  let { items = $bindable(), onchange, onphoto, onwait }: { items: Item[]; onchange: () => void; onphoto: (photo: Blob) => Promise<string>; onwait?: (end: Promise<void>) => void } = $props();
  const x = t.notes.board;

  type Tool = "select" | "text" | "sticky" | "pen" | "marker" | "line" | "arrow" | "rect" | "oval" | "eraser";
  const TOOLS: [Tool, IconName][] = [["select", "pointer"], ["text", "text"], ["sticky", "sticky"], ["pen", "pen"], ["marker", "marker"], ["line", "line"], ["arrow", "arrow"], ["rect", "rect"], ["oval", "oval"], ["eraser", "eraser"]];
  const SIZES: Size[] = [1, 2, 3];

  let tool = $state<Tool>("select");
  // Each kind of tool remembers its color: a yellow post-it should not make the pen yellow.
  const paints = $state<Record<"ink" | "sticky" | "marker", Paint>>({ ink: "ink", sticky: "yellow", marker: "yellow" });
  let size = $state<Size>(1);
  let picked = $state<number | null>(null);
  let editing = $state<number | null>(null); // the words being typed
  let draft = $state.raw<Item | null>(null); // what is being drawn
  let width = $state(0);
  let sheet = $state<HTMLElement>();
  let files = $state<HTMLInputElement>();
  let waiting = $state(false); // for a photo to be stored

  const chosen = $derived(items.find((i) => i.id === picked));
  const kindOf = (of: string) => (of === "sticky" || of === "marker" ? of : "ink");
  const paint = $derived(chosen && !isPhoto(chosen) ? chosen.color : paints[kindOf(tool)]);
  const thick = $derived(chosen && !isPhoto(chosen) ? chosen.size : size);
  // Smaller than this, the words could not be read: a narrow window scrolls the sheet sideways.
  const scale = $derived(Math.max(0.7, (width || WIDTH) / WIDTH));
  const tall = $derived(heightOf(draft ? [...items, draft] : items));
  const boxes = $derived([...items.filter(isPhoto), ...items.filter(isWords)]); // words over the photos, and the drawings over both
  const drawn = $derived((draft ? [...items, draft] : items).filter((i) => isStroke(i) || isLine(i) || isShape(i)));

  let past = $state.raw<Item[][]>([]);
  let future = $state.raw<Item[][]>([]);

  /** Remembers the board as it is, for Undo. Before a change, or once before many small ones. */
  function remember() {
    past = [...past.slice(-99), items];
    future = [];
  }
  function put(next: Item[]) {
    items = next;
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
  const undo = () => ([past, future] = travel(past, future));
  const redo = () => ([future, past] = travel(future, past));

  /** What had the focus may be gone, and the keys are heard on the sheet only. */
  async function refocus() {
    await tick();
    if (document.activeElement === document.body) sheet?.focus({ preventScroll: true });
  }

  function choose(next: Tool) {
    tool = next;
    picked = editing = null;
  }

  function look(change: { color?: Paint; size?: Size }) {
    if (chosen && !isPhoto(chosen)) {
      remember();
      replace(chosen.id, (i) => ({ ...i, ...change }) as Item);
    }
    if (change.color) paints[kindOf(chosen?.t ?? tool)] = change.color;
    if (change.size) size = change.size;
  }

  function remove() {
    if (picked === null) return;
    remember();
    put(items.filter((i) => i.id !== picked));
    picked = editing = null;
    sheet?.focus({ preventScroll: true }); // what had the focus is gone
  }

  /** Where the pointer is, in the units of the sheet. */
  function at(e: { clientX: number; clientY: number }): [number, number] {
    const r = sheet!.getBoundingClientRect();
    return [tenth((e.clientX - r.left) / scale), tenth((e.clientY - r.top) / scale)];
  }

  /** The middle of the part of the sheet that is on screen. */
  function middle(): [number, number] {
    const r = sheet!.getBoundingClientRect();
    const [top, bottom] = [Math.max(r.top, 0), Math.min(r.bottom, innerHeight)];
    return at({ clientX: r.left + (WIDTH * scale) / 2, clientY: Math.max(top + 40, (top + bottom) / 2) });
  }

  async function edit(id: number) {
    const words = items.find((i) => i.id === id);
    if (!words || !isWords(words)) return;
    picked = editing = id;
    typed = false;
    await tick();
    sheet?.querySelector<HTMLElement>(`[data-id="${id}"] textarea`)?.focus({ preventScroll: true });
  }

  async function addWords(kind: "text" | "sticky", px: number, py: number) {
    const id = nextId(items);
    const w = kind === "text" ? 420 : 210;
    remember();
    put([...items, { t: kind, id, x: Math.min(px, WIDTH - w), y: Math.max(0, py), w, h: kind === "text" ? 40 : 170, ...(kind === "sticky" && { min: 170 }), text: "", color: paints[kindOf(kind)], size }]);
    tool = "select";
    await edit(id);
    typed = true; // the piece itself is what Undo takes away
  }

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
      if (i && isWords(i) && Math.abs(el.offsetHeight - i.h) > 1) items = items.map((o) => (o === i ? { ...i, h: el.offsetHeight } : o));
    });
  const fit = sized((el) => (width = el.clientWidth));

  type Hold = { pointer: number; from: [number, number]; was: Item | null; corner: boolean; went: boolean };
  let hold: Hold | null = null;

  function onDown(e: PointerEvent) {
    if (e.button !== 0 || (hold && hold.pointer !== e.pointerId)) return; // a second finger, or the palm
    const target = e.target as HTMLElement;
    if (editing !== null && target.closest(`[data-id="${editing}"]`) && !target.closest(".corner")) return; // the pointer is in the words being typed
    const from = at(e);
    const id = Number(target.closest<HTMLElement>("[data-id]")?.dataset.id ?? NaN);
    e.preventDefault(); // no selection of text, and the focus goes where it is sent below
    (document.activeElement as HTMLElement | null)?.blur?.(); // the words being typed are kept first
    if (tool === "text" || tool === "sticky") return void addWords(tool, ...from);
    sheet!.setPointerCapture?.(e.pointerId);
    if (tool === "select") {
      const was = items.find((i) => i.id === id) ?? null;
      picked = was?.id ?? null;
      hold = { pointer: e.pointerId, from, was, corner: !!target.closest(".corner"), went: false };
      ((was && sheet!.querySelector<HTMLElement>(`[data-id="${id}"]`)) || sheet!).focus({ preventScroll: true });
      return;
    }
    hold = { pointer: e.pointerId, from, was: null, corner: false, went: false };
    sheet!.focus({ preventScroll: true });
    if (tool === "eraser") rub(e);
    else if (tool === "pen" || tool === "marker") draft = { t: tool, id: nextId(items), pts: [...from], color: paints[kindOf(tool)], size };
  }

  function onMove(e: PointerEvent) {
    if (!hold || hold.pointer !== e.pointerId) return;
    const [px, py] = at(e);
    const [fx, fy] = hold.from;
    if (tool === "eraser") return rub(e);
    if (tool === "select") {
      const { was, corner } = hold;
      if (!was || (!hold.went && Math.hypot(px - fx, py - fy) < 4)) return;
      if (!hold.went) remember();
      hold.went = true;
      const end = isLine(was) ? [was.x2, was.y2] : isStroke(was) ? [0, 0] : [was.x + was.w, was.y + was.h];
      replace(was.id, () => (corner ? resized(was, end[0] + px - fx, end[1] + py - fy) : moved(was, px - fx, py - fy)));
    } else if (draft && isStroke(draft)) {
      const pts = [...draft.pts];
      for (const c of e.getCoalescedEvents?.() ?? [e]) {
        const [cx, cy] = at(c);
        if (Math.hypot(cx - pts[pts.length - 2], cy - pts[pts.length - 1]) >= 1.5) pts.push(cx, cy);
      }
      draft = { ...draft, pts };
    } else if (tool === "line" || tool === "arrow") {
      // With Shift, straight across, straight down or halfway between them.
      const turn = e.shiftKey ? Math.round(Math.atan2(py - fy, px - fx) / (Math.PI / 4)) * (Math.PI / 4) : null;
      const long = Math.hypot(px - fx, py - fy);
      draft = { t: tool, id: nextId(items), x: fx, y: fy, x2: turn === null ? px : tenth(fx + long * Math.cos(turn)), y2: turn === null ? py : tenth(fy + long * Math.sin(turn)), color: paints.ink, size };
    } else if (tool === "rect" || tool === "oval") {
      const side = Math.max(Math.abs(px - fx), Math.abs(py - fy));
      const to = e.shiftKey ? [fx + Math.sign(px - fx) * side, fy + Math.sign(py - fy) * side] : [px, py];
      draft = { t: tool, id: nextId(items), ...boxOf(fx, fy, to[0], to[1]), color: paints.ink, size };
    }
  }

  function onUp(e: PointerEvent) {
    if (!hold || hold.pointer !== e.pointerId) return;
    const held = hold;
    hold = null;
    const made = draft;
    draft = null;
    if (made) {
      const b = boundsOf(made);
      // A pen leaves a dot where it touches; a shape that small was only a click.
      if (made.t !== "pen" && made.t !== "marker" && b.w + b.h < 6) return;
      remember();
      put([...items, { ...made, id: nextId(items) }]); // a photo may have taken its number meanwhile
    } else if (tool === "select" && held.was && !held.went && !held.corner) void edit(held.was.id); // a press without a move: write
  }

  /** The eraser takes whole strokes, all of one pass in one Undo. */
  function rub(e: PointerEvent) {
    const [px, py] = at(e);
    const left = items.filter((i) => !touches(i, px, py));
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
      const id = editing;
      (e.target as HTMLElement).blur();
      ((id !== null && sheet!.querySelector<HTMLElement>(`[data-id="${id}"]`)) || sheet!).focus({ preventScroll: true });
      return;
    }
    const letter = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && (letter === "z" || letter === "y")) {
      e.preventDefault();
      return void (letter === "y" || e.shiftKey ? redo() : undo());
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const step = { ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[e.key];
    if (e.key === "Escape" && (picked !== null || tool !== "select")) choose("select");
    else if ((e.key === "Delete" || e.key === "Backspace") && picked !== null) remove();
    else if (e.key === "Enter" && chosen && isWords(chosen)) void edit(chosen.id);
    else if (e.key === "Enter" && (tool === "text" || tool === "sticky")) void addWords(tool, ...middle());
    else if (step && chosen) {
      if (!e.repeat) remember();
      replace(chosen.id, (i) => moved(i, step[0], step[1]));
    } else return;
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
        put([...items, { t: "photo", id, x: tenth(Math.max(0, Math.min(WIDTH - wide, where[0] - wide / 2))), y: tenth(Math.max(0, where[1] - 60)), w: wide, h: tenth((wide * h) / w), file: name }]);
        if (!hold) [tool, picked] = ["select", id]; // not under a pen that is drawing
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

  const says = (i: Item) => (isWords(i) && i.text.trim() ? `${x.pieces[i.t]}: ${i.text}` : x.pieces[i.t]);
</script>

<svelte:document onpaste={onPaste} ondrop={onDrop} />

<div class="board">
  <div class="tools" role="toolbar" aria-label={x.tools}>
    <div class="set" role="group" aria-label={x.tools}>
      {#each TOOLS as [name, icon] (name)}
        <button aria-pressed={tool === name} aria-label={x.tool[name]} title={x.tool[name]} onclick={() => choose(name)}><Icon name={icon} /></button>
      {/each}
      <button aria-label={x.photo} title={x.photo} disabled={waiting} onclick={() => files?.click()}><Icon name="photo" /></button>
      <input class="sr" type="file" accept="image/png,image/jpeg,image/webp" multiple tabindex="-1" aria-hidden="true" bind:this={files} onchange={(e) => (addPhotos([...(e.currentTarget.files ?? [])]), (e.currentTarget.value = ""))} />
    </div>
    <div class="set" role="group" aria-label={x.color}>
      {#each PAINTS as p (p)}<button class="paint" data-paint={p} aria-pressed={paint === p} aria-label={x.paint[p]} title={x.paint[p]} onclick={() => look({ color: p })}></button>{/each}
    </div>
    <div class="set" role="group" aria-label={x.size}>
      {#each SIZES as s (s)}<button aria-pressed={thick === s} aria-label={x.sizes[s]} title={x.sizes[s]} onclick={() => look({ size: s })}><i style:--d="{s * 4 + 1}px"></i></button>{/each}
    </div>
    <div class="set end">
      <button aria-label={x.remove} title={x.remove} disabled={picked === null} onclick={remove}><Icon name="trash" /></button>
      <button aria-label={x.undo} title={x.undo} aria-disabled={!past.length} onclick={undo}><Icon name="undo" /></button>
      <button aria-label={x.redo} title={x.redo} aria-disabled={!future.length} onclick={redo}><Icon name="redo" /></button>
    </div>
  </div>

  <div class="view" {@attach fit}>
    <div style:height="{tall * scale}px" style:width="{WIDTH * scale}px">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="sheet" class:draw={tool !== "select"} data-tool={tool} role="group" aria-label={x.sheet} tabindex="0" bind:this={sheet} style:width="{WIDTH}px" style:height="{tall}px" style:transform="scale({scale})"
        onpointerdown={onDown} onpointermove={onMove} onpointerup={onUp} onpointercancel={onUp} onlostpointercapture={onUp} onkeydown={onKey}>
        {#if !items.length && !draft}<p class="hint">{x.empty}</p>{/if}
        {#each boxes as i (i.id)}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="piece {i.t}" class:picked={picked === i.id} data-id={i.id} data-paint={isPhoto(i) ? undefined : i.color} data-size={isPhoto(i) ? undefined : i.size} role="group" aria-label={says(i)} tabindex="0" onfocus={() => editing === null && !hold && (picked = i.id)}
            style:left="{i.x}px" style:top="{i.y}px" style:width="{i.w}px" style:height={isPhoto(i) ? `${i.h}px` : undefined} style:min-height={i.t === "sticky" ? `${i.min}px` : undefined} {@attach isWords(i) && measure(i.id)}>
            {#if isPhoto(i)}
              <img src={coverUrl(i.file)} alt="" draggable="false" />
            {:else}
              <textarea value={i.text} readonly={editing !== i.id} tabindex="-1" aria-label={x.pieces[i.t]} placeholder={x.write} rows="1" oninput={(e) => onType(i.id, e.currentTarget)} onblur={(e) => document.activeElement !== e.currentTarget && onLeave(i.id)}></textarea>
            {/if}
            {#if picked === i.id}<span class="corner" title={x.resize}></span>{/if}
          </div>
        {/each}
        <svg width={WIDTH} height={tall} aria-hidden={!drawn.length}>
          {#each drawn as i (i.id)}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <g class={i.t} data-id={i.id} data-paint={isPhoto(i) ? undefined : i.color} role="img" aria-label={says(i)} tabindex={isStroke(i) ? -1 : 0} onfocus={() => !hold && tool === "select" && (picked = i.id)} stroke-width={isStroke(i) || isLine(i) || isShape(i) ? thickness(i) : 0}>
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
                <rect class="frame" x={b.x - 10} y={b.y - 10} width={b.w + 20} height={b.h + 20} rx="4" />
                {#if !isStroke(i)}<circle class="corner" cx={isLine(i) ? i.x2 : b.x + b.w} cy={isLine(i) ? i.y2 : b.y + b.h} r="8" />{/if}
              {/if}
            </g>
          {/each}
        </svg>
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
  .tools button{display:grid;place-items:center;width:32px;height:32px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim)}
  .tools button:hover{color:var(--ink);background:var(--raise)}
  .tools button[aria-pressed=true]{color:var(--ink);background:var(--raise);box-shadow:inset 0 0 0 1.5px var(--ramp-2)}
  .tools button:is(:disabled,[aria-disabled=true]){opacity:.4;background:none;cursor:default}
  .tools button.paint{width:28px}
  .paint::before{content:"";width:16px;height:16px;border-radius:50%;background:var(--c);box-shadow:0 0 0 1px color-mix(in srgb,var(--ink) 25%,transparent)}
  .tools i{width:var(--d);height:var(--d);border-radius:50%;background:currentColor}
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
    .paint::before,.tools i,.sticky{forced-color-adjust:none}
    .paint::before{box-shadow:0 0 0 1px CanvasText}
    .tools i{background:ButtonText}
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
  .picked{outline:2px solid var(--accent)!important;outline-offset:3px;z-index:1}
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
  span.corner{position:absolute;right:-10px;bottom:-10px;width:16px;height:16px;border-radius:50%;background:var(--accent);border:2px solid var(--panel);cursor:nwse-resize}

  svg{position:absolute;inset:0;z-index:2;pointer-events:none;overflow:visible}
  g{fill:none;stroke:var(--c);stroke-linecap:round;stroke-linejoin:round;pointer-events:stroke;cursor:move;outline:0}
  .marker{opacity:.38}
  .hit{stroke:transparent;stroke-width:22px}
  .frame{stroke:var(--accent);stroke-width:1.5px;stroke-dasharray:5 5;pointer-events:none}
  circle.corner{fill:var(--accent);stroke:var(--panel);stroke-width:2px;pointer-events:all;cursor:nwse-resize}
</style>
