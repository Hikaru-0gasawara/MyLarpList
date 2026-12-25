<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import * as api from "./lib/api";
  import { FONTS } from "./lib/fonts";
  import { answer, appear, fold, land, leave, leavePage, lift, pop, still, unfold, when } from "./lib/motion";
  import Icon from "./lib/parts/Icon.svelte";
  import PageTitle from "./lib/parts/PageTitle.svelte";
  import SideMenu from "./lib/parts/SideMenu.svelte";
  import StateByHand from "./lib/parts/StateByHand.svelte";
  import TopBar from "./lib/parts/TopBar.svelte";
  import { derive, resolve } from "./lib/themes";
  import { app, back, cameBack, drafts, fail, forward, keyOf, landing, nearEnd, PAGE, refreshWorks, saveAll, start, type Route } from "./lib/state.svelte";
  import { canCount } from "./lib/calendar";
  import { shortcut } from "./lib/shortcuts";
  import { t } from "./lib/strings";
  import Calendar from "./screens/Calendar.svelte";
  import Canvas from "./screens/Canvas.svelte";
  import Canvases from "./screens/Canvases.svelte";
  import Collection from "./screens/Collection.svelte";
  import Collections from "./screens/Collections.svelte";
  import Discover from "./screens/Discover.svelte";
  import FoundPage from "./screens/FoundPage.svelte";
  import Home from "./screens/Home.svelte";
  import Journal from "./screens/Journal.svelte";
  import Statistics from "./screens/Statistics.svelte";
  import Library from "./screens/Library.svelte";
  import Progress from "./screens/Progress.svelte";
  import Import from "./screens/Import.svelte";
  import NotesPage from "./screens/NotesPage.svelte";
  import Problem from "./screens/Problem.svelte";
  import Search from "./screens/Search.svelte";
  import Settings from "./screens/Settings.svelte";
  import WorkPage from "./screens/WorkPage.svelte";
  import { leaving } from "./screens/work/NoteEditor.svelte";

  const NOTICE_MS = 6000;
  const UNDO_MS = 8000; // a notice with Undo has something to do in it
  const AWAY = { opacity: 0, translate: "0 28px", scale: 0.94 };
  const CLOSE_MS = 2000; // a save that never answers keeps the window open no longer than this
  const light = new MediaQuery("prefers-color-scheme: light");
  const calm = new MediaQuery("prefers-reduced-motion: reduce");
  let main = $state<HTMLElement>();
  let last: Route = app.route;

  start();
  // The check in the background writes after the list was read: what it wrote shows now, not at the next opening.
  api.onChecked(() => {
    app.checks++;
    void refreshWorks();
  });

  let warned = false; // the last close was refused, and the sentence is on screen

  api.onClose(async (event) => {
    const insists = warned; // read now: a second click while this one waits has not seen the sentence yet
    (document.activeElement as HTMLElement | null)?.blur(); // the field in use saves as if the person had left it
    const answer = await Promise.race([saveAll(), new Promise<null>((end) => setTimeout(end, CLOSE_MS, null))]);
    // What is still waiting would be lost in silence: a review, or the photos on their way to a board.
    const refused = answer ?? (drafts.size > 0 || leaving.size > 0 || app.route.screen === "notes" || app.route.screen === "canvas");
    warned = refused;
    if (refused && !insists) {
      if (answer === null) fail(t.notSavedYet);
      event.preventDefault(); // the sentence is on screen now; closing again closes anyway
    }
  });

  $effect(() => {
    app.prefersLight = light.current;
  });

  // One theme melts into the next. Not the first one, which the program opens with.
  let painted = false;
  let repaint: ReturnType<typeof setTimeout> | undefined;
  // The colors of the theme go on the root, over the two palettes of app.css. The base picks color-scheme and the shadow.
  const VARS = { "--bg": "background", "--panel": "panel", "--ink": "text", "--accent": "accent", "--side": "sidebar", "--raise": "raised", "--line": "border", "--dim": "textMuted", "--on-accent": "textOnAccent", "--pop": "pop", "--on-pop": "textOnPop" } as const;
  $effect(() => {
    if (!app.ready) return;
    const { base, palette } = app.preview ? { base: app.preview.base, palette: derive(app.preview) } : resolve(app.settings, app.prefersLight);
    const root = document.documentElement;
    root.dataset.theme = base;
    if (repaint) clearTimeout(repaint);
    if (painted) root.dataset.repaint = "";
    repaint = setTimeout(() => delete root.dataset.repaint, 400);
    painted = true;
    for (const [property, key] of Object.entries(VARS)) root.style.setProperty(property, palette[key]);
  });

  // Whether anything moves, for app.css and lib/motion.ts.
  $effect.pre(() => {
    if (!app.ready || app.problem) return;
    const { motion } = app.settings;
    document.documentElement.dataset.motion = motion === "windows" ? (calm.current ? "off" : "on") : motion;
  });
  $effect(answer);
  $effect(appear);
  /** The page goes along with the menu, which comes from its side and goes back to it. */
  const beside = (el: HTMLElement, hidden: unknown) => {
    const wide = (innerWidth > 900 ? 216 : 56) * (app.settings.menu_side === "right" ? 0 : 1);
    el.animate({ translate: [`${hidden ? wide : -wide}px 0`, "0 0"] }, { duration: 340, easing: "cubic-bezier(.23,1,.32,1)" });
  };

  // The look the person chose: set on the root, where the colors of the theme are.
  $effect(() => {
    if (!app.ready || app.problem) return;
    const { font, text_size, density, corners, cover_size } = app.settings;
    const root = document.documentElement;
    root.dataset.density = density;
    root.style.setProperty("--fs", `${text_size}px`);
    root.style.setProperty("--r", `${corners}px`);
    root.style.setProperty("--cover", `${cover_size}px`);
    root.style.setProperty("--font", FONTS[font].font);
    root.style.setProperty("--num", FONTS[font].num);
  });

  const coverOf = (x?: Element | null) => x?.querySelector(".art,.cv") ?? x?.closest("tr,li,article")?.querySelector(".art,.cv,.thumb");
  const ofPage = () => main?.querySelector("[data-cover]"); // the one at the top of the page of a work
  // Before the page goes: its cover goes along, the one that was pressed or the one of the page.
  $effect.pre(() => {
    const { route } = app;
    if (route === last || !main || still()) return;
    leavePage(main, app.way === "back");
    const pressed = document.activeElement?.closest("[data-work],[data-found]");
    lift((route.screen === "work" || route.screen === "found") && pressed ? coverOf(pressed) : last.screen === "work" || last.screen === "found" ? ofPage() : null);
  });

  // After each navigation, and after each change in the text of the search, put scroll and focus where they belong.
  $effect(() => {
    const { route } = app;
    app.search.text;
    if (!main) return;
    main.scrollTop = app.scroll;
    if (route === last) return;
    // The page of a work has the ones linked to it, also when the person goes on from one to the other: only Back returns to what was used.
    const from = last.screen === "work" ? (route.screen !== "work" || cameBack(last) ? `[data-work="${last.id}"]` : "") : last.screen === "found" ? `[data-found=${JSON.stringify(keyOf(last.found))}]` : last.screen === "library" && last.folder ? `[data-folder="${last.folder}"]` : last.screen === "notes" ? "[data-notes]" : last.screen === "canvas" && last.id ? `[data-canvas="${last.id}"]` : last.screen === "settings" && last.source ? `[data-source="${last.source}"]` : "";
    const opened = used(from);
    last = route;
    kept = route.screen === "work" || route.screen === "canvas" ? { from, to: app.scroll } : null;
    if (route.screen !== "work") land(ofPage() ?? coverOf(opened));
    // When the control that was used went away with its screen, the keyboard would start over from the top.
    if (document.activeElement !== document.body && document.activeElement !== main) return;
    (opened ?? landing())?.focus({ preventScroll: true });
    // Its row starts at its left end again: the cover comes into view in it, and the page keeps the scroll it had.
    opened?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    main.scrollTop = app.scroll;
  });

  /** What was used on the page. The Home has a work in progress in two rows, and a Canvas may have it twice: the one in view. */
  function used(from: string) {
    const all = from ? [...main!.querySelectorAll<HTMLElement>(from)] : [];
    const { top, bottom, left, right } = main!.getBoundingClientRect();
    return all.map((x) => ({ x, at: x.getBoundingClientRect() })).find(({ at }) => at.bottom > top && at.top < bottom && (app.route.screen !== "canvas" || (at.right > left && at.left < right)))?.x ?? all[0];
  }

  /** The page of a work reads it first, and so do a Canvas and the list of them: only then is there what was used on it, and the height to scroll to. */
  let kept: { from: string; to: number } | null = null;
  function onread() {
    land(ofPage());
    if (!kept || !main) return;
    const { from, to } = kept;
    kept = null;
    const { activeElement } = document;
    if (from && (activeElement === document.body || activeElement === main || activeElement === landing())) used(from)?.focus({ preventScroll: true });
    main.scrollTop = to;
  }

  // A notice waits while the pointer is over it or the focus is in it, and gets its whole time again once left.
  // The pointer holds the notice it names, so that a new one under a still pointer is not held by mistake.
  // The focus holds whatever notice is there: one that replaces it keeps the button that has the focus.
  let hovered = $state.raw<typeof app.toast>(null);
  let focusIn = $state(false);
  let notices = $state<HTMLElement>();
  $effect(() => {
    const toast = app.toast;
    if (toast?.kind !== "notice" || toast === hovered || focusIn) return;
    const timer = setTimeout(() => (app.toast = null), toast.undo ? UNDO_MS : NOTICE_MS);
    return () => clearTimeout(timer);
  });

  // A notice that goes away with the focus in it would leave the focus nowhere.
  // Not after Undo: what it runs puts the focus where it belongs, and a stop on the way would be heard too.
  let hadFocus = false;
  let undoing = false;
  $effect.pre(() => {
    void app.toast;
    hadFocus = !!notices?.contains(document.activeElement);
  });
  $effect(() => {
    void app.toast;
    if (!hadFocus) return;
    hadFocus = false;
    if (notices?.contains(document.activeElement)) return;
    focusIn = false;
    if (!undoing) landing()?.focus({ preventScroll: true });
  });

  async function undo() {
    const run = app.toast?.undo;
    undoing = true;
    app.toast = null;
    try {
      await run?.();
    } finally {
      undoing = false;
    }
    if (document.activeElement === document.body || document.activeElement === main) landing()?.focus({ preventScroll: true });
  }

  // The next page of a long list comes while there is still a screen of it left to see, by scroll or by Tab.
  // Focus too: a card already in view gets it without any scroll, and Tab from the last one would leave the list.
  function onScroll(main: HTMLElement) {
    app.scroll = main.scrollTop;
    const cut = main.querySelectorAll("[data-work]").length >= app.limit; // more: the works a search added also show in its Source rows
    const near = nearEnd(main);
    if (cut && near) app.limit += PAGE;
    if (near) app.more?.();
  }

  /** Back and Forward by Alt and an arrow, by the side buttons of a mouse, or by the keys that some mice send for them. */
  function walk(e: Event, move?: () => void) {
    if (!move) return;
    e.preventDefault(); // WebView2 has a history of its own
    const dialog = document.querySelector<HTMLDialogElement>("dialog[open]");
    if (!dialog) move();
    else if (move === back) dialog.close(); // a window over the page is not a place: Back only takes it away, and Forward would lose what was typed in it
  }
  const onWalkKey = (e: KeyboardEvent) => walk(e, { BrowserBack: back, BrowserForward: forward, ...(e.altKey && !e.ctrlKey && !e.shiftKey && { ArrowLeft: back, ArrowRight: forward }) }[e.key]);
  // The open list of a select keeps its keys: the arrows walk its options, and Esc closes it and nothing around it.
  const inList = (e: KeyboardEvent) => e.target instanceof HTMLOptionElement && !e.altKey && !e.ctrlKey && e.stopPropagation();
  // Ctrl+Z is of what was done last: of the notice, or of the text typed after it. A Canvas undoes what was done in it.
  let typed = false;
  $effect(() => {
    void app.toast;
    typed = false;
  });
  const undoes = (e: KeyboardEvent) => e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "z" && !!app.toast?.undo && !(typed && (e.target as Element).closest("input:not([type=checkbox],[type=radio],[type=range],[type=color]),textarea,[contenteditable]"));
  function onKey(e: KeyboardEvent) {
    onWalkKey(e);
    if (e.defaultPrevented || !app.ready || app.problem) return;
    const run = undoes(e) ? undo : shortcut(e);
    if (!run) return;
    e.preventDefault();
    if (!e.repeat && !document.querySelector("dialog[open],[role=menu],[role=dialog]")) void run(); // what is open over the page keeps it as it is
  }
  // On the release, as a browser does: the press takes the focus out of a field, which saves what was typed in it.
  const onMouse = (e: MouseEvent) => walk(e, { 3: back, 4: forward }[e.button]);
</script>

<!-- A file dropped anywhere else would open in the window, in place of the program. -->
<!-- What is typed or drawn after the warning is not what it was about: the next close warns again. The title bar is of Windows, so a second click on its X is not heard here. -->
<svelte:document onkeydowncapture={inList} oninput={() => (warned = false)} onpointerdown={() => (warned = false)} ondragover={(e) => e.dataTransfer?.types.includes("Files") && e.preventDefault()} ondrop={(e) => e.dataTransfer?.types.includes("Files") && e.preventDefault()} />
<svelte:window oninput={() => (typed = true)} onkeydown={onKey} onmouseup={onMouse} />

{#snippet dismiss(action: () => void)}
  <button class="x" aria-label={t.dismiss} title={t.dismiss} onclick={action}><Icon name="close" /></button>
{/snippet}

{#if !app.ready}
  <!-- Nothing: an empty list must not flash before the real one. -->
{:else if app.problem}
  <Problem text={app.problem} />
{:else}
  <!-- Before the rest: after it, even one pixel makes the whole window scroll. -->
  <p class="sr" role="status">{app.said}</p>
  <div class="app" data-side={app.settings.menu_side}>
    {#if !app.settings.menu_hidden}<SideMenu />{/if}
    <div class="col" {@attach when(app.settings.menu_hidden, beside)}>
      <TopBar />
      {#if app.backupProblem}
        <div class="banner" role="status" in:unfold out:fold>
          <Icon name="warning" />
          <p><b>{t.backupProblem}</b> {app.backupProblem}</p>
          {@render dismiss(() => ((app.backupProblem = null), landing()?.focus({ preventScroll: true })))}
        </div>
      {/if}
      <main tabindex="-1" data-way={app.way} class:whole={app.route.screen === "canvas" && app.route.id} bind:this={main} onscroll={(e) => onScroll(e.currentTarget)} onfocusin={(e) => onScroll(e.currentTarget)}>
        {#if app.route.screen === "work"}
          {#key app.route.id}<WorkPage id={app.route.id} {onread} />{/key}
        {:else if app.route.screen === "found"}
          {#key app.route.found}<FoundPage found={app.route.found} />{/key}
        {:else if app.route.screen === "notes"}
          <div class="wide">{#key app.route.id}<NotesPage id={app.route.id} />{/key}</div>
        {:else if app.route.screen === "canvas" && app.route.id}
          {#key app.route.id}<Canvas id={app.route.id} {onread} />{/key}
        {:else if app.route.screen === "collection"}
          <div class="wrap">{#key app.route.id}<Collection id={app.route.id} />{/key}</div>
        {:else}
          <div class="wrap">
            {#if app.route.screen === "home"}
              <Home />
            {:else if app.route.screen === "discover"}
              <Discover type={app.route.type} view={app.route.view} />
            {:else if app.route.screen === "library"}
              <Library />
            {:else if app.route.screen === "progress"}
              <Progress />
            {:else if app.route.screen === "canvas"}
              <Canvases {onread} />
            {:else if app.route.screen === "calendar"}
              {#if canCount()}<Calendar />{:else}<PageTitle name={t.pages.calendar} /><p class="dim">{t.calendar.old}</p>{/if}
            {:else if app.route.screen === "statistics"}
              <Statistics />
            {:else if app.route.screen === "journal"}
              {#key app.route.day}<Journal day={app.route.day} />{/key}
            {:else if app.route.screen === "collections"}
              <Collections />
            {:else if app.route.screen === "search"}
              <Search />
            {:else if app.route.screen === "import"}
              <Import service={app.route.service} />
            {:else if app.route.screen === "settings"}
              <Settings />
            {/if}
          </div>
        {/if}
      </main>
    </div>
  </div>
  <StateByHand />
  <!-- The regions are always there: a screen reader only announces what changes inside one it already knows. -->
  <div class="toasts">
    <!-- Another window taking the focus leaves it here: the notice still waits. -->
    <div
      role="status"
      bind:this={notices}
      onpointerenter={() => (hovered = app.toast)}
      onpointerleave={() => (hovered = null)}
      onfocusin={() => (focusIn = true)}
      onfocusout={(e) => {
        if (e.relatedTarget || document.hasFocus()) focusIn = false;
      }}>
      {#if app.toast?.kind === "notice"}
        <div class="toast" out:leave={AWAY} {@attach when(app.toast, pop)}>
          <p>{app.toast.text}{#if app.toast.undo}<span class="sr">{` ${t.undoAt}`}</span>{/if}</p>
          {#if app.toast.undo}<button class="btn" title={t.withKey(t.undo, "Ctrl+Z")} onclick={undo}>{t.undo}</button>{/if}
        </div>
      {/if}
    </div>
    <div role="alert">
      {#if app.toast?.kind === "error"}
        <div class="toast" out:leave={AWAY} {@attach when(app.toast, pop)}>
          <Icon name="warning" />
          <p>{app.toast.text}</p>
          {@render dismiss(() => (app.toast = null))}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .app{display:flex;height:100%;overflow:clip}
  .col{flex:1;display:flex;flex-direction:column;min-width:0;min-height:0}
  main{position:relative;flex:1;min-height:0;overflow:auto;scrollbar-gutter:stable;padding:26px 30px 70px;outline:0;scroll-padding-bottom:7em} /* what gets the focus stays above the notices */
  .whole{padding:0!important;overflow:hidden;scrollbar-gutter:auto}
  .banner,.toast{display:flex;align-items:center;gap:12px;overflow-wrap:anywhere}
  .banner p,.toast p{flex:1;min-width:0}
  .banner{padding:9px 20px 9px 30px;border-bottom:1px solid var(--line);background:color-mix(in srgb,var(--accent) 12%,var(--bg))}
  .banner>:global(.ic){color:var(--accent)}
  .x{display:grid;border:0;background:none;padding:6px;border-radius:calc(var(--r)*.6);color:var(--dim)}
  .x:hover{background:var(--raise);color:var(--ink)}
  .toasts{position:fixed;inset:auto 14px 20px;display:grid;justify-items:center;pointer-events:none;z-index:9}
  .toast{pointer-events:auto;max-width:560px;min-height:44px;padding:8px 10px 8px 16px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);box-shadow:var(--shade);animation:toast .5s var(--spring)}
  /* It comes in from below, and goes back there. One that takes the place of another is the same box, which beats. */
  @keyframes toast{from{opacity:0;translate:0 40px;scale:.9}}
  [role=status] .toast:not(:has(.btn)){padding-right:16px}
  [role=alert] .toast{border-color:#d8412f}
  [role=alert] .toast>:global(.ic){color:#e5604f}
  @media (max-width:900px){
    main{padding:16px 14px 50px}
    .banner{padding:8px 8px 8px 14px}
  }
</style>
