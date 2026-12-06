<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../strings";

  // A question before something that cannot be undone. `show()` opens it; `onyes` closes it when it is done.
  // `children` go between the text and the buttons (a field to type in); `yesOff` keeps the answer yes from working.
  let { title, text, yes, onyes, yesOff = false, oncancel, children }: { title: string; text: string; yes: string; onyes: () => void; yesOff?: boolean; oncancel?: () => void; children?: Snippet } = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement>();
  export const show = () => dialog?.showModal();
  export const close = () => dialog?.close();
</script>

<dialog bind:this={dialog} aria-labelledby="{uid}-title" aria-describedby="{uid}-text">
  <h2 id="{uid}-title">{title}</h2>
  <p id="{uid}-text">{text}</p>
  {@render children?.()}
  <div class="acts">
    <!-- The first one gets the focus. -->
    <button class="btn" onclick={() => (close(), oncancel?.())}>{t.form.cancel}</button>
    <button class="btn danger" disabled={yesOff} onclick={onyes}>{yes}</button>
  </div>
</dialog>

<style>
  dialog{max-width:min(440px,calc(100vw - 40px));padding:22px 24px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade);overflow-wrap:anywhere}
  dialog::backdrop{background:#0009}
  p{color:var(--dim)}
  .acts{display:flex;justify-content:flex-end;gap:8px;margin-top:20px}
  .danger{background:#b3321f;border-color:#b3321f;color:#fff;font-weight:600}
  .danger:hover:not(:disabled){background:#9c2a19}
</style>
