<script lang="ts">
  import { t } from "../strings";

  // A question before something that cannot be undone. `show()` opens it; `onyes` closes it when it is done.
  let { title, text, yes, onyes }: { title: string; text: string; yes: string; onyes: () => void } = $props();

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement>();
  export const show = () => dialog?.showModal();
  export const close = () => dialog?.close();
</script>

<dialog bind:this={dialog} aria-labelledby="{uid}-title" aria-describedby="{uid}-text">
  <h2 id="{uid}-title">{title}</h2>
  <p id="{uid}-text">{text}</p>
  <div class="acts">
    <!-- The first one gets the focus. -->
    <button class="btn" onclick={close}>{t.form.cancel}</button>
    <button class="btn danger" onclick={onyes}>{yes}</button>
  </div>
</dialog>

<style>
  dialog{max-width:min(440px,calc(100vw - 40px));padding:22px 24px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade);overflow-wrap:anywhere}
  dialog::backdrop{background:#0009}
  p{color:var(--dim)}
  .acts{display:flex;justify-content:flex-end;gap:8px;margin-top:20px}
  .danger{background:#b3321f;border-color:#b3321f;color:#fff;font-weight:600}
  .danger:hover{background:#9c2a19}
</style>
