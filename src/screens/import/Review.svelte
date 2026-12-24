<script lang="ts">
  import { tick } from "svelte";
  import { formatDay } from "../../lib/dates";
  import { GROUPS, groupOf, imp, lookAgain, matchOf, pick, pickAll, write, type Group } from "../../lib/importing.svelte";
  import { fold, onTypes, TYPES } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import Tabs from "../../lib/parts/Tabs.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { sourceName } from "../../lib/sources";
  import { app, fail, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { ImportLine, ImportMatch, ImportPick, ImportState, Status } from "../../lib/types";
  import LeftList from "./LeftList.svelte";

  // What the search found, for the person to check before anything is written.
  let { state: told, oncancel }: { state: ImportState; oncancel: () => void } = $props();
  const x = t.import;
  const uid = $props.id();
  /** How many lines a group draws at first, and how many more each time. */
  const SOME = 50;
  const UNSAID: Status[] = ["planned", "in_progress", "finished"];

  let find = $state("");
  let limit = $state(SOME);
  let list = $state<HTMLElement>();

  const all = $derived(imp.lines.map((line, i) => ({ line, i, group: groupOf(line) })));
  const counts = $derived(Object.fromEntries(GROUPS.map((group) => [group, all.filter((x) => x.group === group).length])) as Record<Group, number>);
  const matching = $derived.by(() => {
    const text = fold(find.trim());
    return all.filter((x) => x.group === imp.group && (!text || fold(x.line.title).includes(text)));
  });
  const shown = $derived(matching.slice(0, limit));
  const pending = $derived(imp.lines.filter((line) => !line.looked).length);
  const exact = $derived(matching.filter(({ line }) => line.found.some((m) => m.exact)).length);
  /** For all that match the text typed, also the ones not drawn yet. */
  const every = (to: (line: ImportLine) => ImportPick | null) => pickAll(matching.map(({ i }) => i), to);

  const works = $derived(new Map(app.works.map((w) => [w.id, w])));
  const chosen = $derived(all.filter(({ i }) => imp.picks[i] !== "out"));
  const mine = $derived(chosen.map(({ line, i }) => ({ line, work: works.get(matchOf(line, imp.picks[i])?.work_id ?? -1) })).filter((x) => x.work));
  const fresh = $derived(chosen.length - mine.length);
  /** The ones that are only a plan in the list, and more than that in the file. */
  const plans = $derived(mine.filter(({ line, work }) => work!.status === "planned" && line.status && line.status !== "planned").length);
  const unsaid = $derived(chosen.filter(({ line, i }) => !line.status && (matchOf(line, imp.picks[i])?.work_id ?? null) === null).length);
  const typesOff = $derived(TYPES.filter((type) => !onTypes(app.settings).includes(type) && chosen.some(({ line, i }) => (matchOf(line, imp.picks[i])?.found.media_type ?? line.media_type) === type)));

  const about = (o: { year: number | null; creator: string }) => [o.year, o.creator].filter(Boolean).join(" · ");
  /** What the file says of it, as it will enter. */
  const past = (line: ImportLine) => [t.types[line.media_type].one, line.status && t.status[line.status], line.times > 1 && x.times(line.times), line.last && x.last(formatDay(line.last, app.settings))].filter(Boolean).join(" · ");

  async function more() {
    const first = limit;
    limit += SOME;
    await tick(); // the button may be gone by now
    (list?.children[first] as HTMLElement | undefined)?.focus(); // its box may be disabled
  }

  function open(group: Group) {
    [imp.group, limit, find] = [group, SOME, ""];
  }
</script>

{#snippet picture(m: ImportMatch | undefined, line: ImportLine)}
  {@const work = m && works.get(m.work_id ?? -1)}
  <span class="pic">
    {#if work}
      <Cover {work} thumb />
    {:else if m?.found.thumb}
      <Thumb source={m.found.source} url={m.found.thumb} cover><Cover work={m.found} thumb /></Thumb>
    {:else}
      <Cover work={m?.found ?? line} thumb />
    {/if}
  </span>
{/snippet}

{#if told.problem || pending}
  <div class="lack">
    <p>{told.problem} {pending ? x.pending(x.works(pending)) : ""}</p>
    <button class="btn" aria-disabled={!!imp.busy} onclick={() => lookAgain().catch(fail)}><Icon name="search" />{x.again}</button>
  </div>
{/if}

<Tabs {uid} label={x.groupsLabel} tabs={GROUPS.map((name) => ({ name, text: `${x.groups[name]} ${counts[name].toLocaleString("en-US")}` }))} open={imp.group} onopen={open} />
<div role="tabpanel" id="{uid}-panel" aria-labelledby="{uid}-{imp.group}">
  <p class="dim about">{x.about[imp.group]}</p>
  {#if counts[imp.group]}
    <div class="tools">
      {#if imp.group === "sure"}
        <button class="btn" onclick={() => every(() => ({ one: 0 }))}>{x.all}</button>
      {:else if imp.group === "doubt" && exact}
        <button class="btn" onclick={() => every((line) => (line.found.some((m) => m.exact) ? { one: line.found.findIndex((m) => m.exact) } : null))}>{x.exact(exact)}</button>
      {:else if imp.group === "none" && matching.some(({ line }) => line.named)}
        <button class="btn" onclick={() => every((line) => (line.named ? "hand" : null))}>{x.allHand}</button>
      {/if}
      <button class="btn" onclick={() => every(() => "out")}>{x.out}</button>
      {#if counts[imp.group] > 10}
        <input class="field" type="search" aria-label={x.find} placeholder={x.find} autocomplete="off" spellcheck="false" bind:value={find} oninput={() => (limit = SOME)} />
      {/if}
    </div>
    {#if !shown.length}<p class="dim">{x.noTitle}</p>{/if}
    <ul class="lines" bind:this={list}>
      {#each shown as { line, i, group } (i)}
        {@const now = matchOf(line, imp.picks[i])}
        {@const best = group === "sure" ? line.found[0] : undefined}
        <li tabindex="-1" class:off={group === "sure" && imp.picks[i] === "out"}>
          {@render picture(best ?? now, line)}
          <div class="what">
            <b>{line.title}</b>
            {#if about(line)}<span class="dim">{about(line)}</span>{/if}
            {#if best && fold(best.found.title) !== fold(line.title)}<span class="dim">{x.as(best.found.title)}</span>{/if}
            <span class="past">{past(line)}{#if line.score !== null}<Plate score={line.score} settings={app.settings} />{/if}</span>
          </div>
          {#if best}
            <span class="state">{best.work_id === null ? x.isNew : x.inList}</span>
            <label class="pickone"><input type="checkbox" checked={imp.picks[i] !== "out"} aria-label="{x.include}: {line.title}" onchange={(e) => pick(i, e.currentTarget.checked ? { one: 0 } : "out")} />{x.include}</label>
          {:else if group === "none"}
            {#if !line.named || !line.looked}<span class="state" id="{uid}-{i}-state">{line.named ? x.notLooked : x.noName}</span>{/if}
            <label class="pickone" class:cant={!line.named}><input type="checkbox" disabled={!line.named} aria-describedby={line.named ? undefined : `${uid}-${i}-state`} checked={imp.picks[i] === "hand"} aria-label="{x.hand}: {line.title}" onchange={(e) => pick(i, e.currentTarget.checked ? "hand" : "out")} />{x.hand}</label>
          {:else}
            <fieldset>
              <legend class="sr">{x.choices(line.title)}</legend>
              {#each line.found as m, n (n)}
                <label>
                  <input type="radio" name="{uid}-{i}" checked={now === m} onchange={() => pick(i, { one: n })} />
                  {@render picture(m, line)}
                  <span class="what"><b>{m.found.title}</b><span class="dim">{[t.types[m.found.media_type].one, about(m.found)].filter(Boolean).join(" · ")}</span></span>
                  <span class="state">{m.work_id === null ? sourceName(m.found.source) : x.inList}</span>
                </label>
              {/each}
              {#if line.named}<label><input type="radio" name="{uid}-{i}" checked={imp.picks[i] === "hand"} onchange={() => pick(i, "hand")} />{x.hand}</label>{/if}
              <label><input type="radio" name="{uid}-{i}" checked={imp.picks[i] === "out"} onchange={() => pick(i, "out")} />{x.leave}</label>
            </fieldset>
          {/if}
        </li>
      {/each}
    </ul>
    {#if matching.length > limit}<button class="btn" onclick={more}>{x.more(Math.min(SOME, matching.length - limit))}</button>{/if}
  {:else}
    <p class="dim">{x.noneHere}</p>
  {/if}
</div>

<section class="panel" aria-labelledby="{uid}-how">
  <h2 id="{uid}-how">{x.options}</h2>
  {#if told.lists}<label class="switch"><input type="checkbox" bind:checked={imp.options.lists} />{x.lists(told.lists)}</label>{/if}
  {#if told.tags}<label class="switch"><input type="checkbox" bind:checked={imp.options.tags} />{x.tags(told.tags)}</label>{/if}
  {#if plans}<label class="switch"><input type="checkbox" bind:checked={imp.options.plans} />{x.plans(plans)}</label>{/if}
  {#if unsaid}
    <label class="unsaid">{x.unsaid(unsaid)}
      <select bind:value={imp.options.unsaid}>{#each UNSAID as status (status)}<option value={status}>{t.status[status]}</option>{/each}</select>
    </label>
  {/if}
  <p class="dim">{x.keeps}</p>
  {#if told.vague}<p class="dim">{x.vague(told.vague)}</p>{/if}
  {#if typesOff.length}
    <div class="note"><Icon name="info" /><p>{x.typesOff(typesOff.map((type) => t.types[type].many))}</p><button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{x.typesOpen}</button></div>
  {/if}
  <LeftList title={x.unread(told.left.length)} all={told.left} />
  <div class="acts">
    <button class="btn main" disabled={!chosen.length} aria-disabled={!!imp.busy} aria-describedby="{uid}-split" onclick={write}>{x.write(x.works(chosen.length))}</button>
    <button class="btn" disabled={!!imp.busy} onclick={oncancel}>{x.close}</button>
    <p class="dim" id="{uid}-split" role="status">{imp.busy === "write" ? x.writing : `${x.split(fresh, mine.length)} ${x.copy}`}</p>
  </div>
</section>

<style>
  .lack{margin-bottom:20px}
  .about{margin-bottom:12px;max-width:70ch}
  .tools{display:flex;flex-wrap:wrap;gap:8px;margin-bottom:8px}
  .tools .field{flex:0 1 18em;margin-left:auto}
  .lines{list-style:none;margin:0 0 12px;padding:0}
  .lines>li{display:grid;grid-template-columns:2.9em minmax(0,1fr) auto auto;gap:4px 14px;align-items:center;padding:.7em 4px;border-bottom:1px solid var(--line);content-visibility:auto;contain-intrinsic-size:auto 5.6em}
  .pic{display:block;width:2.9em;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise)}
  .off .pic,.off .what{opacity:.55}
  .what{display:flex;flex-wrap:wrap;gap:1px 10px;align-items:baseline;min-width:0;overflow-wrap:anywhere}
  .what .dim{font-size:.92em}
  .past{flex:1 0 100%;display:flex;flex-wrap:wrap;gap:4px 10px;align-items:center;font-size:.92em;color:var(--dim)}
  .state{font-size:.86em;color:var(--dim);text-align:right}
  .pickone{display:inline-flex;gap:8px;align-items:center;cursor:pointer;grid-column:4}
  .cant{opacity:.55;cursor:default}
  input:is([type=checkbox],[type=radio]){accent-color:var(--accent);width:17px;height:17px;margin:0;flex:none}
  fieldset{grid-column:2/-1;border:0;margin:4px 0 0;padding:0;display:grid;gap:2px;min-width:0}
  fieldset label{display:grid;grid-template-columns:auto 2.2em minmax(0,1fr) auto;gap:10px;align-items:center;padding:5px 8px;border-radius:calc(var(--r)*.6);cursor:pointer}
  fieldset label:hover{background:color-mix(in srgb,var(--raise) 60%,transparent)}
  fieldset label:has(:checked){background:var(--raise)}
  fieldset label:not(:has(.pic)){display:flex}
  fieldset .pic{width:2.2em}
  fieldset b{font-weight:500}
  .panel{margin-top:24px;display:grid;gap:12px;justify-items:start}
  .panel h2{font-size:17px;margin:0}
  .switch{font-weight:500}
  .unsaid{display:flex;flex-wrap:wrap;gap:8px 12px;align-items:center}
  .note{display:flex;flex-wrap:wrap;gap:8px 10px;align-items:center}
  .note p{flex:0 1 auto;max-width:62ch}
  .acts{display:flex;flex-wrap:wrap;gap:8px 12px;align-items:center;margin-top:6px}
  @media (max-width:720px){.lines>li{grid-template-columns:2.9em minmax(0,1fr) auto}.state{grid-column:2;text-align:left}.pickone{grid-column:3;grid-row:1}fieldset .state{grid-column:3}}
</style>
