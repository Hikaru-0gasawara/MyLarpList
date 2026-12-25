<script lang="ts">
  import { pop, when } from "../motion";
  import { formatScore, parseTyped } from "../score";
  import { t } from "../strings";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Scorer, Settings } from "../types";

  // A big score, typed right where it stands: a press selects it, and what is typed takes its place. Under it goes its tier, or why what is typed is no score.
  // It stands in a `label`, so that all around it can be pressed too. `to`: the ScoreInput that tries and stores it. `plate`: on a plate of its own, in the color of its tier.
  let { score, settings, to, plate = false }: { score: number | null; settings: Settings; to: Scorer; plate?: boolean } = $props();

  const uid = $props.id();
  const format = $derived(settings.score_format);
  const tier = $derived(tierOf(score, settings));
  let field = $state<HTMLInputElement>();
  let typed = $state<string>(); // only while it is being typed
  let was = ""; // what stood there until then

  const text = $derived(typed ?? (score === null ? "" : formatScore(score, format)));
  /** The score typed, if it is another one: in stars, 98 reads as 4.75, and to type 4.75 over it must not turn it into 95. */
  const read = () => {
    const v = parseTyped(typed ?? "", format);
    return formatScore(v, format) === was ? null : v;
  };
  const refused = $derived(typed?.trim() && parseTyped(typed, format) === null ? { ten: t.score.invalidTen, hundred: t.score.invalidHundred, percent: t.score.invalidHundred, letters: t.score.invalidLetters, stars: t.score.invalidStars }[format] : "");

  function onType(e: Event & { currentTarget: HTMLInputElement }) {
    if (typed === undefined) was = text;
    typed = e.currentTarget.value;
    const v = read();
    if (v === null) to.back();
    else to.trying(v);
  }

  function end(keep = true) {
    if (typed === undefined) return;
    const v = read();
    typed = undefined;
    if (v === null || !keep) to.back();
    else to.save(v);
  }

  // What comes to stand in it, saved or given back, is ready for another one.
  $effect(() => {
    void text;
    if (typed === undefined && document.activeElement === field) field?.select();
  });

  /** The number is pressed as a whole. Only what is being typed takes the caret where it is pressed. */
  function onPress(e: MouseEvent & { currentTarget: HTMLInputElement }) {
    if (typed !== undefined || e.button) return;
    e.preventDefault();
    e.currentTarget.focus();
    e.currentTarget.select();
  }

  function onKey(e: KeyboardEvent) {
    if (typed === undefined) return;
    if (e.key === "Enter" && !refused) end();
    else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      end(false);
    }
  }
</script>

<input
  class={{ long: text.length > 4, plate, l: plate, none: plate && score === null, "t-cinema": plate && glows(tier) }}
  style:--t={plate ? tier?.color : undefined}
  style:--tk={plate && tier ? inkOn(tier.color) : undefined}
  bind:this={field}
  {@attach when(score, pop)}
  value={text}
  placeholder={formatScore(null, format)}
  maxlength="6"
  autocomplete="off"
  spellcheck="false"
  aria-label={t.score.mine}
  aria-invalid={refused ? "true" : undefined}
  aria-describedby={refused ? `${uid}-tier` : undefined}
  onfocus={(e) => e.currentTarget.select()}
  onmousedown={onPress}
  oninput={onType}
  onblur={() => end()}
  onkeydown={onKey} />
<span id="{uid}-tier" role={refused ? "alert" : undefined}>{refused || (tier?.name ?? t.score.none)}</span>

<style>
  /* As wide as what is in it, and never less than its room: a long score is not cut. */
  input{field-sizing:content;min-width:100%;padding:0;border:0;background-color:transparent;color:inherit;font:600 var(--big,33px)/1 var(--num);font-variant-numeric:tabular-nums;text-align:center;cursor:text}
  .plate{display:block;place-items:normal;min-width:0;color:var(--tk,var(--dim));background-color:var(--t,transparent)}
  .plate.none{border:1px dashed var(--line)}
  .long{font-size:calc(var(--big,33px)*.75)}
  input::placeholder{color:inherit;opacity:1}
  input::selection{background:var(--tk,var(--ink));color:var(--t,var(--panel))}
  .plate:hover{box-shadow:inset 0 0 0 2px color-mix(in srgb,currentColor 60%,transparent)}
  @media (forced-colors:active){.plate{border:1px solid}}
</style>
