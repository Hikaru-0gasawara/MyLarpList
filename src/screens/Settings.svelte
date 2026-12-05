<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../lib/api";
  import Confirm from "../lib/parts/Confirm.svelte";
  import { formatScore, parseTyped } from "../lib/score";
  import { app, changeSettings, fail, inOrder, notify, saveAll, sentence, start } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import { glows, inkOn, tierRange } from "../lib/tier";
  import type { ScoreFormat, Settings, Theme, Tier } from "../lib/types";

  type Part = "name" | "min";

  const uid = $props.id();
  const THEMES = Object.entries(t.settings.themes) as [Theme, string][];
  const FORMATS = Object.entries(t.settings.formats) as [ScoreFormat, string][];

  // Everything on screen is what Rust stored: `app.settings` only changes with its answers.
  const s = $derived(app.settings);
  // A letter or a star covers several scores, so with those a cut is written from 0 to 10.
  const cutFormat = $derived(s.score_format === "hundred" || s.score_format === "percent" ? s.score_format : "ten");
  const tiers = $derived(s.tiers.filter((x) => s.joke_tier || x.key !== "six_seven"));
  const joke = $derived(s.tiers.find((x) => x.key === "six_seven")!.name);
  const folder = $derived(s.backup_folder ?? api.backupsDir());

  // By `key.part`: what is typed in a field until it is stored or left, and why it was refused.
  let edits = $state<Record<string, string>>({});
  let errors = $state<Record<string, string>>({});
  let busy = $state(false); // a window of the system is open, or a copy is being made
  let resetSure = $state<Confirm>();
  let restoreSure = $state<Confirm>();
  let restoreButton = $state<HTMLButtonElement>();

  const set = (change: Partial<Settings>) => changeSettings((s) => ({ ...s, ...change })).catch(fail);
  const setTier = (key: string, change: Partial<Tier>) =>
    changeSettings((s) => ({ ...s, tiers: s.tiers.map((x) => (x.key === key ? { ...x, ...change } : x)) }));
  const stored = (tier: Tier, part: Part) => (part === "name" ? tier.name : formatScore(tier.min, cutFormat));

  /** Sends what was typed. A cut that is not a score is refused here, the rest by Rust; the sentence goes next to the field. */
  function commit(key: string, part: Part) {
    const id = `${key}.${part}`;
    const text = edits[id];
    if (text === undefined) return;
    const min = part === "min" ? parseTyped(text, cutFormat) : undefined;
    if (min === null) {
      errors[id] = cutFormat === "ten" ? t.score.invalidTen : t.score.invalidHundred;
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
    if (edits[id] !== text) return; // the person typed again meanwhile
    // The stored value comes back, and the sentence goes with the text it was about.
    if (errors[id] && !seen) fail(errors[id]); // refused just now: the field no longer shows why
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
      input.value = app.settings.tiers.find((x) => x.key === key)!.color; // the picker keeps the color it ended on
    });
  }

  async function reset() {
    resetSure?.close();
    try {
      await inOrder(async () => {
        app.settings = await api.resetTiers();
      });
    } catch (e) {
      fail(e);
    }
  }

  /** One at a time: a window of the system waits for the person, and a copy takes a while. */
  async function run(button: HTMLElement | undefined, act: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    try {
      await act();
    } catch (e) {
      fail(e);
    }
    busy = false;
    await tick();
    if (document.activeElement === document.body) button?.focus(); // a button that is off loses the focus
  }

  const changeFolder = () =>
    inOrder(async () => {
      const answer = await api.pickBackupFolder();
      if (answer) app.settings = answer;
    });

  const backUp = async () => notify(t.settings.backedUp(await inOrder(() => api.backupNow())));

  async function exportList() {
    const path = await inOrder(() => api.exportList());
    if (path) notify(t.settings.exported(path));
  }

  function restore() {
    restoreSure?.close();
    void run(restoreButton, async () => {
      await saveAll(); // the copy made before restoring has the reviews a refused save left behind; refused again, they go anyway
      const copy = await inOrder(async () => {
        const copy = await api.restoreList();
        if (copy) await start(); // in the line: a change clicked meanwhile is made on the restored list, not on the old one
        return copy;
      });
      if (copy) notify(t.settings.restored(copy)); // after: start() clears what was said
    });
  }
</script>

{#snippet field(tier: Tier, part: Part)}
  {@const id = `${tier.key}.${part}`}
  <input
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

<h1>{t.settings.title}</h1>

<section class="panel" aria-labelledby="{uid}-look">
  <h2 id="{uid}-look">{t.settings.appearance}</h2>
  <div class="set">
    <span id="{uid}-theme">{t.settings.theme}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-theme">
      {#each THEMES as [theme, name] (theme)}
        <button aria-pressed={s.theme === theme} onclick={() => set({ theme })}>{name}</button>
      {/each}
    </div>
  </div>
</section>

<section class="panel" aria-labelledby="{uid}-scores">
  <h2 id="{uid}-scores">{t.settings.scores}</h2>
  <div class="set">
    <span id="{uid}-format">{t.settings.format}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-format">
      {#each FORMATS as [format, name] (format)}
        <button aria-pressed={s.score_format === format} onclick={() => set({ score_format: format })}>{name}</button>
      {/each}
    </div>
    <span class="top">{t.settings.tiers}</span>
    <div class="tiers">
      <div class="head" aria-hidden="true"><span></span><span>{t.settings.name}</span><span>{t.settings.from}</span><span>{t.settings.range}</span></div>
      {#each tiers as tier (tier.key)}
        <div class="tier" role="group" aria-label={tier.name}>
          <input type="color" class="dot" value={tier.color} aria-label={t.settings.color} onchange={(e) => setColor(tier.key, e.currentTarget)} />
          {@render field(tier, "name")}
          <!-- Rust keeps these two cuts where they are. -->
          {#if tier.key === "six_seven" || tier.key === "juice"}<span class="cut">{stored(tier, "min")}</span>{:else}{@render field(tier, "min")}{/if}
          <span class="plate s" class:t-cinema={glows(tier)} style:--t={tier.color} style:--tk={inkOn(tier.color)}>{tierRange(tier.key, s)}</span>
          {#each ["name", "min"] as const as part (part)}
            <p class="err" role="alert" id="{uid}-{tier.key}-{part}">{errors[`${tier.key}.${part}`] ?? ""}</p>
          {/each}
        </div>
      {/each}
      <label class="check">
        <input
          type="checkbox"
          checked={s.joke_tier}
          onclick={(e) => {
            e.preventDefault(); // it changes when Rust has stored it
            set({ joke_tier: !s.joke_tier });
          }} />
        {t.settings.joke(joke)}
      </label>
      <button class="btn" onclick={() => resetSure?.show()}>{t.settings.reset}</button>
    </div>
  </div>
</section>

<section class="panel" aria-labelledby="{uid}-backup">
  <h2 id="{uid}-backup">{t.settings.backup}</h2>
  <div class="set">
    <span class="top">{t.settings.folder}</span>
    <div class="folder">
      <p class="path">{folder}</p>
      <p class="dim">{t.settings.daily}</p>
      <div class="acts">
        <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, changeFolder)}>{t.settings.changeFolder}</button>
        <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, backUp)}>{t.settings.backUp}</button>
      </div>
    </div>
    <span>{t.settings.list}</span>
    <div class="acts">
      <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, exportList)}>{t.settings.export}</button>
      <button class="btn" disabled={busy} bind:this={restoreButton} onclick={() => restoreSure?.show()}>{t.settings.restore}</button>
    </div>
  </div>
</section>

<Confirm bind:this={resetSure} title={t.settings.resetTitle} text={t.settings.resetText} yes={t.settings.reset} onyes={reset} />
<Confirm bind:this={restoreSure} title={t.settings.restoreTitle} text={t.settings.restoreText} yes={t.settings.restore} onyes={restore} />

<style>
  h1{margin-bottom:16px}
  .panel+.panel{margin-top:16px}
  h2{font-size:17px;margin:0 0 16px}
  .set{display:grid;grid-template-columns:190px minmax(0,1fr);gap:14px 22px;align-items:center;max-width:820px}
  .set>span{color:var(--dim)}
  .set>.top{align-self:start;padding-top:6px}
  .seg{justify-self:start}

  .tiers{display:grid;grid-template-columns:30px minmax(0,220px) 64px auto;gap:6px 10px;align-items:center}
  /* Every row shares the columns of the list, so a wider range in one row moves none of the fields. */
  .tier,.head{display:grid;grid-template-columns:subgrid;grid-column:1/-1;row-gap:4px;align-items:center}
  .tiers>.check,.tiers>.btn{grid-column:1/-1;justify-self:start}
  .head{font-size:.86em;color:var(--dim)}
  .head :nth-child(3){text-align:center}
  .tier .err{grid-column:2/-1}
  .dot{width:30px;height:30px;padding:0;border:1px solid var(--line);border-radius:5px;background:none;cursor:pointer}
  .dot::-webkit-color-swatch-wrapper{padding:0}
  .dot::-webkit-color-swatch{border:0;border-radius:4px}
  .field{width:100%;min-width:0}
  .min,.cut{text-align:center;font-variant-numeric:tabular-nums}
  .cut{color:var(--dim)}
  .plate{justify-self:start}
  .check{display:flex;gap:8px;align-items:center;margin-top:10px}
  .check input{accent-color:var(--accent);width:17px;height:17px;margin:0}
  .tiers>.btn{margin-top:6px}

  .folder{display:grid;gap:6px;min-width:0}
  .path{overflow-wrap:anywhere;font-weight:600}
  .acts{display:flex;flex-wrap:wrap;gap:8px}
  .folder .acts{margin-top:4px}

  @media (max-width:720px){
    .panel{padding:14px 14px 16px}
    .set{grid-template-columns:minmax(0,1fr);gap:6px}
    .set>span:not(:first-child){margin-top:12px}
    .tiers{grid-template-columns:30px minmax(0,1fr) 58px auto;column-gap:8px}
  }
</style>
