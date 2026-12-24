<script lang="ts">
  import { untrack } from "svelte";
  import type { HTMLTextareaAttributes } from "svelte/elements";
  import { t } from "../strings";

  // The box of a review: short, and always of the same size. What was written before there was a limit stays whole.
  // `said`: that it is saved, or being saved; `error`: why it is not.
  let { value = $bindable(), said, error, ...rest }: { value: string; said: string; error: string } & Omit<HTMLTextareaAttributes, "value"> = $props();
  const MOST = 500;
  // Read once: over the limit the browser would take a letter away and put none in its place.
  const limit = untrack(() => Math.max(MOST, value.length));
  const uid = $props.id();
</script>

<div class="brief">
  <textarea class="field" maxlength={limit} aria-describedby="{uid}-n {uid}-e" bind:value {...rest}></textarea>
  <p class="foot"><span role="status">{said}</span><span><span class="sr" id="{uid}-n">{t.work.reviewLength(value.length, MOST)}</span><span aria-hidden="true">{value.length}/{MOST}</span></span></p>
  <p class="err" role="alert" id="{uid}-e">{error}</p>
</div>

<style>
  /* Where its row gives it more height, the box takes it. */
  .brief{display:grid;grid-template-rows:minmax(10.5em,1fr);align-content:stretch}
  textarea{display:block;width:100%;height:100%;resize:none;padding:8px 10px;line-height:1.5}
  .foot{display:flex;justify-content:space-between;gap:12px;min-height:1.3em;margin-top:4px;font-size:.86em;color:var(--dim);font-variant-numeric:tabular-nums}
</style>
