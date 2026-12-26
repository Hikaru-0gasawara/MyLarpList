<script lang="ts">
  import { untrack } from "svelte";
  import { changeStatus, putIn } from "../adding";
  import { STATUSES, statusName } from "../library";
  import { arrive, burst, leave, still } from "../motion";
  import { app } from "../state.svelte";
  import { t } from "../strings";
  import type { Status, WorkCard } from "../types";
  import Icon from "./Icon.svelte";
  import StateMark from "./StateMark.svelte";
  import StatusMenu from "./StatusMenu.svelte";

  // The status of a work, changed on its cover, wherever covers are: once, in App.svelte.
  // The ribbon of a cover opens the ribbons of the other statuses, and so do the right button and the Menu key, on a row of the table too.
  // A cover held and moved in a list with `data-carry` goes along with the mouse, and is let go over anything with `data-drop`: a status, which the tray at the foot of the window always has, a Folder, or "out" of the one that is open.
  // shortcut: a finger scrolls the list and has the ribbon, add a long press if somebody uses this with a touch screen.
  const HELD = 96; // px: how wide a cover is while it is carried
  const OVER = 58; // over a place: it leaves the name of it in sight
  const COVER = ".poster[data-work],tbody [data-work]";

  let menu = $state.raw<{ work: WorkCard; at: DOMRect } | null>(null);
  let press: { x: number; y: number; el: HTMLElement; work: WorkCard } | null = null; // the button is down on a cover
  let held = $state.raw<{ work: WorkCard; el: HTMLElement; copy: HTMLElement; width: number } | null>(null);
  let over: Element | null = null;
  let point = [0, 0]; // where the mouse is
  const inside = $derived(app.route.screen === "library" ? app.folders.find((x) => app.route.screen === "library" && x.id === app.route.folder) : undefined);
  let moved = false; // what a hold ends over was not clicked

  const workOf = (el: HTMLElement) => app.works.find((w) => String(w.id) === el.dataset.work);
  const find = (e: Event, selector: string) => (e.target instanceof Element ? e.target.closest<HTMLElement>(selector) : null);

  function click(e: MouseEvent) {
    if (moved && e.detail) return stop(e);
    if (find(e, "[role=menu]")) return;
    const open = menu;
    menu = null;
    const ribbon = find(e, ".ribbon");
    const work = ribbon && find(e, COVER);
    if (!work) return;
    stop(e);
    if (open?.work.id !== Number(work.dataset.work)) show(work, ribbon);
  }
  function context(e: MouseEvent) {
    const el = find(e, COVER);
    if (!el) return;
    e.preventDefault();
    el.focus({ preventScroll: true });
    show(el, el.querySelector(".ribbon") ?? el.closest("tr")?.querySelector(".state") ?? el);
  }
  function show(el: HTMLElement, by: Element) {
    const work = workOf(el);
    if (work) menu = { work, at: by.getBoundingClientRect() };
  }
  function pick(s: Status) {
    const { work } = menu!;
    menu = null;
    void changeStatus(work, s);
  }
  const stop = (e: Event) => (e.preventDefault(), e.stopPropagation());

  function down(e: PointerEvent) {
    moved = false;
    const el = e.button || e.pointerType === "touch" ? null : find(e, "[data-carry] [data-work]");
    const work = el && workOf(el);
    press = work ? { x: e.clientX, y: e.clientY, el, work } : null;
  }
  function move(e: PointerEvent) {
    if (!press) return;
    if (!(e.buttons & 1)) return end(); // let go where it was not heard
    const [x, y] = [e.clientX - press.x, e.clientY - press.y];
    if (!held) {
      if (Math.hypot(x, y) < 6) return; // a hand that shakes still clicks
      lift();
    }
    held!.copy.style.translate = `${x}px ${y}px`;
    point = [e.clientX, e.clientY];
    look();
  }
  const look = () => aim(document.elementFromPoint(point[0], point[1])?.closest("[data-drop]") ?? null);
  /** The Folders are at the top of the list, which may be scrolled away: a cover held near its top edge brings them back. */
  function pull() {
    const main = held && document.querySelector("main");
    if (!main) return;
    if (point[1] < main.getBoundingClientRect().top + 56 && main.scrollTop > 0) {
      main.scrollTop -= 14;
      look();
    }
    requestAnimationFrame(pull);
  }
  function lift() {
    const { el, work, x, y } = press!;
    menu = null;
    moved = true;
    const row = el.closest("tr");
    const face = (row ?? el).querySelector(".art,.thumb") ?? el;
    let at = face.getBoundingClientRect();
    if (row) at = new DOMRect(x - at.width / 2, y - at.height / 2, at.width, at.height); // held by its title, the small cover comes to the mouse
    const copy = document.createElement("span");
    copy.className = "held";
    copy.setAttribute("aria-hidden", "true");
    copy.style.cssText = `left:${at.left}px;top:${at.top}px;width:${at.width}px;height:${at.height}px;border-radius:calc(var(--r)*${at.width / HELD});transform-origin:${x - at.left}px ${y - at.top}px`;
    if (face.firstElementChild) copy.append(face.firstElementChild.cloneNode(true));
    document.body.append(copy);
    become(copy, sized(at.width, HELD));
    (row ?? el).dataset.lifted = "";
    document.documentElement.dataset.carrying = "";
    held = { work, el: row ?? el, copy, width: at.width };
    point = [innerWidth, innerHeight];
    pull();
  }
  const sized = (width: number, to: number) => ({ scale: width ? to / width : 1, rotate: "-4deg" });
  function become(copy: HTMLElement, look: Record<string, string | number>, done?: () => void) {
    if (!still()) return void (copy.animate([look], { duration: 240, easing: "cubic-bezier(.23,1,.32,1)", fill: "forwards" }).onfinish = () => done?.());
    for (const [name, value] of Object.entries(look)) copy.style.setProperty(name, String(value));
    done?.();
  }
  function aim(to: Element | null) {
    if (to === over) return;
    over?.removeAttribute("data-over");
    to?.setAttribute("data-over", "");
    if (held && !to !== !over) become(held.copy, sized(held.width, to ? OVER : HELD));
    over = to;
  }

  /** Lets go of what is held: over a place, it goes into it, and otherwise back to its own. */
  function end(into: Element | null = null) {
    press = null;
    if (!held) return;
    const { copy, el } = held;
    held = null;
    aim(null);
    delete el.dataset.lifted;
    delete document.documentElement.dataset.carrying;
    become(copy, into ? { scale: 0.1, opacity: 0 } : { translate: "0 0", scale: 1, rotate: "0deg" }, () => copy.remove());
  }
  function up() {
    if (!held) return end();
    const { work } = held;
    const [to, place] = [over, over?.getAttribute("data-drop")];
    if (!to || !place || place === work.status) return end();
    burst(to);
    end(to);
    const folder = place === "out" ? inside : app.folders.find((x) => place === `folder:${x.id}`);
    if (folder) void putIn(folder, work, place !== "out");
    else void changeStatus(work, place as Status);
  }
  function key(e: KeyboardEvent) {
    if (!held || e.key !== "Escape") return;
    stop(e);
    end();
  }
  // Another page, by a key or a side button of the mouse: neither goes along.
  $effect(() => {
    void app.route;
    untrack(() => ((menu = null), end()));
  });
</script>

<svelte:document onclickcapture={click} oncontextmenu={context} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => end()} ondragstart={(e) => find(e, "[data-carry]") && e.preventDefault()} onkeydowncapture={key} />
<svelte:window onblur={() => end()} />

{#if menu}
  {@const { work, at } = menu}
  {#key work.id}
    <StatusMenu label={t.found.statusOf(work.title)} header={t.found.changeTip} type={work.media_type} current={work.status} {at} onpick={pick} onclose={() => (menu = null)} />
  {/key}
{/if}
{#if held}
  <!-- Only for the mouse that holds a cover: without one, the menu does the same. -->
  <div class="tray" aria-hidden="true" in:arrive={{ opacity: 0, translate: "0 60px" }} out:leave={{ opacity: 0, translate: "0 40px" }}>
    {#each STATUSES as s (s)}
      <span class="spot" class:now={s === held.work.status} data-drop={s}><StateMark status={s} type={held.work.media_type} ribbon />{statusName(s, held.work.media_type)}</span>
    {/each}
    {#if inside}<span class="spot" data-drop="out"><i><Icon name="folder" /></i>{t.folders.takeOut}</span>{/if}
  </div>
{/if}

<style>
  .tray{position:fixed;z-index:10;inset:auto 14px 22px;margin-inline:auto;display:flex;gap:8px;width:max-content;max-width:calc(100% - 28px);padding:8px;border:1px solid var(--line);border-radius:calc(var(--r)*1.2);background:var(--panel);box-shadow:var(--shade)}
  .spot{position:relative;display:grid;justify-items:center;align-content:end;width:7.6em;height:6.4em;padding:0 6px 10px;border-radius:calc(var(--r)*.75);background:var(--raise);font-weight:600;text-align:center;overflow-wrap:anywhere;transition:background-color .16s,scale .34s var(--spring)}
  .spot :global(.ribbon){right:auto;left:50%;translate:-50% 0;transition:scale .34s var(--spring);transform-origin:50% 0}
  .spot i{margin-bottom:12px}
  .spot i :global(svg.ic){width:2em;height:2em}
  .now{opacity:.45}
  .spot:not(.now):global([data-over]){background:color-mix(in srgb,var(--pop) 26%,var(--raise));scale:1.05}
  .spot:not(.now):global([data-over]) :global(.ribbon){scale:1.18}
</style>
