<script lang="ts">
  import { colorOf, filterWorks, STATUSES, statusCounts, statusName, tagChoices, topicChoices, workTopics, type Filters } from "../lib/library";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import Plate from "../lib/parts/Plate.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import TagBar from "../lib/parts/TagBar.svelte";
  import { app, go, openAdd, PAGE, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import { tierOf } from "../lib/tier";

  const f = $derived(app.filters);
  const shown = $derived(shownWorks());
  const works = $derived(filterWorks(shown, f, app.settings));
  const counts = $derived(statusCounts(shown, f, app.settings));
  const topics = $derived(topicChoices(shown, f));
  const tags = $derived(tagChoices(shown, f));
  const anyOfType = $derived(shown.some((w) => f.type === "all" || w.media_type === f.type));

  const tierName = $derived(app.settings.tiers.find((x) => x.key === f.tier)?.name ?? "");
  const SORTS = Object.entries(t.library.sorts) as [Filters["sort"], string][];
  const VIEWS = Object.entries(t.library.views) as [Filters["view"], string][];
  const columns = t.library.columns;

  // Other filters are another list, drawn again from its first page.
  function filter(change: Partial<Filters>) {
    app.filters = { ...f, ...change };
    app.limit = PAGE;
  }

  const toggle = (topic: string) => filter({ topics: f.topics.includes(topic) ? f.topics.filter((x) => x !== topic) : [...f.topics, topic] });
  const toggleTag = (tag: string) => filter({ tags: f.tags.includes(tag) ? f.tags.filter((x) => x !== tag) : [...f.tags, tag] });
</script>

<div class="head">
  <h1>{t.types[f.type].many}</h1>
  {#if anyOfType}<button class="btn main" onclick={() => openAdd(f.type)}><Icon name="plus" />{t.add.button}</button>{/if}
</div>

{#if !anyOfType}
  <div class="empty">
    <Icon name={f.type} />
    {#if f.type === "all" && app.works.length}
      <p>{t.library.allOff}</p>
      <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
    {:else}
      <p>{f.type === "all" ? t.library.empty : t.library.emptyType(t.types[f.type].many)}</p>
      <button class="btn" onclick={() => openAdd(f.type)}>{t.library.addFirst}</button>
    {/if}
  </div>
{:else}
  <div class="tools">
    <div class="seg" role="group" aria-label={t.library.status}>
      {#each ["all", ...STATUSES] as const as status (status)}
        <button aria-pressed={f.status === status} onclick={() => filter({ status })}>
          {status === "all" ? t.status.all : statusName(status, f.type)} <i>{counts[status]}</i>
        </button>
      {/each}
    </div>
    <div class="right">
      <select bind:value={() => f.sort, (sort) => filter({ sort })} aria-label={t.library.sort}>
        {#each SORTS as [sort, name] (sort)}<option value={sort}>{name}</option>{/each}
      </select>
      <div class="seg" role="group" aria-label={t.library.view}>
        {#each VIEWS as [view, name] (view)}
          <button aria-pressed={f.view === view} onclick={() => filter({ view })}>{name}</button>
        {/each}
      </div>
    </div>
  </div>
  {#if f.tier}
    <div class="chips">
      <button class="chip" aria-pressed="true" aria-label={t.library.removeTier(tierName)} onclick={() => filter({ tier: null })}>{tierName} <Icon name="close" /></button>
    </div>
  {/if}
  {#if topics.length}
    <div class="chips" role="group" aria-label={t.library.topics}>
      {#each topics as topic (topic)}
        <button class="chip" aria-pressed={f.topics.includes(topic)} onclick={() => toggle(topic)}>{topic}</button>
      {/each}
    </div>
  {/if}
  {#if tags.length}
    <div class="chips" role="group" aria-label={t.library.tags}>
      {#each tags as tag (tag)}
        <button class="chip" aria-pressed={f.tags.includes(tag)} onclick={() => toggleTag(tag)}>
          <i class="dot" style:background={colorOf(app.tags.find((x) => x.name === tag)?.color)}></i>{tag}
        </button>
      {/each}
    </div>
  {/if}
  {#if f.tags.length === 1}
    {#key f.tags[0]}<TagBar name={f.tags[0]} />{/key}
  {/if}

  {#if !works.length}
    <div class="empty">
      <Icon name="search" />
      <p>{t.library.noMatch}</p>
      <button class="btn" onclick={() => filter({ status: "all", topics: [], tags: [], tier: null })}>{t.library.clear}</button>
    </div>
  {:else if f.view === "table"}
    <div class="sheet">
      <table>
        <thead>
          <tr>
            <th scope="col"><span class="sr">{columns.cover}</span></th>
            <th scope="col">{columns.title}</th>
            <th scope="col" class="type">{columns.type}</th>
            <th scope="col" class="year">{columns.year}</th>
            <th scope="col" class="topics">{columns.topics}</th>
            <th scope="col">{columns.status}</th>
            <th scope="col">{columns.score}</th>
          </tr>
        </thead>
        <tbody>
          {#each works.slice(0, app.limit) as w (w.id)}
            <tr>
              <td><span class="thumb"><Cover work={w} thumb /></span></td>
              <th scope="row"><button data-work={w.id} onclick={() => go({ screen: "work", id: w.id })}>{w.title}</button></th>
              <td class="type">{t.types[w.media_type].one}</td>
              <td class="year">{w.year}</td>
              <td class="topics">{workTopics(w)}</td>
              <td>{statusName(w.status, w.media_type)}</td>
              <td><Plate score={w.score} settings={app.settings} /><span class="sr">{tierOf(w.score, app.settings)?.name ?? t.score.none}</span></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div class={f.view === "wall" ? "wall" : "posters"}>
      {#each works.slice(0, app.limit) as work (work.id)}<Poster {work} wall={f.view === "wall"} />{/each}
    </div>
  {/if}
{/if}

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px 16px;margin-bottom:16px}
  .tools,.right{display:flex;flex-wrap:wrap;align-items:center;gap:10px 16px}
  .tools{margin-bottom:16px}
  .right{margin-left:auto}
  .chips{margin-bottom:14px}

  .sheet{container-type:inline-size}
  table{width:100%;border-collapse:collapse}
  th,td{padding:calc(6px*var(--space)) 10px;border-bottom:1px solid var(--line);text-align:left}
  thead th{font-weight:600;color:var(--dim);font-size:.86em}
  tbody tr{position:relative}
  tbody tr:hover{background:var(--panel)}
  td:first-child{width:48px}
  .thumb{display:block;width:28px;height:40px;border-radius:3px;overflow:hidden}
  /* The button reaches over the whole row, so the row can be clicked anywhere. */
  th button{border:0;background:none;padding:0;text-align:left;font-weight:700;overflow-wrap:anywhere}
  th button::after{content:"";position:absolute;inset:0}
  tr:hover th button{text-decoration:underline}
  .year{font-variant-numeric:tabular-nums}
  td.topics{color:var(--dim)}
  @container (max-width:54em){.topics{display:none}}
  @container (max-width:40em){.year{display:none}}
  @container (max-width:30em){.type{display:none}}
</style>
