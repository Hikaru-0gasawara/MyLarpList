<script lang="ts">
  import { onMount } from "svelte";
  import { STATUSES, statusName } from "../library";
  import { leave as fade } from "../motion";
  import type { MediaType, Status } from "../types";
  import Icon from "./Icon.svelte";
  import StateMark from "./StateMark.svelte";

  // The four statuses as a menu (WAI-ARIA, with radio items), next to the button that opened it, which has the focus.
  // `at`: the ribbon that opened it, on a cover. Then only the ribbons of the other statuses hang in it, side by side.
  // It opens on the checked status, or on Planned. Escape, Tab, a pick and a click on nothing give the focus back to that button; a click on another control only closes it.
  let { label, header, type, current, at: ribbon, onpick, onclose }: { label: string; header: string; type: MediaType; current: Status | null; at?: DOMRect; onpick: (s: Status) => void; onclose: () => void } = $props();

  const opener = document.activeElement as HTMLElement | null;
  let menu: HTMLDivElement;
  let at = $state({ left: 0, top: 0, from: "" });
  const items = () => [...menu.querySelectorAll<HTMLElement>("button")];

  const back = () => {
    opener?.focus({ preventScroll: true });
    onclose();
  };

  onMount(() => {
    // Fixed to the window, so that a row that scrolls sideways does not cut it; over the button when there is no room under it.
    const b = ribbon ?? opener?.getBoundingClientRect() ?? new DOMRect();
    const { offsetWidth: w, offsetHeight: h } = menu;
    const left = Math.max(8, Math.min(b.left, innerWidth - w - 8));
    const under = b.bottom + 6 + h <= innerHeight;
    at = { left, top: under ? b.bottom + 6 : Math.max(8, b.top - 6 - h), from: `${Math.max(0, b.left - left)}px ${under ? "0" : "100%"}` };
    items()[ribbon ? 0 : STATUSES.indexOf(current ?? "planned")].focus({ preventScroll: true });
    // Placed once: a scroll would carry its button away from it.
    document.addEventListener("scroll", back, true);
    return () => document.removeEventListener("scroll", back, true);
  });

  function keydown(e: KeyboardEvent) {
    const all = items();
    const i = all.indexOf(e.target as HTMLElement);
    const [after, before] = [(i + 1) % all.length, (i + all.length - 1) % all.length];
    const to = ({ ArrowDown: after, ArrowUp: before, ...(ribbon && { ArrowRight: after, ArrowLeft: before }), Home: 0, End: all.length - 1 } as Record<string, number>)[e.key];
    if (to !== undefined) all[to].focus();
    else if (e.key === "Escape" || e.key === "Tab") back();
    else return;
    e.preventDefault();
  }

  function pick(s: Status) {
    opener?.focus({ preventScroll: true });
    onpick(s);
  }

  // A click on the button that opened it is left to the button, which closes it.
  function leave(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (!to) back(); // another window, or a click on nothing: the focus waits on the button
    else if (!menu.contains(to) && to !== opener) onclose();
  }
</script>

<div class="menu" class:hang={ribbon} role="menu" aria-orientation={ribbon && "horizontal"} aria-label={label} tabindex="-1" bind:this={menu} style:left="{at.left}px" style:top="{at.top}px" style:transform-origin={at.from} onkeydown={keydown} onfocusout={leave} out:fade>
  {#if ribbon}
    {#each STATUSES.filter((s) => s !== current) as s (s)}
      <button role="menuitem" tabindex="-1" onclick={() => pick(s)}><StateMark status={s} {type} ribbon />{statusName(s, type)}</button>
    {/each}
  {:else}
    <p aria-hidden="true">{header}</p>
    {#each STATUSES as s (s)}
      <button role="menuitemradio" aria-checked={s === current} tabindex="-1" onclick={() => pick(s)}><Icon name="check" />{statusName(s, type)}</button>
    {/each}
  {/if}
</div>

<style>
  .menu{position:fixed;z-index:10;min-width:13em;display:grid;gap:2px;padding:5px;background:var(--panel);border:1px solid var(--line);border-radius:calc(var(--r)*.8);box-shadow:var(--shade);animation:arrive .34s var(--spring)} /* it grows from its button, and goes back to it */
  p{font-size:.86em;color:var(--dim);padding:5px 9px 3px}
  button{display:flex;align-items:center;gap:9px;border:0;background:none;text-align:left;padding:7px 9px;border-radius:calc(var(--r)*.55)}
  button:hover{background:var(--raise)}
  button:focus-visible{outline-offset:-2px}
  button :global(svg.ic){width:1.15em;height:1.15em;visibility:hidden}
  [aria-checked=true] :global(svg.ic),.hang :global(svg.ic){visibility:visible}
  /* The ribbons hang from its top edge, and come down one after the other. */
  .hang{grid-auto-flow:column;grid-auto-columns:minmax(6.2em,auto);min-width:0;padding-top:0;overflow:clip}
  .hang button{position:relative;justify-content:center;align-items:flex-end;height:6em;padding-bottom:9px;font-weight:600;border-start-start-radius:0;border-start-end-radius:0}
  .hang :global(.ribbon){right:auto;left:50%;translate:-50% 0;transition:scale .3s var(--spring);transform-origin:50% 0;animation:hang .46s var(--spring) backwards}
  .hang button:nth-child(2) :global(.ribbon){animation-delay:55ms}
  .hang button:nth-child(3) :global(.ribbon){animation-delay:110ms}
  .hang button:is(:hover,:focus-visible) :global(.ribbon){scale:1.16}
  @keyframes hang{from{translate:-50% -110%}}
</style>
