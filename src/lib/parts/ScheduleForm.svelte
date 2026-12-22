<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { localZone, nextOf, zoneName } from "../calendar";
  import { formatTime, parseTime, today } from "../dates";
  import { app, inOrder, notify, sentence, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Rule, Schedule, WorkCard } from "../types";
  import DateInput from "./DateInput.svelte";

  type Linked = Pick<WorkCard, "id" | "title" | "media_type">;
  // `show()` opens it: with a Schedule to change it, without one to make another. `fixed`: the work whose page this is.
  // `onchange`: a Schedule was added, changed, deleted or brought back.
  let { fixed, onchange }: { fixed?: Linked; onchange: () => unknown } = $props();

  const x = t.calendar.form;
  const uid = $props.id();
  const TOKYO = "Asia/Tokyo";
  const REPEATS = Object.entries(x.repeat) as [Rule["repeat"], string][];
  const week = $derived(Array.from({ length: 7 }, (_, i) => (app.settings.week_start + i) % 7));

  let dialog = $state<HTMLDialogElement>();
  let open = $state(false);
  let old = $state.raw<Schedule | null>(null);
  let title = $state("");
  let repeat = $state<Rule["repeat"]>("weekly");
  let weekdays = $state.raw<number[]>([]);
  let everyDays = $state<number | null>(null);
  let time = $state("");
  let zone = $state<string | null>(null); // the one chosen; until then, the one that fits the work
  let starts = $state<string | null>("");
  let ends = $state<string | null>("");
  let until = $state<string | null>("");
  let bad = $state<"title" | "weekdays" | "every" | "starts" | "time" | "ends" | "until" | "">("");
  let error = $state("");
  let busy = $state(false);

  const nameOf = (w: Linked & { year?: number | null }) => x.option(w.title, [t.types[w.media_type].one, w.year].filter(Boolean).join(", "));
  const works = $derived(open && !fixed ? shownWorks() : []);
  // What is chosen from the suggestions, or a title that only one work has.
  const linked = $derived.by((): Linked | null => {
    if (fixed) return fixed;
    const typed = title.trim().toLowerCase();
    const same = works.filter((w) => w.title.toLowerCase() === typed);
    const named = works.filter((w) => nameOf(w).toLowerCase() === typed);
    // Two works may read the same: the one it already has stays.
    return named.find((w) => w.id === old?.work_id) ?? named[0] ?? (same.length === 1 ? same[0] : null);
  });
  const fits = $derived(linked && ["anime", "manga"].includes(linked.media_type) ? TOKYO : localZone());
  const chosen = $derived(zone ?? fits);
  const zones = $derived.by(() => {
    const all = open ? Intl.supportedValuesOf("timeZone") : [];
    const by = new Map<string, string[]>();
    for (const z of all.includes(chosen) ? all : [...all, chosen]) if (z !== TOKYO && z !== localZone()) by.set(z.split("/")[0], [...(by.get(z.split("/")[0]) ?? []), z]);
    return [...by];
  });

  export async function show(schedule: Schedule | null) {
    const now = today();
    const work = shownWorks().find((w) => w.id === schedule?.work_id);
    old = schedule;
    open = true;
    title = work ? nameOf(work) : (schedule?.title ?? "");
    repeat = schedule?.repeat ?? "weekly";
    weekdays = schedule?.weekdays.length ? schedule.weekdays : [new Date(`${now}T00:00:00Z`).getUTCDay()];
    everyDays = schedule?.every_days ?? 7;
    time = schedule?.time ? formatTime(schedule.time, app.settings) : "";
    zone = schedule?.zone ?? null;
    starts = schedule?.starts_on ?? now;
    ends = schedule?.ends_on ?? "";
    until = schedule?.paused_until ?? "";
    bad = error = "";
    await tick(); // its fields are only there while it is open, and the first one gets the focus
    dialog?.showModal();
  }

  const isDay = (day: string | null) => !!day && day >= "1900-01-01" && day <= "2999-12-31";

  /** The first thing that is wrong, with its field. */
  function wrong(): [typeof bad, string] | null {
    if (!fixed && !title.trim()) return ["title", x.noTitle];
    if (repeat === "weekly" && !weekdays.length) return ["weekdays", x.noWeekday];
    if (repeat === "every" && !(Number.isInteger(everyDays) && everyDays! >= 1 && everyDays! <= 365)) return ["every", x.badDays];
    if (!isDay(starts)) return ["starts", x.badDay];
    if (time.trim() && !parseTime(time)) return ["time", x.badTime];
    if (repeat === "once") return null;
    if (ends !== "" && !isDay(ends)) return ["ends", x.badDay];
    if (until !== "" && !isDay(until)) return ["until", x.badDay];
    return null;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    const no = wrong();
    [bad, error] = no ?? ["", ""];
    if (no) return void document.getElementById(`${uid}-${no[0]}`)?.focus();
    const rule: Rule = {
      work_id: linked?.id ?? null, title: linked ? "" : title, repeat, weekdays, every_days: repeat === "every" ? everyDays : null, time: parseTime(time), zone: chosen, starts_on: starts!, ends_on: ends || null,
      paused_on: null, paused_until: null,
    };
    if (until && repeat !== "once") {
      // It keeps its first day while it lasts. A new one starts at the next date, so that what came out earlier today stays.
      const same = old?.paused_until && (old.paused_until > today() || old.paused_until === until);
      rule.paused_on = same ? old!.paused_on : (nextOf(rule)?.day ?? null);
      rule.paused_until = until;
    }
    busy = true;
    try {
      await inOrder(() => (old ? api.saveSchedule(old.id, rule) : api.addSchedule(rule)));
      dialog?.close();
      void onchange();
    } catch (e) {
      error = sentence(e);
    }
    busy = false;
  }

  async function remove() {
    if (busy) return;
    busy = true;
    const gone = old!;
    const name = fixed?.title ?? works.find((w) => w.id === gone.work_id)?.title ?? gone.title;
    try {
      await inOrder(() => api.deleteSchedule(gone.id));
      dialog?.close();
      notify(t.calendar.deleted(name), async () => {
        await inOrder(() => api.addSchedule(gone));
        void onchange();
      });
      void onchange();
    } catch (e) {
      error = sentence(e);
    }
    busy = false;
  }

  function pick(key: Rule["repeat"]) {
    repeat = key;
    // The fields that go away with one date come back empty when nobody could read them.
    ends ??= "";
    until ??= "";
  }
  const toggle = (day: number) => (weekdays = weekdays.includes(day) ? weekdays.filter((d) => d !== day) : [...weekdays, day]);
</script>

<dialog bind:this={dialog} aria-labelledby="{uid}-head" onclose={() => (open = false)}>
  {#if open}
    <form onsubmit={save} novalidate>
      <h2 id="{uid}-head">{old ? x.edit : x.new}</h2>
      {#if fixed}
        <p class="of">{fixed.title}</p>
      {:else}
        <div class="item">
          <label for="{uid}-title">{x.title}</label>
          <input id="{uid}-title" class="field" bind:value={title} list="{uid}-works" required maxlength="300" aria-invalid={bad === "title" || undefined} autocomplete="off" aria-describedby="{uid}-link {uid}-e" />
          <datalist id="{uid}-works">{#each works as w (w.id)}<option value={nameOf(w)}></option>{/each}</datalist>
          <p class="hint" id="{uid}-link">{title.trim() ? (linked ? x.linked : x.loose) : ""}</p>
        </div>
      {/if}

      <div class="item">
        <span id="{uid}-r">{x.repeats}</span>
        <div class="seg" role="group" aria-labelledby="{uid}-r">
          {#each REPEATS as [key, name] (key)}<button type="button" aria-pressed={repeat === key} onclick={() => pick(key)}>{name}</button>{/each}
        </div>
      </div>

      {#if repeat === "weekly"}
        <div class="item">
          <span id="{uid}-w">{x.weekdays}</span>
          <div class="chips" role="group" aria-labelledby="{uid}-w" id="{uid}-weekdays" tabindex="-1">
            {#each week as d (d)}{@const name = t.stats.when.weekdays[d]}<button type="button" class="chip" aria-label={name} aria-pressed={weekdays.includes(d)} onclick={() => toggle(d)}>{name.slice(0, 3)}</button>{/each}
          </div>
        </div>
      {/if}

      <div class="row">
        {#if repeat === "every"}
          <div class="item">
            <label for="{uid}-every">{x.everyDays}</label>
            <input id="{uid}-every" class="field" type="number" min="1" max="365" step="1" bind:value={everyDays} aria-invalid={bad === "every" || undefined} aria-describedby="{uid}-e" />
          </div>
        {/if}
        <div class="item">
          <label for="{uid}-starts">{repeat === "once" ? x.day : x.starts}</label>
          <DateInput future id="{uid}-starts" label={repeat === "once" ? x.day : x.starts} value={starts ?? ""} invalid={bad === "starts"} describedby="{uid}-e" oninput={(d) => (starts = d)} />
        </div>
        <div class="item">
          <label for="{uid}-time">{x.time} <i>({x.optional})</i></label>
          <input id="{uid}-time" class="field" bind:value={time} autocomplete="off" placeholder={formatTime("21:30", app.settings)} aria-invalid={bad === "time" || undefined} aria-describedby="{uid}-th {uid}-e" />
        </div>
      </div>
      {#if time.trim()}
        <div class="item">
          <label for="{uid}-zone">{x.zone}</label>
          <select id="{uid}-zone" bind:value={() => chosen, (z) => (zone = z)}>
            <optgroup label={x.common}>
              <option value={localZone()}>{x.yourZone(zoneName(localZone()))}</option>
              {#if localZone() !== TOKYO}<option value={TOKYO}>{zoneName(TOKYO)}</option>{/if}
            </optgroup>
            {#each zones as [area, names] (area)}
              <optgroup label={area}>{#each names as z (z)}<option value={z}>{zoneName(z)}</option>{/each}</optgroup>
            {/each}
          </select>
        </div>
      {:else}
        <p class="hint" id="{uid}-th">{x.timeHint}</p>
      {/if}

      {#if repeat !== "once"}
        <div class="row">
          <div class="item">
            <label for="{uid}-ends">{x.ends} <i>({x.optional})</i></label>
            <DateInput future id="{uid}-ends" label={x.ends} value={ends ?? ""} invalid={bad === "ends"} describedby="{uid}-e" oninput={(d) => (ends = d)} oncancel={() => (ends ??= "")} />
          </div>
          <div class="item">
            <label for="{uid}-until">{x.pause} <i>({x.optional})</i></label>
            <DateInput future id="{uid}-until" label={x.pause} value={until ?? ""} invalid={bad === "until"} describedby="{uid}-ph {uid}-e" oninput={(d) => (until = d)} oncancel={() => (until ??= "")} />
          </div>
        </div>
        <p class="hint" id="{uid}-ph">{x.pauseHint}</p>
      {/if}

      <p class="err" role="alert" id="{uid}-e">{error}</p>
      <div class="acts">
        {#if old}<button type="button" class="quiet" onclick={remove}>{x.remove}</button>{/if}
        <button type="button" class="btn" onclick={() => dialog?.close()}>{t.form.cancel}</button>
        <button class="btn main">{old ? x.save : x.add}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog{width:min(35em,calc(100vw - 40px));padding:22px 24px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade)}
  dialog::backdrop{background:#0009}
  form{display:grid;grid-template-columns:minmax(0,1fr);gap:14px}
  h2{margin:0}
  .of{margin-top:-10px;color:var(--dim);overflow-wrap:anywhere}
  .item{display:grid;gap:4px;align-content:start;min-width:0}
  .item>label,.item>span{font-size:.86em;color:var(--dim)}
  .item i{font-style:normal}
  .item :is(input,select){width:100%;min-width:0}
  .seg{justify-self:start}
  .row{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,9.5em),1fr));gap:14px}
  .chips{border-radius:99px}
  .hint{margin-top:-6px;font-size:.86em;color:var(--dim)}
  .hint:empty{display:none}
  .item .hint{margin-top:0}
  .acts{display:flex;flex-wrap:wrap;justify-content:flex-end;gap:8px;margin-top:4px}
  .quiet{margin-right:auto;border:0;background:none;padding:4px 8px;margin-left:-8px;border-radius:calc(var(--r)*.5);color:var(--dim)}
  .quiet:hover{color:#e5604f;text-decoration:underline}
</style>
