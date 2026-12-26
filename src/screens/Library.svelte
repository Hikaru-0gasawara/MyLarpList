<script lang="ts">
  import { tick, untrack } from "svelte";
  import { colorOf, filterWorks, flip, ofType, STATUSES, statusCounts, statusName, tagChoices, topicChoices, typeName, workTopics, type Filters } from "../lib/library";
  import { arrive, fold, glideAll, leave, unfold } from "../lib/motion";
  import Cover from "../lib/parts/Cover.svelte";
  import FilterButton from "../lib/parts/FilterButton.svelte";
  import FolderForm from "../lib/parts/FolderForm.svelte";
  import FolderTile from "../lib/parts/FolderTile.svelte";
  import FilterDialog, { type Group } from "../lib/parts/FilterDialog.svelte";
  import Icon, { type IconName } from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import Plate from "../lib/parts/Plate.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import StateMark from "../lib/parts/StateMark.svelte";
  import TagBar from "../lib/parts/TagBar.svelte";
  import UsedFilters from "../lib/parts/UsedFilters.svelte";
  import { placeOf } from "../lib/folders";
  import { app, go, openAdd, openType, PAGE, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import { tierOf } from "../lib/tier";
  import type { Folder } from "../lib/types";

  const f = $derived(app.filters);
  const mine = $derived(shownWorks());
  // The Folders stand before the works of their type, which leave the page for them. With a status or a filter it is one list again: what is looked for does not hide in a Folder.
  const here = $derived(app.folders.filter((x) => placeOf(x) === f.type));
  const folder = $derived(app.route.screen === "library" ? here.find((x) => app.route.screen === "library" && x.id === app.route.folder) : undefined);
  const isIn = (x: Folder) => ofType(mine, f.type).filter((w) => w.folders.includes(x.id));
  const plain = $derived(!folder && f.status === "all" && !f.topics.length && !f.tags.length && !f.tier);
  const folders = $derived(plain ? here : []);
  const shown = $derived(folder ? isIn(folder) : mine);
  const works = $derived.by(() => {
    const found = filterWorks(shown, f, app.settings);
    return folders.length ? found.filter((w) => !folders.some((x) => w.folders.includes(x.id))) : found;
  });
  let form = $state<FolderForm>();
  const drawn = $derived(works.slice(0, app.limit));
  let list = $state<HTMLElement>(); // where they are drawn
  $effect.pre(() => {
    void drawn;
    glideAll(untrack(() => list));
  });
  const counts = $derived(statusCounts(shown, f, app.settings));
  const anyOfType = $derived(ofType(mine, f.type).length > 0);

  const tierName = $derived(app.settings.tiers.find((x) => x.key === f.tier)?.name ?? "");
  const SORTS = Object.entries(t.library.sorts) as [Filters["sort"], string][];
  const VIEWS = Object.entries(t.library.views) as [Filters["view"], string][];
  const DRAWN: Record<Filters["view"], IconName> = { covers: "all", wall: "wall", table: "table" };
  const columns = t.library.columns;

  // Other filters are another list, drawn again from its first page.
  function filter(change: Partial<Filters>) {
    app.filters = { ...f, ...change };
    app.limit = PAGE;
  }

  const nameOf = (status: Filters["status"]) => (status === "all" ? t.status.all : statusName(status, f.type));
  let narrow = $state<FilterButton>(); // the statuses behind one button

  const NONE = { topics: [], tags: [], tier: null };

  // What is checked in the window of the filters. The list changes once it is applied, and its button says how many works there will be.
  let draft = $state.raw<Pick<Filters, "sort" | "topics" | "tags" | "tier">>({ sort: "recent", ...NONE });
  const next = $derived({ ...f, ...draft });
  // Those of the filters in use, not of the draft: one that is unchecked does not go away from under the pointer.
  const topics = $derived(topicChoices(shown, f));
  const tags = $derived(tagChoices(shown, f));
  const groups = $derived<Group[]>([
    ...(topics.length ? [{ name: t.library.topics, items: topics.map((key) => ({ key, name: key })), picked: draft.topics, pick: (key: string) => (draft = { ...draft, topics: flip(draft.topics, key) }) }] : []),
    ...(tags.length ? [{ name: t.library.tags, items: tags.map((key) => ({ key, name: key, color: tint(key) })), picked: draft.tags, pick: (key: string) => (draft = { ...draft, tags: flip(draft.tags, key) }) }] : []),
    { name: t.library.sort, one: true, items: SORTS.map(([key, name]) => ({ key, name })), picked: [draft.sort], pick: (key) => (draft = { ...draft, sort: key as Filters["sort"] }) },
  ]);

  const used = $derived([
    ...(f.tier ? [{ name: tierName, off: () => filter({ tier: null }) }] : []),
    ...f.topics.map((name) => ({ name, off: () => filter({ topics: flip(f.topics, name) }) })),
    ...f.tags.map((name) => ({ name, tag: { color: tint(name) }, off: () => filter({ tags: flip(f.tags, name) }) })),
  ]);
  let filters = $state<FilterDialog>();
  /** The button goes away with its click, so the focus goes to the filters. */
  async function clear() {
    filter({ status: "all", ...NONE });
    await tick();
    filters?.focus();
  }
  const tint = (tag: string) => colorOf(app.tags.find((x) => x.name === tag)?.color);
</script>

{#snippet oneStatus(status: Filters["status"])}
  {#if status !== "all"}<StateMark {status} type={f.type} />{/if}{nameOf(status)} <i>{counts[status].toLocaleString("en-US")}</i>
{/snippet}
{#snippet statuses(picked?: () => void)}
  {#each ["all", ...STATUSES] as const as status (status)}
    <button aria-pressed={f.status === status} data-drop={status === "all" ? undefined : status} onclick={() => (filter({ status }), picked?.())}>{@render oneStatus(status)}</button>
  {/each}
{/snippet}

<PageTitle name={folder?.name ?? t.types[f.type].many} />

{#if !anyOfType}
  <div class="empty">
    <Icon name={f.type} />
    {#if f.type === "all" && app.works.length}
      <p>{t.library.allOff}</p>
      <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
    {:else}
      <p>{f.type === "all" ? t.library.empty : t.library.emptyType(t.types[f.type].many)}</p>
      <button class="btn main" onclick={() => go({ screen: "discover", type: f.type })}>{t.library.addFirst}</button>
      <button class="link" onclick={() => openAdd(f.type)}>{t.add.byHand}</button>
    {/if}
  </div>
{:else}
  {#if folder}
    <div class="inside" in:unfold out:fold>
      <button class="btn" data-drop="out" aria-label={t.folders.backTo(t.types[f.type].many)} title={t.folders.backTo(t.types[f.type].many)} onclick={() => openType(f.type)}><Icon name="back" />{t.types[f.type].many}</button>
      <h2>{folder.name}</h2>
      <button class="btn" onclick={() => form?.show(folder)}><Icon name="edit" />{t.folders.editShort}</button>
    </div>
  {/if}
  <div class="tools">
    <!-- One of the two is drawn: all of them in a line, or, where they would not fit beside the rest, the one in use, which opens the others. -->
    <div class="seg status" role="group" aria-label={t.library.status}>{@render statuses()}</div>
    <div class="one">
      <FilterButton bind:this={narrow} title={t.library.statusIs(nameOf(f.status), counts[f.status])}>
        {#snippet face()}{@render oneStatus(f.status)}<Icon name="down" />{/snippet}
        {@render statuses(() => narrow?.close())}
      </FilterButton>
    </div>
    <div class="right">
      <FilterDialog
        bind:this={filters}
        on={used.length}
        {groups}
        main={t.filter.show(filterWorks(shown, next, app.settings).length)}
        onopen={() => (draft = { sort: f.sort, topics: f.topics, tags: f.tags, tier: f.tier })}
        onclear={draft.topics.length || draft.tags.length || draft.tier ? () => (draft = { ...draft, ...NONE }) : undefined}
        onapply={() => filter(draft)} />
      <div class="seg view" role="group" aria-label={t.library.view}>
        {#each VIEWS as [view, name] (view)}
          <button aria-pressed={f.view === view} aria-label={name} title={name} onclick={() => filter({ view })}><Icon name={DRAWN[view]} /></button>
        {/each}
      </div>
      {#if !folder}<button class="btn sq" aria-label={t.folders.new} title={t.folders.new} aria-haspopup="dialog" onclick={() => form?.show()}><Icon name="folder_new" /></button>{/if}
      <button class="btn main add" onclick={() => openAdd(f.type)}><Icon name="plus" /><span>{t.add.button}</span></button>
    </div>
  </div>
  <UsedFilters items={used} onclear={() => filter(NONE)} last={() => filters?.focus()} />
  {#if f.tags.length === 1}
    {#key f.tags[0]}<TagBar name={f.tags[0]} />{/key}
  {/if}

  <!-- Among the covers when they are as large as a Folder, and otherwise in a row of their own. -->
  {#snippet drawers()}{#each folders as x (x.id)}<div out:leave><FolderTile folder={x} works={isIn(x)} /></div>{/each}{/snippet}
  {#if folders.length && f.view !== "covers"}<div class="posters apart">{@render drawers()}</div>{/if}
  {#if folder && !shown.length}
    <div class="empty">
      <Icon name="folder" />
      <p>{t.folders.empty}</p>
      <button class="btn main" onclick={() => form?.show(folder)}>{t.folders.chooseWorks}</button>
    </div>
  {:else if !works.length && !folders.length}
    <div class="empty">
      <Icon name="search" />
      <p>{t.library.noMatch}</p>
      <button class="btn" onclick={clear}>{t.library.clear}</button>
    </div>
  {:else if f.view === "table" && works.length}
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
        <tbody bind:this={list} data-carry>
          {#each drawn as w (w.id)}
            <tr in:arrive={{ opacity: 0, translate: "0 10px" }}>
              <td><span class="thumb"><Cover work={w} thumb /></span></td>
              <th scope="row"><button data-work={w.id} onclick={() => go({ screen: "work", id: w.id })}>{w.title}</button></th>
              <td class="type">{typeName(w)}</td>
              <td class="year">{w.year}</td>
              <td class="topics">{workTopics(w)}</td>
              <td class="state"><StateMark status={w.status} type={w.media_type} /> {statusName(w.status, w.media_type)}</td>
              <td><Plate score={w.score} settings={app.settings} /><span class="sr">{tierOf(w.score, app.settings)?.name ?? t.score.none}</span></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div class={f.view === "wall" ? "wall" : "posters"} bind:this={list} data-carry>
      {#if f.view === "covers"}{@render drawers()}{/if}
      {#each drawn as work (work.id)}<div out:leave><Poster {work} wall={f.view === "wall"} badge /></div>{/each}
    </div>
  {/if}
  <FolderForm bind:this={form} type={f.type} />
{/if}

<style>
  .apart{margin-bottom:calc(26px*var(--space))}
  .inside{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin-bottom:14px}
  h2{margin:0;font:700 1.7em/1.15 var(--num);letter-spacing:-.015em;color:var(--ink);overflow-wrap:anywhere}
  .tools,.right{display:flex;flex-wrap:wrap;align-items:center;gap:10px 8px}
  .tools{position:relative;z-index:6;container-type:inline-size;margin-bottom:18px} /* over the covers, for what opens from it */
  .right{margin-left:auto}
  .right :global(.seg button),.status button{min-height:calc(2.57em - 4px)}
  .status button{display:inline-flex;align-items:center;gap:6px}
  .status i{margin-left:0}
  .one{display:none}
  .one i{font-style:normal;font-family:var(--num);color:var(--dim)}
  .one :global(.btn){height:2.57em;padding-block:0;border-radius:calc(var(--r)*.75)}
  .one :global(.float){right:auto;left:0;gap:2px;width:max-content;min-width:13em;padding:5px;transform-origin:0 0}
  .one button{display:flex;align-items:center;gap:9px;border:0;background:none;text-align:left;padding:7px 9px;border-radius:calc(var(--r)*.55)}
  .one button:hover{background:var(--raise)}
  .one button[aria-pressed=true]{background:var(--raise);font-weight:600}
  .one button:focus-visible{outline-offset:-2px}
  .one button i{margin-left:auto;padding-left:1.5em}
  /* Much of the line is in px, so small letters need more em: enough for thousands in 12 px. */
  @container (max-width:69em){
    .status{display:none}
    .one{display:block}
  }
  td.state{white-space:nowrap}
  .view button{display:grid;place-items:center;width:2.5em;padding:0}
  .view button[aria-pressed=true]{box-shadow:inset 0 0 0 1.5px var(--ramp-2)} /* a picture has no bold to say it */
  .add{height:2.57em;padding-block:0}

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
  @container (max-width:33em){
    .add{width:2.57em;padding:0}
    .add span{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
  }
  @container (max-width:54em){.topics{display:none}}
  @container (max-width:40em){.year{display:none}}
  @container (max-width:30em){.type{display:none}}
</style>
