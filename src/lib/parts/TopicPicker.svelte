<script lang="ts">
  import { tick } from "svelte";
  import { fold, sameText } from "../library";
  import { arrive, glide, leave } from "../motion";
  import { say } from "../state.svelte";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // `all`: every topic that exists. One that does not exist can be created here.
  // `words`: what it says. `ordered`: the order of the names means something, so they can be moved.
  // `onopen`: given, the name of a chip is a button that opens it.
  let { topics, all, onchange, onopen, id, words = t.topics, ordered = true }: { topics: string[]; all: string[]; onchange: (topics: string[]) => void; onopen?: (name: string) => void; id?: string; words?: typeof t.topics; ordered?: boolean } = $props();

  const uid = $props.id();
  let field: HTMLInputElement;
  let list: HTMLUListElement;
  let chosen = $state<HTMLUListElement>();
  let text = $state("");
  let open = $state(false);
  let active = $state(-1);

  const name = $derived(text.trim().replace(/\s+/g, " "));
  const already = $derived(topics.some((x) => sameText(x, name)));
  const found = $derived.by(() => {
    const wanted = fold(name);
    const free = all.filter((x) => fold(x).includes(wanted) && !topics.some((y) => sameText(x, y)));
    const starts = (x: string) => fold(x).startsWith(wanted);
    return [...free.filter(starts), ...free.filter((x) => !starts(x))];
  });
  const creates = $derived(name !== "" && !already && !found.some((x) => sameText(x, name)));
  const count = $derived(found.length + (creates ? 1 : 0));
  const shown = $derived(open && count > 0);

  $effect(() => {
    if (shown) (list.children[active] ?? list).scrollIntoView?.({ block: "nearest" });
  });

  function onInput() {
    open = text.trim() !== "";
    active = already ? -1 : 0;
  }

  function add(wanted: string) {
    text = "";
    open = false;
    if (topics.some((x) => sameText(x, wanted))) return say(words.already(wanted));
    onchange([...topics, all.find((x) => sameText(x, wanted)) ?? wanted]);
    say(words.added(wanted));
  }

  /** Adds the suggestion that is marked or, without one, what was typed. */
  function commit() {
    const marked = shown && active >= 0 ? (found[active] ?? name) : name;
    if (marked) add(marked);
  }

  function remove(topic: string) {
    onchange(topics.filter((x) => x !== topic));
    say(words.removed(topic));
    field.focus();
  }

  async function move(topic: string, by: -1 | 1) {
    const to = topics.indexOf(topic) + by;
    if (to < 0 || to >= topics.length) return;
    const next = topics.filter((x) => x !== topic);
    next.splice(to, 0, topic);
    onchange(next);
    say(words.moved(topic, to + 1, next.length));
    await tick();
    chosen?.children[to]?.querySelector("button")?.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault(); // the form must not be saved in the middle of choosing topics
      commit();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const down = e.key === "ArrowDown";
      if (!shown) active = -1;
      open = true;
      if (count) active = down ? (active + 1) % count : (active <= 0 ? count : active) - 1;
    } else if (e.key === "Escape" && (shown || text)) {
      e.preventDefault();
      e.stopPropagation();
      if (shown) open = false;
      else text = "";
    } else if (e.key === "Backspace" && !text && topics.length && !e.repeat) {
      remove(topics[topics.length - 1]);
    }
  }

  function onChipKey(e: KeyboardEvent, topic: string) {
    if (ordered && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      if (e.altKey) return; // Alt+Left goes back
      e.preventDefault();
      move(topic, e.key === "ArrowLeft" ? -1 : 1);
    }
  }

  // Leaving adds nothing: only Enter or a click does. What was typed stays in the field.
  function onLeave(e: FocusEvent & { currentTarget: HTMLElement }) {
    // Still the active element: the person went to another window, and may go on typing later.
    if (document.activeElement === field || e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    open = false;
  }
</script>

<div class="picker" onfocusout={onLeave}>
  {#if topics.length}
    <ul class="chosen" aria-label={words.chosen} bind:this={chosen}>
      {#each topics as topic, i (topic)}
        <li class:card={ordered && i < 3} in:arrive out:leave animate:glide>
          {#if ordered && i > 0}
            <button type="button" aria-label={words.earlier(topic)} title={words.earlier(topic)} onclick={() => move(topic, -1)} onkeydown={(e) => onChipKey(e, topic)}><Icon name="earlier" /></button>
          {/if}
          {#if onopen}<button type="button" class="name" aria-label={words.open(topic)} onclick={() => onopen(topic)}>{topic}</button>{:else}<span>{topic}</span>{/if}
          <button type="button" aria-label={words.remove(topic)} title={words.remove(topic)} onclick={() => remove(topic)} onkeydown={(e) => onChipKey(e, topic)}><Icon name="close" /></button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="box">
    <input
      {id}
      class="field"
      role="combobox"
      aria-label={words.label}
      aria-autocomplete="list"
      aria-expanded={shown}
      aria-controls="{uid}-list"
      aria-activedescendant={shown && active >= 0 ? `${uid}-${active}` : undefined}
      aria-describedby="{uid}-hint"
      placeholder={topics.length ? undefined : words.placeholder}
      autocomplete="off"
      bind:this={field}
      bind:value={text}
      oninput={onInput}
      onclick={() => {
        if (!shown && !text) active = -1;
        open = true;
      }}
      onkeydown={onKey} />
    <!-- The keys are handled in the field, which never loses the focus to this list. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <ul class="list" role="listbox" id="{uid}-list" aria-label={words.suggestions} hidden={!shown} bind:this={list} onmousedown={(e) => e.preventDefault()}>
      {#if shown}
        {#each found as topic, i (topic)}
          <li role="option" id="{uid}-{i}" aria-selected={i === active} onclick={() => add(topic)}>{topic}</li>
        {/each}
        {#if creates}
          <li role="option" id="{uid}-{found.length}" aria-selected={found.length === active} class="new" onclick={() => add(name)}>{words.create(name)}</li>
        {/if}
      {/if}
    </ul>
  </div>
  <p class="hint" id="{uid}-hint">{words.hint}</p>
</div>

<style>
  .picker{display:grid;gap:8px;min-width:0}
  ul{list-style:none;margin:0;padding:0}
  .chosen{display:flex;flex-wrap:wrap;gap:6px}
  .chosen li{display:flex;align-items:center;max-width:100%;border:1px solid var(--line);border-radius:99px;padding:2px 4px;color:var(--dim)}
  /* The three that appear on the card. */
  .chosen .card{background:var(--raise);border-color:var(--dim);color:var(--ink)}
  .chosen span{min-width:0;overflow-wrap:anywhere;padding:1px 2px}
  .chosen li>span:first-child{padding-left:8px}
  .chosen button{display:grid;place-items:center;flex:none;width:22px;height:22px;padding:0;border:0;border-radius:99px;background:none;color:var(--dim)}
  .chosen button:hover{background:var(--raise);color:var(--ink)}
  .chosen .card button:hover{background:var(--line)}
  .chosen .name{display:block;flex:0 1 auto;width:auto;height:auto;min-width:0;overflow-wrap:anywhere;padding:1px 2px 1px 8px;color:inherit;text-align:start}
  .chosen .name:hover{background:none;color:var(--ink);text-decoration:underline}
  .chosen :global(.ic){width:13px;height:13px;stroke-width:2.2}
  .box{position:relative}
  .field{width:100%}
  .list{position:absolute;z-index:3;top:calc(100% + 4px);left:0;right:0;max-height:232px;overflow-y:auto;padding:4px;border:1px solid var(--line);border-radius:calc(var(--r)*.75);background:var(--panel);box-shadow:var(--shade)}
  .list li{padding:6px 10px;border-radius:calc(var(--r)*.5);cursor:pointer;overflow-wrap:anywhere}
  .list li:hover{background:color-mix(in srgb,var(--raise) 60%,transparent)}
  .list [aria-selected=true]{background:var(--raise);box-shadow:inset 3px 0 var(--accent)}
  .new{color:var(--dim)}
  .hint{font-size:.86em;color:var(--dim)}
</style>
