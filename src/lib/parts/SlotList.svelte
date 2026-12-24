<script lang="ts">
  import { tick } from "svelte";
  import { flip } from "svelte/animate";
  import { quintOut } from "svelte/easing";
  import Icon from "./Icon.svelte";
  import { say } from "../state.svelte";
  import { t } from "../strings";
  import type { Slot } from "../types";

  // A list that can be reordered and turned on and off. The buttons are the way by keyboard; the mouse can drag a row.
  // `keep` says whether a list is allowed to stay as it is: the last row that `keep` needs cannot be turned off.
  // `note` is a short remark beside a row. Without `keep` the rows only move: there is nothing to turn off.
  let { slots, name, keep, onchange, note }: { slots: Slot[]; name: (key: string) => string; keep?: (slots: Slot[]) => boolean; onchange: (slots: Slot[]) => unknown; note?: (key: string) => string | undefined } = $props();

  const uid = $props.id();
  let list = $state<HTMLElement>();
  let dragging = $state<string | null>(null);
  let over = $state<string | null>(null);
  let byMouse = $state(false); // the rows slide to their new places, unless the keyboard moved them

  const without = (i: number) => slots.map((x, j) => (j === i ? { ...x, shown: false } : x));
  const locked = (i: number) => !!keep && slots[i].shown && !keep(without(i));
  const toggle = (i: number) => onchange(slots.map((x, j) => (j === i ? { ...x, shown: !x.shown } : x)));

  async function move(from: number, to: number, focus?: "up" | "down") {
    if (from === to || to < 0 || to >= slots.length) return;
    const next = [...slots];
    const [one] = next.splice(from, 1);
    next.splice(to, 0, one);
    say(t.settings.moved(name(one.key), to + 1, next.length));
    await onchange(next);
    if (!focus) return;
    await tick(); // the row was moved in the page, which takes the focus away from its button
    const own = list?.querySelector<HTMLButtonElement>(`[data-move="${one.key}-${focus}"]`);
    (own && !own.disabled ? own : list?.querySelector<HTMLButtonElement>(`[data-move="${one.key}-${focus === "up" ? "down" : "up"}"]`))?.focus();
  }

  /** Alt+Up/Down on any control of a row moves the row; the keyboard stays on that control. */
  async function onKey(e: KeyboardEvent, i: number) {
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    byMouse = false;
    const here = e.target as HTMLButtonElement;
    const row = e.currentTarget as HTMLElement;
    await move(i, i + (e.key === "ArrowUp" ? -1 : 1));
    await tick();
    (here.disabled ? row.querySelector<HTMLButtonElement>("[data-move]:not(:disabled)") : here)?.focus(); // a button that reached the end is disabled now
  }

  function drop(e: DragEvent, to: number) {
    e.preventDefault();
    const from = slots.findIndex((x) => x.key === dragging);
    dragging = over = null;
    byMouse = true;
    if (from >= 0) void move(from, to);
  }
</script>

<ul bind:this={list}>
  {#each slots as slot, i (slot.key)}
    {@const why = locked(i)}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -- the key reaches the row from the control inside it -->
    <li
      animate:flip={{ duration: byMouse && !matchMedia("(prefers-reduced-motion: reduce)").matches ? 167 : 0, easing: quintOut }}
      class:over={over === slot.key && dragging !== slot.key}
      class:dragging={dragging === slot.key}
      draggable="true"
      onkeydown={(e) => onKey(e, i)}
      ondragstart={(e) => {
        dragging = slot.key;
        e.dataTransfer?.setData("text/plain", slot.key);
      }}
      ondragover={(e) => {
        if (!dragging) return;
        e.preventDefault();
        over = slot.key;
      }}
      ondrop={(e) => drop(e, i)}
      ondragend={() => (dragging = over = null)}>
      <span class="grip" aria-hidden="true"></span>
      {#if keep}<label>
        <input
          type="checkbox"
          checked={slot.shown}
          disabled={why}
          aria-describedby={why ? `${uid}-${slot.key}` : undefined}
          onclick={(e) => {
            e.preventDefault(); // it changes when Rust has stored it
            if (!why) void toggle(i);
          }} />
        {name(slot.key)}
      </label>{:else}<span class="name">{name(slot.key)}</span>{/if}
      {#if note?.(slot.key)}<span class="note">{note(slot.key)}</span>{/if}
      {#if why}<span class="note" id="{uid}-{slot.key}">{t.settings.keepOne}</span>{/if}
      <button class="mv" data-move="{slot.key}-up" disabled={i === 0} aria-label={t.collections.moveUp(name(slot.key))} title={t.collections.moveUpShort} onclick={(e) => ((byMouse = e.detail > 0), move(i, i - 1, "up"))}><Icon name="up" /></button>
      <button class="mv" data-move="{slot.key}-down" disabled={i === slots.length - 1} aria-label={t.collections.moveDown(name(slot.key))} title={t.collections.moveDownShort} onclick={(e) => ((byMouse = e.detail > 0), move(i, i + 1, "down"))}><Icon name="down" /></button>
    </li>
  {/each}
</ul>

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:4px;max-width:560px}
  li{display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px;padding:4px 8px;border:1px solid var(--line);border-radius:calc(var(--r)*.7);background:var(--panel);cursor:grab}
  li.over{border-color:var(--accent);background:var(--raise)}
  li.dragging{opacity:.5}
  .grip::before{content:"⠿" / "";color:var(--dim)}
  label,.name{display:flex;gap:8px;align-items:center;flex:1;min-width:150px}
  .note{color:var(--dim);font-size:.86em}
  .mv{display:grid;place-items:center;width:28px;height:28px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim);cursor:pointer;opacity:0}
  li:hover .mv,li:focus-within .mv,:global([data-density=compact]) .mv{opacity:1}
  .mv:hover:not(:disabled){background:var(--raise);color:var(--ink)}
  .mv:disabled{cursor:default;color:var(--line)}
</style>
