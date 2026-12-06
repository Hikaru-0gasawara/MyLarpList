<script lang="ts">
  import { tick } from "svelte";
  import { say } from "../state.svelte";
  import { t } from "../strings";
  import type { Slot } from "../types";

  // A list that can be reordered and turned on and off. The buttons are the way by keyboard; the mouse can drag a row.
  // `keep` says whether a list is allowed to stay as it is: the last row that `keep` needs cannot be turned off.
  // `note` is a short remark beside a row.
  let { slots, name, keep, onchange, note }: { slots: Slot[]; name: (key: string) => string; keep: (slots: Slot[]) => boolean; onchange: (slots: Slot[]) => unknown; note?: (key: string) => string | undefined } = $props();

  const uid = $props.id();
  let list = $state<HTMLElement>();
  let dragging = $state<string | null>(null);
  let over = $state<string | null>(null);

  const without = (i: number) => slots.map((x, j) => (j === i ? { ...x, shown: false } : x));
  const locked = (i: number) => slots[i].shown && !keep(without(i));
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

  function drop(e: DragEvent, to: number) {
    e.preventDefault();
    const from = slots.findIndex((x) => x.key === dragging);
    dragging = over = null;
    if (from >= 0) void move(from, to);
  }
</script>

<ul bind:this={list}>
  {#each slots as slot, i (slot.key)}
    {@const why = locked(i)}
    <li
      class:over={over === slot.key && dragging !== slot.key}
      class:dragging={dragging === slot.key}
      draggable="true"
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
      <label>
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
      </label>
      {#if note?.(slot.key)}<span class="note">{note(slot.key)}</span>{/if}
      {#if why}<span class="note" id="{uid}-{slot.key}">{t.settings.keepOne}</span>{/if}
      <button class="btn" data-move="{slot.key}-up" disabled={i === 0} aria-label={t.collections.moveUp(name(slot.key))} onclick={() => move(i, i - 1, "up")}>{t.collections.moveUpShort}</button>
      <button class="btn" data-move="{slot.key}-down" disabled={i === slots.length - 1} aria-label={t.collections.moveDown(name(slot.key))} onclick={() => move(i, i + 1, "down")}>{t.collections.moveDownShort}</button>
    </li>
  {/each}
</ul>

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:4px;max-width:560px}
  li{display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px;padding:4px 8px;border:1px solid var(--line);border-radius:calc(var(--r)*.7);background:var(--panel);cursor:grab}
  li.over{border-color:var(--accent);background:var(--raise)}
  li.dragging{opacity:.5}
  .grip::before{content:"⠿" / "";color:var(--dim)}
  label{display:flex;gap:8px;align-items:center;flex:1;min-width:150px}
  input{accent-color:var(--accent);width:17px;height:17px;margin:0}
  .note{color:var(--dim);font-size:.86em}
  .btn{padding:3px 10px;cursor:pointer}
</style>
