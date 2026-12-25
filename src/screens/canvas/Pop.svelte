<script lang="ts">
  import { onMount, type Snippet } from "svelte";

  // A small window under the button that opened it, which has the focus. Escape and a click on nothing give the focus back to that button; a click on another control only closes it.
  let { label, onclose, children }: { label: string; onclose: () => void; children: Snippet } = $props();

  const opener = document.activeElement as HTMLElement | null;
  let box: HTMLElement;
  let at = $state({ left: 8, top: 8, from: "", tall: 400 });

  const back = () => {
    opener?.focus({ preventScroll: true });
    onclose();
  };

  onMount(() => {
    const b = opener?.getBoundingClientRect() ?? new DOMRect();
    const left = Math.max(8, Math.min(b.left, innerWidth - box.offsetWidth - 8));
    at = { left, top: b.bottom + 6, from: `${Math.max(0, b.left - left)}px 0`, tall: innerHeight - b.bottom - 20 };
    (box.querySelector<HTMLElement>("input,button") ?? box).focus({ preventScroll: true });
  });

  function leave(e: FocusEvent) {
    const to = e.relatedTarget as Node | null;
    if (!to) return void (document.hasFocus() && back()); // another window took it: this one still has it when the person comes back
    if (!box.contains(to) && to !== opener) onclose(); // a click on the opener is left to it, which closes this
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    back();
  }
</script>

<div class="pop" role="dialog" aria-label={label} tabindex="-1" bind:this={box} style:left="{at.left}px" style:top="{at.top}px" style:max-height="{at.tall}px" style:transform-origin={at.from} onkeydown={onKey} onfocusout={leave}>
  {@render children()}
</div>

<style>
  .pop{position:fixed;z-index:10;display:flex;flex-direction:column;max-width:calc(100vw - 16px);padding:8px;background:var(--panel);border:1px solid var(--line);border-radius:calc(var(--r)*.8);box-shadow:var(--shade);outline:0;transition:opacity .167s var(--ease-out),transform .167s var(--ease-out)}
  /* It grows from its button, but what the keyboard opens is there at once. */
  @starting-style{.pop{opacity:0;transform:scale(.97)}}
  :global(body:has(:focus-visible:not(input))) .pop{transition:none}
</style>
