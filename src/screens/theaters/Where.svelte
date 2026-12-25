<script module lang="ts">
  import type { Cinema } from "../../lib/types";

  /** `works`: only of a cinema that the person wrote, the movies that are in it. */
  export type Place = Cinema & { works?: number[] };
  /** The cinemas that these choices are of. None chosen is all of them. */
  export const chosen = (all: Place[], keys: string[]) => (keys.length ? all.filter((c) => keys.includes(c.id) || (c.chain && keys.includes(c.chain))) : all);
</script>

<script lang="ts">
  import { tick } from "svelte";
  import { collator, flip } from "../../lib/library";
  import FilterDialog, { type Group } from "../../lib/parts/FilterDialog.svelte";
  import UsedFilters from "../../lib/parts/UsedFilters.svelte";
  import { askPlaying, playingIn } from "../../lib/released.svelte";
  import { countryName, WATCH_COUNTRIES } from "../../lib/sources";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { set } from "../settings/set";
  import Own from "./Own.svelte";

  // Where the movies are in theaters: the country, of Brazil also the city and its cinemas, and those that the person wrote. Nothing about the cinemas is asked before the person wants to choose.
  // `picks`: the choices that are of these cinemas. `onown`: the cinemas of the person changed.
  let { cinemas, picks, onown }: { cinemas: Place[]; picks: string[]; onown: () => unknown } = $props();
  const x = t.theaters;
  const uid = $props.id();

  let filters = $state<FilterDialog>();
  let cityField = $state<HTMLSelectElement>();
  let draft = $state.raw<string[]>([]);
  const city = $derived(app.settings.cinema_city);
  const answer = $derived(playingIn(city) ?? playingIn(null));
  // The city that was chosen stays a choice when it could not be read.
  const cities = $derived([...new Set([...(answer?.reply?.cities ?? []), ...(city ? [city] : [])])].sort(collator.compare));

  const name = (c: Cinema) => [c.name, c.district].filter(Boolean).join(", ");
  const byName = $derived([...cinemas].sort((a, b) => collator.compare(a.name, b.name)));
  const chains = $derived.by(() => {
    const sizes = new Map<string, number>();
    for (const { chain } of cinemas) if (chain) sizes.set(chain, (sizes.get(chain) ?? 0) + 1);
    return [...sizes].sort(([a, n], [b, m]) => m - n || collator.compare(a, b)).map(([key, n]) => ({ key, name: x.ofChain(key, n) }));
  });
  const pick = (key: string) => (draft = flip(draft, key));
  const one = (all: Cinema[]) => all.map((c) => ({ key: c.id, name: name(c) }));
  const groups = $derived<Group[]>(
    [
      { name: x.yours, items: one(byName.filter((c) => c.works)), picked: draft, pick },
      { name: x.chains, items: chains, picked: draft, pick },
      { name: x.alone, items: one(byName.filter((c) => !c.chain && !c.works)), picked: draft, pick },
      { name: x.oneOf, items: one(byName.filter((c) => c.chain)), picked: draft, pick },
    ].filter((g) => g.items.length),
  );
  const used = $derived(picks.map((key) => ({ name: cinemas.find((c) => c.id === key)?.name ?? key, off: () => set({ cinemas: picks.filter((k) => k !== key) }) })));

  async function country(code: string) {
    await set({ watch_country: code });
    app.released = {}; // what was asked is of the other country
  }
  /** The list of the cities takes the place of the button. */
  $effect(() => {
    if (cityField && document.activeElement === document.body) void tick().then(() => cityField?.focus());
  });
</script>

<div class="where" role="group" aria-label={x.where}>
  <label title={x.countryHint}>{x.country}
    <select value={app.settings.watch_country} onchange={(e) => void country(e.currentTarget.value)}>
      {#each WATCH_COUNTRIES as code (code)}<option value={code}>{countryName(code)}</option>{/each}
    </select>
  </label>
  {#if app.settings.watch_country !== "BR"}
    <p class="dim">{x.onlyBrazil}</p>
  {:else if cities.length}
    <label>{x.city}
      <select bind:this={cityField} value={city ?? ""} onchange={(e) => void set({ cinema_city: e.currentTarget.value || null, cinemas: [] })}>
        <option value="">{x.everyCity}</option>
        {#each cities as name (name)}<option value={name}>{name}</option>{/each}
      </select>
    </label>
    {#if answer?.busy && !answer.reply}<p class="dim" role="status">{x.reading}</p>{/if}
  {:else if answer?.busy}
    <p class="dim" role="status">{x.reading}</p>
  {:else}
    <button class="btn" aria-describedby="{uid}-hint" onclick={() => askPlaying(null)}>{x.choose}</button>
    <p class="dim" id="{uid}-hint">{x.chooseHint}</p>
  {/if}
  {#if cinemas.length}
    <span>{x.going(chosen(cinemas, picks).length, cinemas.length)}</span>
    <FilterDialog bind:this={filters} on={picks.length} {groups} hint={x.chosen(chosen(cinemas, draft).length, cinemas.length)} onopen={() => (draft = picks)} onclear={draft.length ? () => (draft = []) : undefined} onapply={() => void set({ cinemas: draft })} />
  {/if}
  <Own onchange={onown} />
</div>
{#if cinemas.length}<UsedFilters items={used} onclear={() => void set({ cinemas: [] })} last={() => filters?.focus()} />{/if}

<style>
  .where{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;margin:0 0 18px}
  label,span{font-size:.93em;color:var(--dim)}
  label{display:inline-flex;align-items:center;gap:8px}
  span{margin-right:-8px}
  select{max-width:17em;color:var(--ink)}
  p{max-width:60ch}
</style>
