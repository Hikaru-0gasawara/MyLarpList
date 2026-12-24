<script module lang="ts">
  // The filters stay while the program is open, so Back to this tab finds them as they were.
  let text = $state("");
  let type = $state<MediaType | "all">("all");
  let role = $state<"data" | "import" | "all">("all");
  let used = $state(false);
</script>

<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import { formatDay, formatTime } from "../../lib/dates";
  import { fold, onTypes, TYPES } from "../../lib/library";
  import { openImport } from "../../lib/importing.svelte";
  import Confirm from "../../lib/parts/Confirm.svelte";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";
  import SlotList from "../../lib/parts/SlotList.svelte";
  import CatalogSection from "./CatalogSection.svelte";
  import { set } from "./set";
  import { cardState, countryName, giveMark, inUse, SOURCE_CATALOG, WATCH_COUNTRIES, type CardState, type Give, type Mark, type SourceInfo } from "../../lib/sources";
  import { app, back, changeSettings, fail, go, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { CatalogState, KeyRead, MediaType, Saved, Slot, SourceState } from "../../lib/types";

  const uid = $props.id();
  const BY_NAME = [...SOURCE_CATALOG].sort((a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" }));
  const ROLES = Object.entries(t.sources.roles) as ["data" | "import", string][];
  const ITEMS = Object.keys(t.sources.items) as Give["what"][];
  const STATE_ICONS: Record<CardState, IconName> = { ready: "check", no_key: "check", needs_key: "key", attention: "warning", off: "power", unavailable: "ban", later: "clock" };
  const MARK_ICONS: Record<Mark, IconName> = { works: "check", key: "key", failed: "warning", off: "power", none: "dash" };

  // What Rust says about each Source the app uses; nothing is drawn until it answered, so no card shows a state it does not have.
  let live = $state.raw<SourceState[] | null>(null);
  let find = $state<HTMLInputElement>();
  // By Source: the key typed and not saved yet, whether its test call is running, and what the last Save or Remove said.
  let typed = $state<Record<string, string>>({});
  let secrets = $state<Record<string, string>>({}); // the second half, for the key that has two
  let testing = $state<Record<string, boolean>>({});
  let said = $state<Record<string, { text: string; bad: boolean }>>({});
  let field = $state<HTMLInputElement>();
  let saveButton = $state<HTMLButtonElement>();
  let removeSure = $state<Confirm>();

  const refresh = () => api.sourcesState().then((x) => void (live = x), fail);
  void refresh();

  // The Catalogs on this computer; asked again every second while one of them has a job.
  let catalogs = $state.raw<CatalogState[]>([]);
  void api.catalogsState().then((x) => void (catalogs = x), fail);
  const busy = $derived(catalogs.some((x) => x.job));
  $effect(() => {
    if (!busy) return;
    const timer = setInterval(() => void api.catalogsState().then((x) => void (catalogs = x), fail), 1000);
    return () => clearInterval(timer);
  });
  const catalogLine = (id: string) => {
    const c = catalogs.find((x) => x.id === id);
    if (!c) return "";
    const line = t.sources.catalog.line;
    if (c.job) return { waiting: line.waiting, read: line.reading, index: line.indexing, stopping: line.stopping, download: c.job.total ? t.sources.catalog.percent(Math.floor((100 * c.job.done) / c.job.total)) : line.downloading }[c.job.step];
    return c.problem ? line.attention : c.installed ? line.on : "";
  };

  const opened = $derived.by(() => {
    const route = app.route;
    return route.screen === "settings" && route.source ? SOURCE_CATALOG.find((x) => x.id === route.source) : undefined;
  });
  const installed = $derived(catalogs.filter((x) => x.installed).map((x) => x.id));
  const shown = $derived(BY_NAME.filter((x) => (!used || inUse(x, liveOf(x.id), onTypes(app.settings), installed)) && (type === "all" || x.types.includes(type)) && (role === "all" || x.roles.includes(role)) && fold(`${x.name} ${x.blurb}`).includes(fold(text.trim()))));
  const ordered = $derived(TYPES.filter((x) => app.settings.source_order[x].length > 1));

  const liveOf = (id: string) => live?.find((x) => x.id === id);
  const nameOf = (id: string) => SOURCE_CATALOG.find((x) => x.id === id)?.name ?? id;
  const typeNames = (info: SourceInfo) => info.types.map((x) => t.types[x].one).join(", ");
  const monogram = (name: string) => name.split(/\s+/).slice(0, 2).map((word) => word[0]).join("").toUpperCase();
  const checked = (stamp: string) => t.sources.checked(formatDay(stamp.slice(0, 10), app.settings), formatTime(stamp.slice(11, 16), app.settings));

  /** Turning a Source off is a setting; the card reads its state again from Rust. */
  async function turn(id: string, on: boolean) {
    await changeSettings((s) => ({ ...s, sources_off: [...s.sources_off.filter((x) => x !== id), ...(on ? [] : [id])] })).catch(fail);
    await refresh();
  }

  function clear() {
    [text, type, role, used] = ["", "all", "all", false];
    find?.focus(); // the button goes away
  }

  const reorder = (kind: MediaType, slots: Slot[]) => changeSettings((s) => ({ ...s, source_order: { ...s.source_order, [kind]: slots.map((x) => x.key) } })).catch(fail);

  /** The field again, when the card is still open and Save (off during the test) took the focus with it. */
  async function backToField(id: string) {
    await tick();
    const at = document.activeElement;
    if (opened?.id === id && (!at || at === document.body || at === saveButton)) field?.focus();
  }

  const savedText = (name: string, answer: Saved) => (answer === "Ok" ? t.sources.saved : answer === "NoAnswer" ? t.sources.noAnswer(name) : t.sources.odd(name, answer.Odd));

  // What came of the keys of a file; `null` before one was read.
  let read = $state.raw<KeyRead[] | null>(null);
  let reading = $state(false);
  let readProblem = $state("");
  async function importKeys() {
    if (reading) return;
    [reading, readProblem] = [true, ""];
    try {
      read = (await api.importKeys()) ?? read;
      await refresh();
    } catch (e) {
      readProblem = sentence(e);
    }
    reading = false;
  }

  // Not in the line of `inOrder`: the test call can take 30 s, and Rust does not hold the list while it waits.
  async function saveKey(info: SourceInfo) {
    const id = info.id;
    if (testing[id]) return;
    const [half, other] = [typed[id]?.trim() ?? "", secrets[id]?.trim() ?? ""];
    if (info.secret && !half !== !other) {
      said[id] = { text: t.sources.bothHalves, bad: true };
      return;
    }
    testing[id] = true;
    delete said[id];
    try {
      const answer = await api.saveKey(id, info.secret && half ? `${half}:${other}` : half);
      typed[id] = secrets[id] = "";
      said[id] = { text: savedText(info.name, answer), bad: false };
      await refresh();
    } catch (e) {
      said[id] = { text: sentence(e), bad: true }; // what was typed stays, to be fixed
    }
    testing[id] = false;
    await backToField(id);
  }

  function typing(into: Record<string, string>, id: string, value: string) {
    into[id] = value;
    delete said[id];
  }

  async function removeKey(id: string) {
    removeSure?.close();
    try {
      await api.removeKey(id);
      said[id] = { text: t.sources.removed, bad: false };
      await refresh();
    } catch (e) {
      said[id] = { text: sentence(e), bad: true };
    }
    await tick();
    if (opened?.id === id) field?.focus(); // the Remove button is gone
  }
</script>

{#snippet mono(name: string)}<span class="mono" aria-hidden="true">{monogram(name)}</span>{/snippet}

{#snippet badge(state: CardState)}
  <span class="state" data-state={state}><Icon name={STATE_ICONS[state]} />{t.sources.states[state]}</span>
{/snippet}

{#if !live}
  <!-- No card yet: it would show "Not yet supported" for a Source the app uses. Only room for the place that Back returns to. -->
  <div style:height="{app.scroll + innerHeight}px"></div>
{:else if opened}
  {@const info = opened}
  {@const one = liveOf(info.id)}
  {@const state = cardState(info, one)}
  <button class="btn ghost" onclick={back}><Icon name="back" />{t.back}</button>
  <article class="panel open" aria-labelledby="{uid}-name">
    <header>
      {@render mono(info.name)}
      <div>
        <h2 id="{uid}-name">{info.name}</h2>
        <p>{info.blurb}</p>
        <p class="dim">{typeNames(info)}</p>
      </div>
      {@render badge(state)}
    </header>

    {#if state === "unavailable"}
      <p>{info.unavailable}</p>
    {:else if state === "later"}
      <p>{info.arrives ? t.sources.arrives(info.arrives) : t.sources.notPlanned}</p>
    {/if}

    {#if info.file}
      <section>
        <button class="btn" class:main={!one} onclick={() => openImport(info.id)}>{t.import.from(info.name)}</button>
        <p class="dim hint">{info.file.server ? t.import.fromServer : t.import.fromHint}</p>
      </section>
    {/if}

    {#if one}
      <section>
        <label class="switch">
          <input
            type="checkbox"
            role="switch"
            checked={one.on}
            aria-describedby="{uid}-use"
            onclick={(e) => {
              e.preventDefault(); // it changes when Rust has stored it
              void turn(info.id, !one.on);
            }} />
          {t.sources.use}
        </label>
        <p class="dim hint" id="{uid}-use">{t.sources.useHint(info.name)}</p>
      </section>
    {/if}

    {#if one}<CatalogSection {info} catalog={catalogs.find((x) => x.id === info.id)} on={one.on} onstates={(x) => (catalogs = x)} />{/if}

    {#if one?.needs_key}
      <section aria-labelledby="{uid}-key">
        <h3 id="{uid}-key">{t.sources.key}</h3>
        {#if info.keyLink}
          <button class="link" onclick={() => api.openLink(info.keyLink!).catch(fail)}>{t.sources.getKey(info.name)}</button>
        {/if}
        {#if info.keySteps}
          <ol>{#each info.keySteps as step (step)}<li>{step}</li>{/each}</ol>
        {/if}
        <form
          onsubmit={(e) => {
            e.preventDefault();
            void saveKey(info);
          }}>
          <label for="{uid}-field">{info.secret ? t.sources.clientId : t.sources.keyLabel(info.name)}</label>
          {#if info.secret}
            <input
              id="{uid}-field"
              class="field"
              type="password"
              autocomplete="off"
              spellcheck="false"
              bind:this={field}
              value={typed[info.id] ?? ""}
              readonly={testing[info.id]}
              placeholder={one.key_saved ? t.sources.keySaved : undefined}
              aria-invalid={said[info.id]?.bad ? "true" : undefined}
              aria-describedby="{uid}-said"
              oninput={(e) => typing(typed, info.id, e.currentTarget.value)} />
            <label for="{uid}-secret">{t.sources.clientSecret}</label>
          {/if}
          <div class="row">
            {#if info.secret}
              <input
                id="{uid}-secret"
                class="field"
                type="password"
                autocomplete="off"
                spellcheck="false"
                value={secrets[info.id] ?? ""}
                readonly={testing[info.id]}
                placeholder={one.key_saved ? t.sources.keySaved : undefined}
                aria-invalid={said[info.id]?.bad ? "true" : undefined}
                aria-describedby="{uid}-said"
                oninput={(e) => typing(secrets, info.id, e.currentTarget.value)} />
            {:else}
              <input
                id="{uid}-field"
                class="field"
                type="password"
                autocomplete="off"
                spellcheck="false"
                bind:this={field}
                value={typed[info.id] ?? ""}
                readonly={testing[info.id]}
                placeholder={one.key_saved ? t.sources.keySaved : undefined}
                aria-invalid={said[info.id]?.bad ? "true" : undefined}
                aria-describedby="{uid}-said"
                oninput={(e) => typing(typed, info.id, e.currentTarget.value)} />
            {/if}
            <button class="btn" bind:this={saveButton} disabled={testing[info.id]}>{t.form.save}</button>
            {#if one.key_saved}
              <button type="button" class="btn" disabled={testing[info.id]} onclick={() => removeSure?.show()}>{t.sources.remove}</button>
            {/if}
          </div>
          <p id="{uid}-said" class="said" class:err={said[info.id]?.bad} role="status">{testing[info.id] ? t.sources.testing(info.name) : (said[info.id]?.text ?? "")}</p>
        </form>
        {#if one.checked_at}<p class="dim">{checked(one.checked_at)}</p>{/if}
        {#if one.problem}<p class="dim">{t.sources.problem(one.problem)}</p>{/if}
      </section>
      <Confirm bind:this={removeSure} title={t.sources.removeTitle(info.name)} text={t.sources.removeText(info.name)} yes={t.sources.removeYes} onyes={() => removeKey(info.id)} />
    {/if}

    {#if info.gives}
      <section aria-labelledby="{uid}-gives">
        <h3 id="{uid}-gives">{t.sources.gives}</h3>
        <div class="gives">
          {#each Object.entries(info.gives) as [kind, list] (kind)}
            <div>
              <h4>{t.types[kind as MediaType].one}</h4>
              <ul>
                {#each ITEMS as what (what)}
                  {@const mark = giveMark(list.find((x) => x.what === what), state)}
                  <li data-mark={mark}><Icon name={MARK_ICONS[mark]} /><span>{t.sources.items[what]}</span><span class="mark">{t.sources.marks[mark]}</span></li>
                {/each}
              </ul>
            </div>
          {/each}
        </div>
      </section>
    {/if}
  </article>
{:else}
  <section class="adult">
    <label class="switch">
      <input
        type="checkbox"
        role="switch"
        checked={app.settings.show_adult}
        aria-describedby="{uid}-adult"
        onclick={(e) => {
          e.preventDefault(); // it changes when Rust has stored it
          void changeSettings((s) => ({ ...s, show_adult: !s.show_adult })).catch(fail);
        }} />
      {t.sources.adult}
    </label>
    <p class="dim hint" id="{uid}-adult">{t.sources.adultHint}</p>
    <label class="switch">
      <input type="checkbox" role="switch" checked={app.settings.catalog_refresh} aria-describedby="{uid}-refresh" onchange={(e) => void set({ catalog_refresh: e.currentTarget.checked })} />
      {t.sources.catalog.refresh}
    </label>
    <p class="dim hint" id="{uid}-refresh">{t.sources.catalog.refreshHint}</p>
    <label class="switch">
      <input type="checkbox" role="switch" checked={app.settings.check_at_open} aria-describedby="{uid}-check" onchange={(e) => void set({ check_at_open: e.currentTarget.checked })} />
      {t.sources.checkAtOpen}
    </label>
    <p class="dim hint" id="{uid}-check">{t.sources.checkAtOpenHint}</p>
    <label class="pick" for="{uid}-country">{t.sources.watchCountry}</label>
    <select id="{uid}-country" aria-describedby="{uid}-country-hint" value={app.settings.watch_country} onchange={(e) => void set({ watch_country: e.currentTarget.value })}>
      {#each WATCH_COUNTRIES as code (code)}<option value={code}>{countryName(code)}</option>{/each}
    </select>
    <p class="dim hint" id="{uid}-country-hint">{t.sources.watchCountryHint}</p>
  </section>

  <section class="keys" aria-labelledby="{uid}-keys">
    <h2 id="{uid}-keys">{t.sources.keys.title}</h2>
    <p class="dim hint">{t.sources.keys.hint}</p>
    <button class="btn" aria-disabled={reading} aria-describedby="{uid}-vault" onclick={importKeys}><Icon name="key" />{t.sources.keys.read}</button>
    <p class="dim hint" id="{uid}-vault">{t.sources.keys.privacy}</p>
    <div role="status">
      {#if reading}
        <p>{t.sources.keys.reading}</p>
      {:else if readProblem}
        <p class="err">{readProblem}</p>
      {:else if read && !read.length}
        <p class="err">{t.sources.keys.none}</p>
      {:else if read}
        <ul>
          {#each read as key (key.source)}
            <li class:err={key.problem}><Icon name={key.problem ? "warning" : "check"} /><b>{nameOf(key.source)}</b> {key.saved ? savedText(nameOf(key.source), key.saved) : key.problem}</li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>

  <search class="tools">
    <label class="find">
      <span>{t.sources.search}</span>
      <input class="field" type="search" bind:this={find} bind:value={text} placeholder={t.sources.searchHint} autocomplete="off" spellcheck="false" />
    </label>
    <label>
      <span>{t.sources.type}</span>
      <select bind:value={type}>
        <option value="all">{t.sources.allTypes}</option>
        {#each TYPES as x (x)}<option value={x}>{t.types[x].many}</option>{/each}
      </select>
    </label>
    <label>
      <span>{t.sources.role}</span>
      <select bind:value={role}>
        <option value="all">{t.sources.allRoles}</option>
        {#each ROLES as [key, name] (key)}<option value={key}>{name}</option>{/each}
      </select>
    </label>
    <label class="used"><input type="checkbox" bind:checked={used} />{t.sources.inUse}</label>
    <p class="count" role="status">{t.sources.count(shown.length)}</p>
  </search>

  {#if shown.length}
    <ul class="grid" aria-label={t.sources.all}>
      {#each shown as info (info.id)}
        <li>
          <button class="card" data-source={info.id} onclick={() => go({ screen: "settings", tab: "sources", source: info.id })}>
            {@render mono(info.name)}
            <span class="name">{info.name}</span>
            <span class="blurb">{info.blurb}</span>
            <span class="foot"><span class="dim">{typeNames(info)}</span>{@render badge(cardState(info, liveOf(info.id)))}</span>
            <span class="line dim" data-catalog-line>{catalogLine(info.id)}</span>
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="none">
      <p>{t.sources.none}</p>
      <button class="btn" onclick={clear}>{t.library.clear}</button>
    </div>
  {/if}

  {#if ordered.length}
    <section class="panel order" aria-labelledby="{uid}-order">
      <h2 id="{uid}-order">{t.sources.order}</h2>
      <p class="dim hint">{t.sources.orderHint}</p>
      <div class="set">
        {#each ordered as kind (kind)}
          <span class="top" id="{uid}-{kind}">{t.types[kind].many}</span>
          <div role="group" aria-labelledby="{uid}-{kind}">
            <SlotList
              slots={app.settings.source_order[kind].map((key) => ({ key, shown: true }))}
              name={nameOf}
              note={(id) => (app.settings.sources_off.includes(id) ? t.sources.states.off : undefined)}
              onchange={(slots) => reorder(kind, slots)} />
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/if}

<style>
  .adult{margin-bottom:18px;display:grid;gap:4px;justify-items:start}
  .adult .switch:not(:first-child),.pick{margin-top:12px}
  .pick{font-weight:600}
  .keys{margin-bottom:24px;display:grid;gap:10px;justify-items:start}
  .keys h2{margin:0}
  .keys ul{list-style:none;margin:0;padding:0;display:grid;gap:4px}
  .keys li{display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center}
  .tools{display:flex;flex-wrap:wrap;gap:12px 16px;align-items:end;margin-bottom:16px}
  .tools label{display:grid;gap:4px}
  .tools label span{font-size:.86em;color:var(--dim)}
  .tools .used{display:flex;gap:8px;align-items:center;padding-bottom:7px}
  .used input{accent-color:var(--ink);width:17px;height:17px;margin:0}
  .find{flex:1 1 220px;max-width:360px}
  .count{margin-left:auto;padding-bottom:7px;color:var(--dim);font-variant-numeric:tabular-nums}
  .none{display:grid;justify-items:start;gap:12px;padding:32px 0;color:var(--dim)}

  .grid{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:calc(10px*var(--space))}
  .card{display:grid;grid-template-columns:40px minmax(0,1fr);grid-template-rows:auto 1fr auto auto;grid-template-areas:"mono name" "mono blurb" "foot foot" "line line";gap:2px 12px;width:100%;height:100%;text-align:left;padding:calc(12px*var(--space)) calc(14px*var(--space));border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);transition:border-color .12s,background .12s}
  .card:hover{border-color:color-mix(in srgb,var(--dim) 60%,var(--line));background:color-mix(in srgb,var(--raise) 45%,var(--panel))}
  .mono{display:grid;place-items:center;width:40px;height:40px;border-radius:calc(var(--r)*.6);background:var(--raise);color:var(--ink);font:600 15px/1 var(--num);letter-spacing:.02em}
  .card .mono{grid-area:mono}
  .name{grid-area:name;font-weight:600;overflow-wrap:anywhere}
  .blurb{grid-area:blurb;color:var(--dim);font-size:.92em}
  .foot{grid-area:foot;display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px;margin-top:10px;font-size:.86em}
  .foot .state{margin-left:auto}
  .line{grid-area:line;font-size:.86em}
  .line:empty{display:none}

  .state{display:inline-flex;align-items:center;gap:5px;font-weight:600;white-space:nowrap}
  .state :global(.ic){width:15px;height:15px}
  .state[data-state=ready] :global(.ic),.state[data-state=no_key] :global(.ic){color:var(--ink)}
  .state[data-state=attention]{color:#e5604f}
  :global([data-theme=light]) .state[data-state=attention]{color:#b02a1a}
  .state[data-state=off],.state[data-state=unavailable],.state[data-state=later]{color:var(--dim);font-weight:400}

  .ghost{margin:-8px 0 10px -10px;padding:5px 10px;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}
  .open{display:grid;gap:20px;max-width:860px}
  .open header{display:grid;grid-template-columns:56px minmax(0,1fr) auto;gap:4px 16px;align-items:start}
  .open .mono{width:56px;height:56px;font-size:20px}
  .open h2{margin:2px 0 4px}
  .open section{padding-top:18px;border-top:1px solid var(--line)}
  h3{font:600 16px/1.3 var(--num);margin:0 0 10px}
  h4{font-weight:600;margin:0 0 6px}
  .hint{margin-top:4px;font-size:.92em;max-width:70ch}
  .link{border:0;background:none;padding:0;color:var(--ink);text-decoration:underline;text-underline-offset:3px}
  ol{margin:8px 0 16px;padding-left:22px;display:grid;gap:4px;max-width:70ch}
  form label{display:block;margin-bottom:5px;font-weight:600}
  .row{display:flex;flex-wrap:wrap;gap:8px}
  .row .field{flex:1 1 260px;min-width:0;max-width:440px}
  form > .field{display:block;width:100%;max-width:440px;margin-bottom:10px}
  .field::placeholder{color:var(--dim)}
  .said{margin-top:6px}
  .said:empty{position:absolute}
  .gives{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:16px 24px}
  .gives ul{list-style:none;margin:0;padding:0;display:grid;gap:4px}
  .gives li{display:grid;grid-template-columns:18px minmax(0,1fr) auto;gap:8px;align-items:center}
  .gives .mark{color:var(--dim);font-size:.86em}
  li[data-mark=works] :global(.ic){color:var(--ink)}
  li[data-mark=none],li[data-mark=off]{color:var(--dim)}
  li[data-mark=failed]{color:#e5604f}
  :global([data-theme=light]) li[data-mark=failed]{color:#b02a1a}

  .order{margin-top:28px}
  .order .hint{margin:-6px 0 16px}

  @media (max-width:720px){
    .open header{grid-template-columns:44px minmax(0,1fr)}
    .open .mono{width:44px;height:44px;font-size:17px}
    .open header>.state{grid-column:2}
    .tools .used{padding-bottom:0}
    .count{margin-left:0;padding-bottom:0}
  }
</style>
