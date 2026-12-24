<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../strings";
  import Icon, { type IconName } from "./Icon.svelte";

  // The filters of a page behind one square button with a funnel. `on`: how many are in use, which the button wears. With another icon and title, other choices that are not always in sight.
  let { on = 0, icon = "funnel", title = t.filter.title, children }: { on?: number; icon?: IconName; title?: string; children: Snippet } = $props();

  export const focus = () => button?.focus();

  const uid = $props.id();
  let open = $state(false);
  let box = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();

  /** Under the button, by its right edge, never past the left edge of the page, and all of it in sight. */
  function place(panel: HTMLElement) {
    const over = 12 - panel.getBoundingClientRect().left + (panel.closest("main")?.getBoundingClientRect().left ?? 0);
    if (over > 0) panel.style.right = `${-over}px`;
    panel.scrollIntoView?.({ block: "nearest" });
  }

  function keydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !open) return;
    e.stopPropagation();
    open = false;
    button?.focus();
  }
  const outside = (at: EventTarget | null) => at instanceof Node && !box?.contains(at);
</script>

<svelte:window onpointerdown={(e) => open && outside(e.target) && (open = false)} />

<!-- svelte-ignore a11y_no_static_element_interactions -- the key reaches the box from the controls inside it -->
<div class="box" bind:this={box} onkeydown={keydown} onfocusout={(e) => open && outside(e.relatedTarget) && (open = false)}>
  <button class="btn sq" bind:this={button} aria-label={on ? t.filter.on(on) : title} {title} aria-expanded={open} aria-controls="{uid}-filters" onclick={() => (open = !open)}>
    <Icon name={icon} />{#if on}<i aria-hidden="true">{on}</i>{/if}
  </button>
  <!-- It takes the focus of a press between its controls or on a label, which would leave the box and close it before the click. -->
  {#if open}<div class="float" id="{uid}-filters" role="group" aria-label={title} tabindex="-1" {@attach place}>{@render children()}</div>{/if}
</div>

<style>
  .box{position:relative}
  i{position:absolute;top:-6px;right:-6px;display:grid;place-items:center;min-width:1.55em;height:1.55em;padding:0 .35em;border-radius:99px;background:var(--accent);color:var(--on-accent);font:600 .78em/1 var(--num);box-shadow:0 0 0 2px var(--bg)}
  .float{position:absolute;z-index:6;top:calc(100% + 8px);right:0;display:grid;gap:18px;width:min(24em,calc(100vw - 96px));max-height:min(30em,62vh);overflow-y:auto;overscroll-behavior:contain;padding:16px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);box-shadow:var(--shade);transform-origin:100% 0;outline:0;transition:opacity .167s var(--ease-out),transform .167s var(--ease-out)}
  @starting-style{.float{opacity:0;transform:scale(.97)}}
  .float :global(b){display:block;margin:0 0 8px;font-weight:600}
  .float :global(select){width:100%}
  .float :global(.chip i){font-style:normal;font-family:var(--num);opacity:.75;margin-left:3px}
</style>
