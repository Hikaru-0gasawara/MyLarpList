<script module lang="ts">
  import type { IconName } from "./Icon.svelte";

  /** Things to check, under one name. `one`: a single one of them at a time, as an order. An item may have an icon, or the dot of its color. */
  export type Group = { name: string; items: { key: string; name: string; icon?: IconName; color?: string }[]; picked: string[]; pick: (key: string) => unknown; one?: boolean };
</script>

<script lang="ts">
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // The filters of a page, in a small window that opens from one button with a funnel. `on`: how many are in use, which the button wears.
  // The page keeps what is checked (`groups`) apart from what it shows until `main`, the button that applies it: Esc and Cancel leave everything as it was.
  // `hint`: what the choice leaves out, said before it is used. `onclear` is not there when nothing is checked.
  let { on = 0, groups, main = t.filter.apply, hint = "", onopen, onclear, onapply }: { on?: number; groups: Group[]; main?: string; hint?: string; onopen: () => unknown; onclear?: () => unknown; onapply: () => unknown } = $props();

  export const focus = () => button?.focus();

  const uid = $props.id();
  let open = $state(false);
  let dialog = $state<HTMLDialogElement>();
  let button = $state<HTMLButtonElement>();

  function show() {
    onopen();
    open = true;
    dialog?.showModal();
  }
  function apply(e: SubmitEvent) {
    e.preventDefault();
    dialog?.close(); // first, so that the focus is back on the button when the page changes
    onapply();
  }
</script>

<button class="btn sq" bind:this={button} aria-label={on ? t.filter.on(on) : t.filter.title} title={t.filter.title} aria-haspopup="dialog" onclick={show}>
  <Icon name="funnel" />{#if on}<i aria-hidden="true">{on}</i>{/if}
</button>

<dialog bind:this={dialog} aria-labelledby="{uid}-head" onclose={() => (open = false)}>
  {#if open}
    <form onsubmit={apply}>
      <h2 id="{uid}-head">{t.filter.title}</h2>
      <div class="groups">
        {#each groups as { name, items, picked, pick, one } (name)}
          <fieldset>
            <legend>{name}</legend>
            <div class="items">
              {#each items as x (x.key)}
                <label>
                  <input type={one ? "radio" : "checkbox"} name="{uid}-{name}" checked={picked.includes(x.key)} onchange={() => pick(x.key)} />
                  {#if x.icon}<Icon name={x.icon} />{:else if "color" in x}<i class="dot" style:background={x.color}></i>{/if}<span>{x.name}</span>
                </label>
              {/each}
            </div>
          </fieldset>
        {/each}
      </div>
      <p class="hint" role="status">{hint}</p>
      <div class="acts">
        <!-- Off only by name: a button that is really off would lose the focus. -->
        <button type="button" class="btn clear" aria-disabled={!onclear} onclick={() => onclear?.()}>{t.filter.clear}</button>
        <button type="button" class="btn" onclick={() => dialog?.close()}>{t.form.cancel}</button>
        <button class="btn main">{main}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  .sq i{position:absolute;top:-6px;right:-6px;display:grid;place-items:center;min-width:1.55em;height:1.55em;padding:0 .35em;border-radius:99px;background:var(--accent);color:var(--on-accent);font:600 .86em/1 var(--num);box-shadow:0 0 0 2px var(--bg)}
  dialog{width:min(47em,calc(100vw - 40px));max-height:calc(100dvh - 40px);padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade)}
  dialog::backdrop{background:#0009}
  /* A window over the page has no button to grow from: it comes in at its own center. */
  dialog[open]{transition:opacity .18s var(--ease-out),transform .18s var(--ease-out)}
  @starting-style{dialog[open]{opacity:0;transform:scale(.97)}}
  /* The name and the buttons stay in sight, and what is between them scrolls. */
  form{display:grid;grid-template-rows:auto minmax(0,1fr) auto auto;max-height:calc(100dvh - 42px)}
  h2{margin:0;padding:20px 24px 12px}
  .groups{display:grid;gap:18px;padding:2px 24px 14px;overflow-y:auto;overscroll-behavior:contain}
  fieldset{min-width:0;margin:0;padding:0;border:0}
  legend{padding:0;margin-bottom:6px;font-weight:600}
  .items{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,10.4em),1fr));gap:2px 6px;margin:0 -8px}
  label{display:flex;align-items:center;gap:8px;min-width:0;min-height:2.15em;padding:3px 8px;border-radius:calc(var(--r)*.5);transition:background .14s}
  label:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}
  label:has(:checked){background:color-mix(in srgb,var(--pop) 16%,transparent)}
  label span{min-width:0;overflow-wrap:anywhere;line-height:1.2}
  label :global(svg.ic){flex:none;width:1.2em;height:1.2em;color:var(--dim)}
  .dot{flex:none;margin:0}
  input{flex:none;width:17px;height:17px;margin:0;accent-color:var(--pop)}
  .hint{margin:0;padding:0 24px 12px;font-size:.93em;color:var(--dim)}
  .hint:empty{padding:0}
  .acts{display:flex;flex-wrap:wrap;justify-content:flex-end;gap:8px;padding:14px 24px;border-top:1px solid var(--line)}
  .clear{margin-right:auto}
</style>
