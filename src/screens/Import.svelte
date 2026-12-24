<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../lib/api";
  import { chooseFiles, close, follow, imp, readServer } from "../lib/importing.svelte";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import { IMPORTERS } from "../lib/sources";
  import { fail } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import Report from "./import/Report.svelte";
  import Review from "./import/Review.svelte";

  // The history of the person in other services, out of their files: choose, wait, review, and what came of it.
  // `service`: the one whose steps are open.
  let { service }: { service?: string } = $props();
  const x = t.import;
  const uid = $props.id();
  const POLL_MS = 700;

  let heading = $state<HTMLElement>();
  let sure = $state<Confirm>();
  let address = $state("");
  let key = $state("");

  void follow().catch(fail);
  const looking = $derived(!!imp.state?.looking);
  $effect(() => {
    if (!looking) return;
    const timer = setInterval(() => void follow().catch(fail), POLL_MS);
    return () => clearInterval(timer);
  });

  const view = $derived(imp.report ? "report" : imp.state === undefined ? null : !imp.state ? "start" : looking ? "looking" : "review");
  // The button that led to the next view is gone with the one before.
  let before: string | null = null;
  $effect(() => {
    const [from, to] = [before, view];
    before = to;
    if (from && from !== to) void tick().then(() => document.activeElement === document.body && heading?.focus({ preventScroll: true }));
  });

  async function read(e: SubmitEvent) {
    e.preventDefault();
    await readServer(address, key);
    if (!imp.problem) key = "";
  }
</script>

<PageTitle name={x.title} bind:heading />

{#if view === "start"}
  <p class="lead">{x.lead}</p>
  <div class="acts">
    <button class="btn main" aria-disabled={!!imp.busy} aria-describedby="{uid}-hint" onclick={chooseFiles}><Icon name="plus" />{x.choose}</button>
    <span class="dim" id="{uid}-hint">{x.chooseHint}</span>
  </div>
  <p class="said" class:err={imp.problem} role="status">{imp.busy === "files" ? x.reading : imp.busy === "server" ? x.server.reading : imp.problem}</p>

  <h2>{x.where}</h2>
  <ul class="services">
    {#each IMPORTERS as info (info.id)}
      <li>
        <details open={info.id === service}>
          <summary><b>{info.name}</b><span class="dim">{info.types.map((type) => t.types[type].many).join(", ")}</span></summary>
          <ol>{#each info.file!.steps as step (step)}<li>{step}</li>{/each}</ol>
          {#if info.file!.link}
            <button class="btn" onclick={() => api.openLink(info.file!.link!).catch(fail)}><Icon name="out" />{x.site(info.name)}</button>
          {/if}
          {#if info.file!.server}
            <form onsubmit={read}>
              <label for="{uid}-address">{x.server.address}</label>
              <input id="{uid}-address" class="field" autocomplete="off" spellcheck="false" placeholder={x.server.example} bind:value={address} />
              <label for="{uid}-key">{x.server.key}</label>
              <input id="{uid}-key" class="field" type="password" autocomplete="off" spellcheck="false" aria-describedby="{uid}-kept" bind:value={key} />
              <p class="dim" id="{uid}-kept">{x.server.hint}</p>
              <button class="btn" aria-disabled={!!imp.busy}>{x.server.read}</button>
            </form>
          {/if}
        </details>
      </li>
    {/each}
  </ul>
{:else if view === "report"}
  <Report report={imp.report!} />
{:else if imp.state}
  {@const state = imp.state}
  <p class="lead">{x.found(x.works(state.works), state.services)}</p>
  {#if view === "looking"}
    <section class="panel">
      <p>{x.looking(state.done, state.works)}</p>
      <progress max={state.works} value={state.done} aria-label={x.progress}></progress>
      <p class="dim">{x.lookingHint}</p>
      <div class="acts">
        <button class="btn" onclick={() => api.importStop().catch(fail)}>{x.stop}</button>
        <button class="btn" onclick={() => sure?.show()}>{x.close}</button>
      </div>
    </section>
  {:else}
    <Review {state} oncancel={() => sure?.show()} />
  {/if}
{/if}

<Confirm bind:this={sure} title={x.closeTitle} text={x.closeText} yes={x.close} onyes={() => (sure?.close(), void close().catch(fail))} />

<style>
  .lead{margin:8px 0 20px;max-width:70ch;color:var(--dim)}
  .acts{display:flex;flex-wrap:wrap;gap:8px 14px;align-items:center}
  .said{min-height:1.45em;margin:10px 0 18px}
  .services{list-style:none;margin:0;padding:0;border-top:1px solid var(--line);max-width:820px}
  .services>li{border-bottom:1px solid var(--line)}
  summary{display:flex;flex-wrap:wrap;gap:2px 12px;align-items:baseline;padding:.75em 4px;cursor:pointer;border-radius:calc(var(--r)*.5)}
  summary::before{content:"";flex:none;align-self:center;width:.42em;height:.42em;border:solid var(--dim);border-width:0 .14em .14em 0;transform:rotate(-45deg);transition:transform .14s ease-out}
  details[open]>summary::before{transform:rotate(45deg)}
  summary:hover b{text-decoration:underline;text-underline-offset:.2em}
  ol{margin:0 0 14px;padding-left:2.9em;display:grid;gap:4px;max-width:70ch}
  details>.btn,form{margin:0 0 18px 1.6em}
  form{display:grid;gap:6px;justify-items:start;max-width:30em}
  form .field{width:100%}
  form .field:first-of-type{margin-bottom:6px}
  .panel{display:grid;gap:12px;max-width:820px}
  progress{width:100%;height:.6em;appearance:none;border:0;border-radius:99px;overflow:hidden;background:var(--raise)}
  progress::-webkit-progress-bar{background:var(--raise)}
  progress::-webkit-progress-value{background:var(--accent);transition:width .3s ease-out}
</style>
