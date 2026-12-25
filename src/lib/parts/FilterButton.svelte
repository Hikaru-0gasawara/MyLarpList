<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  // Choices that are not always in sight, in a panel that grows from one square button. The filters of a page are in FilterDialog.
  // `text`: a word on the button, for what its icon does not say alone. `on`: how many of the choices are in use, which the button wears.
  // `face`: what the button shows in place of the icon and the word.
  let { icon, title, text, on = 0, face, children }: { icon?: IconName; title: string; text?: string; on?: number; face?: Snippet; children: Snippet } = $props();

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

  /** The focus goes back to the button, also for what a command of the panel opens next: a window gives it back there. */
  export function close() {
    open = false;
    button?.focus();
  }
  function keydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !open) return;
    e.stopPropagation();
    close();
  }
  const outside = (at: EventTarget | null) => at instanceof Node && !box?.contains(at);
</script>

<svelte:window onpointerdown={(e) => open && outside(e.target) && (open = false)} />

<!-- svelte-ignore a11y_no_static_element_interactions -- the key reaches the box from the controls inside it -->
<div class="box" bind:this={box} onkeydown={keydown} onfocusout={(e) => open && outside(e.relatedTarget) && (open = false)}>
  <button class="btn" class:sq={!text && !face} bind:this={button} aria-label={title} title={text || face ? undefined : title} aria-expanded={open} aria-controls="{uid}-filters" onclick={() => (open = !open)}>
    {#if face}{@render face()}{:else if icon}<Icon name={icon} />{text}{/if}{#if on}<i class="count" aria-hidden="true">{on}</i>{/if}
  </button>
  <!-- It takes the focus of a press between its controls or on a label, which would leave the box and close it before the click. -->
  {#if open}<div class="float" id="{uid}-filters" role="group" aria-label={title} tabindex="-1" {@attach place}>{@render children()}</div>{/if}
</div>

<style>
  .box{position:relative}
  .btn{position:relative}
  .float{position:absolute;z-index:6;top:calc(100% + 8px);right:0;display:grid;gap:18px;width:min(24em,calc(100vw - 96px));max-height:min(30em,62vh);overflow-y:auto;overscroll-behavior:contain;padding:16px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);box-shadow:var(--shade);transform-origin:100% 0;outline:0;transition:opacity .167s var(--ease-out),transform .167s var(--ease-out)}
  @starting-style{.float{opacity:0;transform:scale(.97)}}
  .box:has(>.btn:focus-visible) .float{transition:none} /* what the keyboard opens is there at once */
  .float :global(b){display:block;margin:0 0 8px;font-weight:600}
</style>
