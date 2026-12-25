<script lang="ts" generics="Name extends string">
  import { tick } from "svelte";

  // The tabs over a panel with the id `<uid>-panel`. The page keeps which one is open.
  let { uid, label, tabs, open, onopen }: { uid: string; label: string; tabs: { name: Name; text: string }[]; open: Name; onopen: (name: Name) => void } = $props();

  // With the focus on a tab, it follows the open one, also when Back or Forward opened it. After App has put the scroll back: the focus would write over it.
  $effect(() => {
    const now = document.getElementById(`${uid}-${open}`);
    if (document.activeElement?.getAttribute("role") === "tab") void tick().then(() => now?.focus({ preventScroll: true }));
  });

  /** Arrows, Home and End move between the tabs and open the one they land on. */
  function onKey(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return; // Alt and an arrow go back and forward
    const last = tabs.length - 1;
    const at = tabs.findIndex((x) => x.name === open);
    const to = ({ ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: last } as Record<string, number>)[e.key];
    if (to === undefined) return;
    e.preventDefault();
    onopen(tabs[(to + last + 1) % (last + 1)].name);
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  {#each tabs as { name, text } (name)}
    <button
      role="tab"
      id="{uid}-{name}"
      aria-selected={open === name}
      aria-controls="{uid}-panel"
      tabindex={open === name ? 0 : -1}
      onclick={() => onopen(name)}
      onkeydown={onKey}>{text}</button>
  {/each}
</div>

<style>
  .tabs{position:relative;anchor-scope:--tab;display:flex;flex-wrap:wrap;gap:2px 4px;margin-bottom:16px;border-bottom:1px solid var(--line)}
  button{border:0;border-bottom:2px solid transparent;background:none;padding:6px 11px;color:var(--dim);border-radius:calc(var(--r)*.5) calc(var(--r)*.5) 0 0}
  button:hover{color:var(--ink)}
  button[aria-selected=true]{color:var(--ink);font-weight:600;anchor-name:--tab}
  /* One line goes from the tab that was open to the one that is. */
  .tabs::after{content:"";position:absolute;position-anchor:--tab;inset:calc(anchor(bottom) - 2px) anchor(right) auto anchor(left);height:2px;border-radius:2px;background:var(--accent);transition:inset .38s var(--spring)}
  @media (max-width:720px){button{padding:6px}}
</style>
