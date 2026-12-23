<script lang="ts">
  import { tick, untrack } from "svelte";
  import Confirm from "../../lib/parts/Confirm.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import RatingsPicker from "../../lib/parts/RatingsPicker.svelte";
  import { formatScore, parseTyped, stepsOf } from "../../lib/score";
  import { app, changeSettings, fail, notify, resetTiers, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { arrange, glows, inkOn, ladder, putBack, room, tierRange } from "../../lib/tier";
  import type { ScoreFormat, Tier } from "../../lib/types";
  import { set } from "./set";

  type Part = "name" | "min";

  const uid = $props.id();
  const FORMATS = Object.entries(t.settings.formats) as [ScoreFormat, string][];
  // Everything on screen is what Rust stored: `app.settings` only changes with its answers.
  const s = $derived(app.settings);
  // A letter or a star covers several scores, so with those a start is chosen from a list and never typed.
  const steps = $derived(stepsOf(s.score_format));
  const tiers = $derived(s.tiers.filter((x) => s.joke_tier || x.key !== "six_seven"));
  const shared = $derived(ladder(s.tiers));
  const joke = $derived(s.tiers.find((x) => x.key === "six_seven")!);

  // By `key.part`: what is typed in a field until it is stored or left, and why it was refused.
  let edits = $state<Record<string, string>>({});
  let errors = $state<Record<string, string>>({});
  let addError = $derived((void s, "")); // it goes with any change of the settings, which can make it untrue
  let resetSure = $state<Confirm>();

  // So does a text refused in a field, with its sentence, unless the person is still in it.
  $effect(() => {
    void s;
    untrack(() => {
      for (const id of Object.keys(errors)) {
        if (document.activeElement?.getAttribute("aria-describedby") === `${uid}-${id.replace(".", "-")}`) continue;
        delete edits[id];
        delete errors[id];
      }
    });
  });

  const setTiers = (change: (tiers: Tier[]) => Tier[]) => changeSettings((s) => ({ ...s, tiers: arrange(change(s.tiers)) }));
  const setTier = (key: string, change: Partial<Tier>) => setTiers((all) => all.map((x) => (x.key === key ? { ...x, ...change } : x)));
  /** A start in the format in use. One that is not where a letter or a quarter star starts is said by its own score. */
  const start = (min: number) => (steps && !steps.includes(min) ? `${min}` : formatScore(min, s.score_format));
  const stored = (tier: Tier, part: Part) => (part === "name" ? tier.name : start(tier.min));
  const typedStart = (text: string) => parseTyped(text, s.score_format as "ten" | "hundred" | "percent");
  const notScore = $derived(s.score_format === "ten" ? t.score.invalidTen : t.score.invalidHundred);
  /** The starts to choose for a tier: its own, and the steps that keep it between the two next to it. */
  const starts = (tier: Tier) => {
    const [low, high] = room(tier.key, s.tiers);
    return [...new Set([tier.min, ...steps!.filter((v) => v >= low && v <= high)])].sort((a, b) => b - a);
  };
  const free = $derived(steps?.filter((v) => !shared.some((x) => x.min === v)));

  /** Sends what was typed. A start that is not a score, or that has no room, is refused here, the rest by Rust; the sentence goes next to the field. */
  function commit(key: string, part: Part) {
    const id = `${key}.${part}`;
    const text = edits[id];
    if (text === undefined) return;
    const min = part === "min" ? typedStart(text) : undefined;
    if (min === null) {
      errors[id] = notScore;
      return;
    }
    const [low, high] = room(key, s.tiers);
    if (min !== undefined && (min < low || min > high)) {
      errors[id] = t.settings.room(s.tiers.find((x) => x.key === key)!.name, t.score.range(start(low), start(high)));
      return;
    }
    return setTier(key, part === "name" ? { name: text.trim() } : { min }).then(
      () => {
        if (edits[id] === text) delete edits[id];
      },
      (e) => {
        errors[id] = sentence(e);
      },
    );
  }

  // It sends before its first await: a closing window waits only for what was already sent.
  async function leave(key: string, part: Part) {
    const id = `${key}.${part}`;
    const text = edits[id];
    const seen = errors[id]; // a text already refused is not sent again
    if (!seen) await commit(key, part);
    // The sentence going away moves what is below it, so what is being pressed there waits for its release.
    if (seen && document.querySelector(":active")) await new Promise((r) => addEventListener("pointerup", r, { once: true }));
    if (edits[id] !== text) return; // the person typed again meanwhile
    // The stored value comes back, and the sentence goes with the text it was about.
    // Refused just now, the field no longer shows why, so a notice does. Not over an Undo: then both stay in the field, until the next change.
    if (errors[id] && !seen) {
      if (app.toast?.undo) return;
      fail(errors[id]);
    }
    delete edits[id];
    delete errors[id];
  }

  function onKey(e: KeyboardEvent, key: string, part: Part) {
    const id = `${key}.${part}`;
    if (e.key === "Enter") void commit(key, part);
    else if (e.key === "Escape" && edits[id] !== undefined) {
      e.preventDefault();
      delete edits[id];
      delete errors[id];
    }
  }

  function setColor(key: string, input: HTMLInputElement) {
    setTier(key, { color: input.value }).catch((e) => {
      fail(e);
      input.value = app.settings.tiers.find((x) => x.key === key)?.color ?? input.value; // the picker keeps the color it ended on
    });
  }

  function setStart(tier: Tier, select: HTMLSelectElement) {
    setTier(tier.key, { min: Number(select.value) }).catch((e) => {
      fail(e);
      select.value = `${app.settings.tiers.find((x) => x.key === tier.key)?.min}`;
    });
  }

  async function nameField(key: string) {
    await tick();
    return document.getElementById(`${uid}-${key}`) as HTMLInputElement | null;
  }

  async function add(e: SubmitEvent & { currentTarget: HTMLFormElement }) {
    e.preventDefault();
    const form = e.currentTarget;
    const text = new FormData(form).get("from") as string;
    const min = steps ? Number(text) : typedStart(text);
    const there = shared.find((x) => x.min === min);
    addError = min === null ? notScore : there ? t.settings.taken(there.name) : "";
    if (min === null || there) return;
    const key = crypto.randomUUID();
    try {
      await setTiers((all) => [...all, { key, name: t.settings.newTier, min, color: "#8a8f98" }]);
    } catch (e) {
      return fail(e);
    }
    form.reset();
    const name = await nameField(key); // a name is what it needs next
    name?.focus();
    name?.select();
  }

  /** Its scores go to the tier below, or to the one above when it was the lowest. */
  async function remove(tier: Tier) {
    const i = shared.findIndex((x) => x.key === tier.key);
    const below = shared[i + 1];
    const heir = below ?? shared[i - 1];
    const was = new Map(shared.map((x) => [x.key, x.min]));
    try {
      await setTiers((all) => all.filter((x) => x.key !== tier.key));
    } catch (e) {
      return fail(e);
    }
    notify(t.settings.removedTier(tier.name, heir.name), () => setTiers((all) => putBack(all, tier, was)).then(async () => (await nameField(tier.key))?.focus(), fail));
    (await nameField(heir.key))?.focus();
  }

  async function reset() {
    resetSure?.close();
    if (app.toast?.undo) app.toast = null; // a removed tier comes back by this, and not twice
    await resetTiers().catch(fail);
  }
</script>

{#snippet field(tier: Tier, part: Part)}
  {@const id = `${tier.key}.${part}`}
  <input
    id={part === "name" ? `${uid}-${tier.key}` : undefined}
    class="field {part}"
    value={edits[id] ?? stored(tier, part)}
    autocomplete="off"
    inputmode={part === "min" ? "decimal" : undefined}
    aria-label={part === "name" ? t.settings.name : t.settings.from}
    aria-invalid={errors[id] ? "true" : undefined}
    aria-describedby="{uid}-{tier.key}-{part}"
    oninput={(e) => {
      edits[id] = e.currentTarget.value;
      delete errors[id];
    }}
    onkeydown={(e) => onKey(e, tier.key, part)}
    onblur={() => leave(tier.key, part)} />
{/snippet}

<section class="panel">
  <div class="set">
    <span id="{uid}-format">{t.settings.format}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-format">
      {#each FORMATS as [format, name] (format)}
        <button aria-pressed={s.score_format === format} onclick={() => set({ score_format: format })}>{name}</button>
      {/each}
    </div>
    <span class="top">{t.settings.tiers}</span>
    <div class="list" class:steps>
      <p class="hint">{t.settings.start}{#if s.joke_tier}{` ${t.settings.jokeOnly(steps ? `${joke.min}` : start(joke.min), joke.name)}`}{/if}</p>
      <div class="tiers">
        <div class="head" aria-hidden="true"><span></span><span>{t.settings.name}</span><span>{t.settings.from}</span><span>{t.settings.range}</span>{#if steps}<span>{t.settings.formats.hundred}</span>{/if}</div>
        {#each tiers as tier (tier.key)}
          <div class="tier" role="group" aria-label={tier.name}>
            <input type="color" class="swatch" value={tier.color} aria-label={t.settings.color} onchange={(e) => setColor(tier.key, e.currentTarget)} />
            {@render field(tier, "name")}
            <!-- The joke and the lowest tier stay where they are. -->
            {#if tier === joke || tier === shared.at(-1)}<span class="cut">{stored(tier, "min")}</span>
            {:else if steps}
              <select class="min" value={tier.min} aria-label={t.settings.from} onchange={(e) => setStart(tier, e.currentTarget)}>
                {#each starts(tier) as v (v)}<option value={v}>{start(v)}</option>{/each}
              </select>
            {:else}{@render field(tier, "min")}{/if}
            <span class="plate s" class:t-cinema={glows(tier)} style:--t={tier.color} style:--tk={inkOn(tier.color)}>{tierRange(tier.key, s)}</span>
            {#if steps}<span class="exact">{tierRange(tier.key, { ...s, score_format: "hundred" })}</span>{/if}
            <!-- The second click of a double click would remove the tier that took this place. -->
            {#if tier !== joke && shared.length > 1}<button class="x" aria-label={t.settings.removeTier(tier.name)} title={t.settings.removeTier(tier.name)} onclick={(e) => e.detail < 2 && remove(tier)}><Icon name="close" /></button>{/if}
            {#each ["name", "min"] as const as part (part)}
              <p class="err" role="alert" id="{uid}-{tier.key}-{part}">{errors[`${tier.key}.${part}`] ?? ""}</p>
            {/each}
          </div>
        {/each}
      </div>
      {#if !free || free.length}
        <form class="add" onsubmit={add}>
          <label for="{uid}-add">{t.settings.newFrom}</label>
          {#if free}<select id="{uid}-add" name="from">{#each free as v (v)}<option value={v}>{start(v)}</option>{/each}</select>
          {:else}<input class="field min" id="{uid}-add" name="from" inputmode="decimal" autocomplete="off" aria-invalid={addError ? "true" : undefined} aria-describedby="{uid}-add-err" oninput={() => (addError = "")} />{/if}
          <button class="btn">{t.settings.add}</button>
          <p class="err" role="alert" id="{uid}-add-err">{addError}</p>
        </form>
      {/if}
      <label class="check">
        <input
          type="checkbox"
          checked={s.joke_tier}
          onclick={(e) => {
            e.preventDefault(); // it changes when Rust has stored it
            set({ joke_tier: !s.joke_tier });
          }} />
        {t.settings.joke(joke.name)}
      </label>
      <button class="btn" onclick={() => resetSure?.show()}>{t.settings.reset}</button>
    </div>
  </div>
</section>

<section class="panel ratings">
  <h2>{t.settings.ratings}</h2>
  <p class="hint">{t.settings.ratingsHint}</p>
  <RatingsPicker origins={Object.keys(t.work.origins)} label={t.settings.ratings} />
</section>

<Confirm bind:this={resetSure} title={t.settings.resetTitle} text={t.settings.resetText} yes={t.settings.reset} onyes={reset} />

<style>
  .list{--from:5em;container-type:inline-size;min-width:0}
  .list.steps{--from:6.6em}
  .tiers{display:grid;grid-template-columns:30px minmax(0,16em) var(--from) max-content 28px;gap:6px 10px;align-items:center}
  .steps .tiers{grid-template-columns:30px minmax(0,16em) var(--from) max-content max-content 28px}
  /* Every row shares the columns of the list, so a wider range in one row moves none of the fields. */
  .tier,.head{display:grid;grid-template-columns:subgrid;grid-column:1/-1;row-gap:4px;align-items:center}
  .ratings{margin-top:calc(16px*var(--space))}
  .ratings .hint{max-width:74ch;margin-bottom:14px}
  .hint{margin:0 0 8px;font-size:.88em;color:var(--dim)}
  .head{font-size:.86em;color:var(--dim)}
  .head :nth-child(3){text-align:center}
  .tier .err{grid-column:2/-1;contain:inline-size} /* a long sentence widens no column */
  /* Not .dot: that one is the global tag dot, hidden when it has no color of its own. */
  .swatch{width:30px;height:30px;padding:0;border:1px solid var(--line);border-radius:5px;background:none;cursor:pointer}
  .swatch::-webkit-color-swatch-wrapper{padding:0}
  .swatch::-webkit-color-swatch{border:0;border-radius:4px}
  .field,select{width:100%;min-width:0}
  .min,.cut,.exact{text-align:center;font-variant-numeric:tabular-nums;white-space:nowrap}
  .cut,.exact{color:var(--dim)}
  .exact{font-size:.88em}
  /* The column is as wide as the widest range (max-content), and every range fills it: one line, read as a legend. */
  .plate{justify-self:stretch}
  .x{grid-column:-2/-1;grid-row:1;display:grid;place-items:center;width:28px;height:28px;padding:0;border:0;border-radius:5px;background:none;color:var(--dim)}
  .x:hover{background:var(--raise);color:var(--ink)}
  .add{display:flex;flex-wrap:wrap;gap:8px 10px;align-items:center;margin-top:12px}
  .add :is(.field,select){width:var(--from)}
  .add .err{flex-basis:100%}
  .check{display:flex;gap:8px;align-items:center;margin-top:10px}
  .check input{accent-color:var(--ink);width:17px;height:17px;margin:0}
  .list>.btn{margin-top:12px}
  /* Two lines for each tier: the name, and under it where it starts and what it covers. */
  @container (max-width:39em){
    .tiers,.steps .tiers{grid-template-columns:30px var(--from) max-content minmax(0,1fr) 28px;column-gap:8px}
    .tier{padding-bottom:8px}
    .head{display:none}
    .name{grid-column:2/-2}
    .min,.cut{grid-column:2}
    .exact{grid-column:4/-1;text-align:left}
  }
</style>
