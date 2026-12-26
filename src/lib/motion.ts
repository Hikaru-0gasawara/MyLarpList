// How the program moves. What is done is done at once, and the movement is only drawn over it: no click, key or focus waits for one, and a press in the middle of one starts another.
// app.css has what needs no script: what comes in with its page, windows, marks that slide, what is under the pointer.

const OUT = "cubic-bezier(.23,1,.32,1)";
/** Goes a little past its end and comes back. */
const SPRING = "linear(0,.3 8%,.76 18%,1.04 28%,1.11 36%,1.06 47%,1 60%,.985 70%,1)";

/** Whether nothing moves. App.svelte writes it on the root, from the settings. */
export const still = () => document.documentElement.dataset.motion !== "on";

const inSight = ({ top, bottom, left, right, width }: DOMRect) => width > 0 && bottom > 0 && top < innerHeight && right > 0 && left < innerWidth;
/** What is drawn over the page. A window over it is over that too, unless it is drawn in the window. */
const over = (el: Element) => el.closest("dialog[open]") ?? document.body;

type Going = { copy: HTMLElement; at: DOMRect; room?: DOMRect; moved: [Element, number, number][]; put: () => void };
let going: Going[] = [];
function place() {
  const all = going;
  going = [];
  for (const { put } of all) put();
  const found = all.map(({ copy }) => copy.getBoundingClientRect());
  all.forEach(({ copy, at, room, moved }, i) => {
    // A parent that is moved or scaled is what it is placed by, not the window.
    const now = found[i];
    const by = now.width / at.width || 1;
    Object.assign(copy.style, { left: `${(at.left - now.left) / by}px`, top: `${(at.top - now.top) / by}px`, width: `${at.width / by}px`, height: `${at.height / by}px` });
    // What was scrolled out of the page stays out of sight.
    if (room) copy.style.clipPath = `inset(${[room.top - at.top, at.right - room.right, at.bottom - room.bottom, room.left - at.left].map((x) => `${x / by}px`).join(" ")})`;
  });
  for (const { moved } of all) for (const [x, left, top] of moved) Object.assign(x, { scrollLeft: left, scrollTop: top });
}

/** A picture of an element, in its place and beside it, as its look may depend on what is around it. Nothing finds, reads or presses it. */
function ghost(el: HTMLElement | SVGElement) {
  const at = el.getBoundingClientRect();
  const copy = el.cloneNode(true) as typeof el;
  const parts = [...copy.querySelectorAll("*")];
  for (const x of [copy, ...parts]) {
    for (const { name } of [...x.attributes]) if (/^(id|name|tabindex|autofocus|data-(?!paint|size|side))/.test(name)) x.removeAttribute(name);
  }
  for (const x of copy.querySelectorAll("img")) [x.loading, x.decoding] = ["eager", "sync"]; // else it is empty for a moment
  copy.setAttribute("aria-hidden", "true");
  copy.setAttribute("inert", "");
  copy.classList.add("ghost");
  copy.style.cssText += ";animation:none;transition:none;pointer-events:none";
  if (!(copy instanceof HTMLElement)) {
    el.after(copy);
    return copy;
  }
  copy.style.cssText += `;position:fixed;inset:0 auto auto 0;width:${at.width}px;height:${at.height}px;margin:0;box-sizing:border-box`;
  // A copy forgets what was chosen in a list, and how far a row was moved.
  const moved: [Element, number, number][] = [];
  [el, ...el.querySelectorAll("*")].forEach((x, i) => {
    const twin = i ? parts[i - 1] : copy;
    if (x instanceof HTMLSelectElement) (twin as HTMLSelectElement).selectedIndex = x.selectedIndex;
    if (x.scrollLeft || x.scrollTop) moved.push([twin, x.scrollLeft, x.scrollTop]);
    // Of a long list, what is far below the window is not drawn again. What is above keeps the rest in its place.
    if (x.parentElement?.matches(".posters,.wall,tbody") && x.getBoundingClientRect().top > innerHeight + 400) twin.remove();
  });
  const room = el.closest("dialog,main")?.getBoundingClientRect();
  const [home, next] = [el.parentNode, el.nextSibling];
  // All that go with one press are put in and measured together: one by one, the page would be laid out again for each.
  if (!going.length) queueMicrotask(place);
  going.push({ copy, at, room, moved, put: () => home?.insertBefore(copy, next?.parentNode === home ? next : null) });
  return copy;
}

/** The place of one among those that come, or go, with the same press. */
function inTurn() {
  let n = 0;
  return () => {
    if (!n) queueMicrotask(() => (n = 0));
    return n++;
  };
}
const goes = inTurn();
const comes = inTurn();

/** For `out:`. What goes away is gone at once, and leaves a picture that fades. `to`: what the picture becomes. */
export function leave(el: HTMLElement | SVGElement, to: Keyframe = { opacity: 0, scale: 0.92 }) {
  // shortcut: of a whole page of covers only the first ones are seen to go, raise it if a page of pictures stops being slow to copy.
  if (!still() && goes() < 16 && inSight(el.getBoundingClientRect())) {
    const copy = ghost(el);
    copy.animate([to], { duration: 190, easing: OUT, fill: "forwards" }).onfinish = () => copy.remove();
  }
  return { duration: 0 };
}

/** The page that goes: it fades under the parts of the next one, so that the screen is never empty. */
export function leavePage(main: HTMLElement, back: boolean) {
  // shortcut: a page of more than some 400 covers goes at once, leave out what is above the window too if that is seen.
  if (still() || main.getElementsByTagName("*").length > 6000) return;
  const copy = ghost(main);
  copy.animate([{ opacity: 0, translate: `0 ${back ? 14 : -14}px` }], { duration: 200, easing: OUT, fill: "forwards" }).onfinish = () => copy.remove();
}

/** For `in:`. What comes to a page that is already there, one after the other when they are many. `from`: what it is at first. */
export function arrive(el: Element, from: Keyframe = { opacity: 0, scale: 0.88 }) {
  if (!still()) el.animate([{ easing: SPRING, ...from, offset: 0 }], { duration: 380, delay: Math.min(comes(), 16) * 18, fill: "backwards" });
  return { duration: 0 };
}

/** For `in:` and `out:` of what stands between two parts of a page: what is under it goes down to make room, and comes back up. */
export function unfold(el: HTMLElement) {
  if (!still()) {
    const none = { height: "0px", minHeight: "0px", paddingBlock: "0px", marginBlock: "0px", borderBlockWidth: "0px", opacity: 0 };
    el.animate([{ ...none, overflow: "clip", offset: 0 }, { height: `${el.offsetHeight}px`, overflow: "clip" }], { duration: 300, easing: OUT });
  }
  return { duration: 0 };
}
export function fold(el: HTMLElement) {
  const height = el.offsetHeight;
  if (!still() && inSight(el.getBoundingClientRect())) {
    const { marginTop, marginBottom } = getComputedStyle(el);
    leave(el);
    const room = document.createElement("div");
    room.setAttribute("inert", "");
    el.after(room);
    room.animate({ height: [`${height}px`, "0px"], marginTop: [marginTop, "0px"], marginBottom: [marginBottom, "0px"] }, { duration: 260, easing: OUT }).onfinish = () => room.remove();
  }
  return { duration: 0 };
}

/** The same for all that is in `box`, a list too long for `animate:`, which lays the page out again for each one that goes. It is called before the list changes. */
export function glideAll(box: Element | undefined) {
  if (!still()) for (const el of box?.children ?? []) glide(el, { from: el.getBoundingClientRect() });
}
const glides = new WeakMap<Element, Animation>();
let gliding: [Element, DOMRect][] = [];
/** For `animate:`. The ones that stay go to their new places. All are measured before the first one moves: in turns, as `flip` does it, the page would be laid out again for each. */
export function glide(el: Element, { from }: { from: DOMRect }) {
  if (!still()) {
    if (!gliding.length) queueMicrotask(slide);
    gliding.push([el, from]);
  }
  return { duration: 0 };
}
function slide() {
  const all = gliding;
  gliding = [];
  for (const [el] of all) glides.get(el)?.cancel(); // one that was still on its way goes on from where it is seen
  const places = all.map(([el]) => el.getBoundingClientRect());
  all.forEach(([el, from], i) => {
    const to = places[i];
    if (!from.width || !to.width || !(inSight(from) || inSight(to))) return;
    if (from.left === to.left && from.top === to.top && from.width === to.width && from.height === to.height) return;
    const translate = `${from.left + from.width / 2 - to.left - to.width / 2}px ${from.top + from.height / 2 - to.top - to.height / 2}px`;
    glides.set(el, el.animate([{ translate, scale: `${from.width / to.width} ${from.height / to.height}`, offset: 0 }], { duration: 340, easing: OUT }));
  });
}

const told = new WeakMap<Element, unknown>();
const moving = new Set<Element>(); // until `appear` has seen the same change: what moves as one is not to come in part by part too
type Move = (el: HTMLElement, now: unknown, before: unknown) => void;
/** An attachment: when `value` changes, the element moves. Not the first time, when it comes in with its page. */
export const when = (value: unknown, move: Move) => (el: HTMLElement) => {
  const before = told.get(el);
  const changed = told.has(el) && !Object.is(before, value);
  told.set(el, value);
  if (!changed || still()) return;
  moving.add(el);
  queueMicrotask(() => moving.delete(el));
  move(el, value, before);
};

/** A text or a number turns over like a counter: up when it grows, down when it shrinks. */
export const roll: Move = (el, now, before) => el.animate({ opacity: [0, 1], translate: [`0 ${(now as number) < (before as number) ? -0.8 : 0.8}em`, "0 0"] }, { duration: 420, easing: SPRING });
export const pop: Move = (el) => el.animate({ scale: [1, 1.14, 0.97, 1] }, { duration: 420, easing: "ease-out" });
/** What is in it comes in again, one after the other. */
export const deal: Move = (el) => {
  [...el.children].slice(0, 40).forEach((x, i) => x.animate({ opacity: [0, 1], translate: ["0 14px", "0 0"] }, { duration: 340, delay: Math.min(i, 16) * 18, easing: OUT, fill: "backwards" }));
};
/** The next one comes from its side: from the right when it is later, from the left when it is earlier. */
export const turn: Move = (el, now, before) => el.animate({ opacity: [0, 1], translate: [`${(now as number) < (before as number) ? -28 : 28}px 0`, "0 0"] }, { duration: 340, easing: OUT });

/** What was just finished. */
export const cheer: Move = (el, now) => now && burst(el, { pieces: 30 });

const DRAWN = ".app,.wave,.burst,.carried,.held,[inert],main>*,dialog>*,option,.sr,.sr *,[contenteditable] *";
/** What comes to the page that is there, or a text that changes, and has no way of its own: it fades in. So nothing shows up in one step. A page and a window bring in their own parts. */
export function appear() {
  const watch = new MutationObserver((changes) => {
    if (still()) return;
    const fresh = new Set<Element>();
    const said = new Set<Element>();
    for (const { target, addedNodes } of changes) {
      if (target instanceof Text && target.parentElement) said.add(target.parentElement);
      for (const x of addedNodes) {
        if (x instanceof Element) fresh.add(x);
        else if (x instanceof Text && x.data.trim()) said.add(target as Element);
      }
    }
    const inFresh = (x: Element) => {
      for (let up = x.parentElement; up; up = up.parentElement) if (fresh.has(up) || moving.has(up)) return true;
      return false;
    };
    const free = (x: Element) => x.isConnected && !x.matches(DRAWN) && !inFresh(x) && !x.getAnimations().length && inSight(x.getBoundingClientRect());
    // All are looked at before the first one moves: in turns, the page would be laid out again for each.
    const come = [...fresh].slice(0, 400).filter(free).slice(0, 40);
    const told = [...said].slice(0, 40).filter((x) => !fresh.has(x) && free(x));
    let n = 0;
    for (const x of come) {
      const from = x instanceof SVGElement ? { scale: 0.3, opacity: 0, easing: SPRING } : { translate: "0 8px", opacity: 0, easing: OUT };
      x.animate([{ ...from, offset: 0 }], { duration: 300, delay: Math.min(n++, 14) * 16, fill: "backwards" });
    }
    for (const x of told) x.animate([{ opacity: 0.25, offset: 0 }], { duration: 260, easing: "ease-out" });
  });
  watch.observe(document.body, { subtree: true, childList: true, characterData: true });
  return () => watch.disconnect();
}

const CONTROLS = "button,summary,select,[role=option],label:has(input:is([type=checkbox],[type=radio])),label.stub,input.plate";
const controlOf = (e: MouseEvent) => {
  const el = e.target instanceof Element ? e.target.closest<HTMLElement>(CONTROLS) : null;
  return still() || e.button || !el || el.matches(":disabled,[aria-disabled=true],[data-plus]") ? null : el; // the +1 has its own
};

/** Every control answers: a wave goes out from where it was pressed, and it springs back as it does what it does. A key presses it in its middle. Only once let go does it change size: smaller under the pointer, it could miss the click. */
export function answer() {
  const down = (e: MouseEvent) => {
    const el = controlOf(e);
    if (el) wave(el, e.clientX, e.clientY);
  };
  const click = (e: MouseEvent) => {
    const el = controlOf(e);
    if (!el || el.matches("select")) return;
    const { left, top, width, height } = el.getBoundingClientRect();
    if (!e.detail && width) wave(el, left + width / 2, top + height / 2);
    // The same few pixels on each side, whatever its size.
    const small = Math.max(0.88, 1 - 8 / Math.max(width, height, 1));
    el.animate({ scale: [1, small, 1 + (1 - small) * 0.4, 1], offset: [0, 0.25, 0.6, 1] }, { duration: 320, easing: "ease-out" });
  };
  document.addEventListener("pointerdown", down, true);
  document.addEventListener("click", click, true);
  return () => {
    document.removeEventListener("pointerdown", down, true);
    document.removeEventListener("click", click, true);
  };
}

function wave(el: HTMLElement, x: number, y: number) {
  const face = el.querySelector(":scope > .art") ?? el; // of a cover, its picture
  const at = face.getBoundingClientRect();
  const { color, borderRadius } = getComputedStyle(face);
  const far = Math.hypot(Math.max(x - at.left, at.right - x), Math.max(y - at.top, at.bottom - y));
  const box = document.createElement("span");
  const drop = document.createElement("i");
  box.className = "wave";
  box.style.cssText = `left:${at.left}px;top:${at.top}px;width:${at.width}px;height:${at.height}px;border-radius:${borderRadius};color:${color}`;
  drop.style.cssText = `left:${x - at.left - far}px;top:${y - at.top - far}px;width:${2 * far}px;height:${2 * far}px`;
  box.append(drop);
  over(el).append(box);
  drop.animate({ scale: [0.08, 1], opacity: [0.26, 0] }, { duration: 560, easing: OUT, fill: "forwards" }).onfinish = () => box.remove();
  // The press may move the control itself, as the one that hides the menu does: the wave goes along.
  const along = () => {
    if (!box.isConnected) return;
    if (!face.isConnected) return box.remove();
    const now = face.getBoundingClientRect();
    box.style.translate = `${now.left + now.width / 2 - at.left - at.width / 2}px ${now.top + now.height / 2 - at.top - at.height / 2}px`;
    requestAnimationFrame(along);
  };
  requestAnimationFrame(along);
}

/** A small feast around an element: a ring opens, and pieces fly out and fall. `word` leaps from it. */
export function burst(el: Element | null | undefined, { pieces = 14, word = "" } = {}) {
  const at = el?.getBoundingClientRect();
  if (still() || !el || !at || !inSight(at)) return;
  const box = document.createElement("span");
  box.className = "burst";
  box.setAttribute("aria-hidden", "true");
  box.style.cssText = `left:${at.left + at.width / 2}px;top:${at.top + at.height / 2}px`;
  const add = (kind: string, css: string, frames: Keyframe[], timing: KeyframeAnimationOptions) => {
    const x = document.createElement("i");
    x.className = kind;
    x.style.cssText = css;
    box.append(x);
    return x.animate(frames, { fill: "both", ...timing });
  };
  const [w, h] = [Math.min(at.width, 260), Math.min(at.height, 260)];
  const much = pieces > 20 ? 1.7 : 1;
  for (const late of much > 1 ? [0, 110] : [0]) {
    add("ring", `width:${w}px;height:${h}px;margin:${-h / 2}px 0 0 ${-w / 2}px;border-radius:${getComputedStyle(el).borderRadius}`, [{ opacity: 0.9, scale: 0.9 }, { opacity: 0, scale: `${1 + (34 * much) / w} ${1 + (34 * much) / h}` }], { duration: 520, delay: 50 + late, easing: OUT });
  }
  for (let i = 0; i < pieces; i++) {
    const angle = ((i + Math.random() * 0.8) / pieces) * 2 * Math.PI;
    const reach = (0.65 + Math.random() * 0.5) * 38 * much;
    const [x, y] = [Math.cos(angle) * (w / 2 + reach), Math.sin(angle) * (h / 2 + reach)];
    const turned = (Math.random() - 0.5) * 540;
    const straight = i % 3 === 1 ? `rotate:${angle}rad` : "";
    add(["dot", "dash", "bit"][i % 3], `--c:var(--${["pop", "accent", "pop", "ink"][i % 4]});${straight}`, [
      { translate: `${x * 0.45}px ${y * 0.45}px`, scale: 0.2, opacity: 1 },
      { translate: `${x}px ${y}px`, scale: 1, opacity: 1, offset: 0.5, easing: "ease-in" },
      { translate: `${x * 1.12}px ${y + 22 * much}px`, scale: 0.2, opacity: 0, ...(i % 3 === 1 ? {} : { rotate: `${turned}deg` }) },
    ], { duration: 640 + Math.random() * 320 * much, delay: 60 + Math.random() * 50, easing: OUT });
  }
  let last: Animation | undefined;
  if (word) {
    last = add("word", "", [
      { translate: "-50% -40%", scale: 0.4, opacity: 0, rotate: "0deg" },
      { translate: "-50% -190%", scale: 1.3, opacity: 1, rotate: "-7deg", offset: 0.3 },
      { translate: "-50% -215%", scale: 1, opacity: 1, rotate: "4deg", offset: 0.6 },
      { translate: "-50% -300%", scale: 0.9, opacity: 0, rotate: "0deg" },
    ], { duration: 900, easing: "ease-out" });
    box.querySelector(".word")!.textContent = word;
  }
  over(el).append(box);
  setTimeout(() => box.remove(), last ? 1000 : 1200 * much);
}

// The cover goes along with the person, from the page that is left to its place in the one that opens.
let carried: { copy: HTMLElement; from: DOMRect } | null = null;

/** Where an element will rest, when it or its page is still coming in. */
export function restOf(el: Element) {
  const back: (() => void)[] = [];
  if (still()) return el.getBoundingClientRect();
  for (let x: Element | null = el; x; x = x.parentElement) {
    for (const a of x.getAnimations()) {
      const { currentTime } = a;
      a.currentTime = a.effect!.getComputedTiming().endTime!;
      back.push(() => (a.currentTime = currentTime));
    }
  }
  const at = el.getBoundingClientRect();
  for (const undo of back) undo();
  return at;
}

/** Before the page goes: `art` is the box of a cover on it. */
export function lift(art: Element | null | undefined) {
  carried?.copy.remove();
  carried = null;
  const from = art?.getBoundingClientRect();
  if (still() || !art?.firstElementChild || !from || !inSight(from)) return;
  const copy = document.createElement("span");
  copy.className = "carried";
  copy.setAttribute("aria-hidden", "true");
  copy.style.cssText = `left:${from.left}px;top:${from.top}px;width:${from.width}px;height:${from.height}px;border-radius:${getComputedStyle(art).borderRadius}`;
  copy.append(art.firstElementChild.cloneNode(true));
  for (const x of copy.querySelectorAll("img")) [x.loading, x.decoding] = ["eager", "sync"];
  document.body.append(copy);
  const mine = (carried = { copy, from });
  setTimeout(() => carried === mine && land(null), 700); // a page that could not be read never says so
}

/** Once the new page is there: `art` is where the cover goes. Without a place for it in sight, it fades where it is. */
export function land(art: Element | null | undefined) {
  if (!carried) return;
  const { copy, from } = carried;
  carried = null;
  const to = art ? restOf(art) : null;
  const end = () => copy.remove();
  if (!art || !to || !inSight(to)) return void (copy.animate([{ opacity: 0 }], { duration: 160, fill: "forwards" }).onfinish = end);
  copy.style.cssText = `left:${to.left}px;top:${to.top}px;width:${to.width}px;height:${to.height}px;border-radius:${getComputedStyle(art).borderRadius}`;
  const timing = { duration: 460, easing: "cubic-bezier(.3,.85,.2,1)" };
  art.animate({ visibility: ["hidden", "hidden"] }, timing);
  const landed = () => {
    end();
    for (const x of [...art.children].slice(1)) arrive(x, { opacity: 0, scale: 0.5 }); // the score and the ribbon, which the flying one covered
  };
  copy.animate({ transform: [`translate(${from.left - to.left}px,${from.top - to.top}px) scale(${from.width / to.width},${from.height / to.height})`, "none"] }, timing).onfinish = landed;
}

/** What a window shows stays in it until the window is out of sight. */
export function afterClose(e: Event, done: () => unknown) {
  const dialog = e.currentTarget as HTMLDialogElement;
  if (still()) return void done();
  setTimeout(() => dialog.open || done(), 200);
}
