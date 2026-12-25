<script lang="ts">
  import { onTypes } from "../library";
  import { toggleMenu } from "../shortcuts";
  import { app, askSources, setSearch } from "../state.svelte";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  let field: HTMLInputElement;

  function onWindowKey(e: KeyboardEvent) {
    // AltGr arrives as Ctrl+Alt, and is how some keyboards type a letter.
    if (!e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== "k") return;
    e.preventDefault();
    field.focus();
    field.select();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.isComposing) return e.repeat || askSources(); // a held key must not send the same search again
    if (e.key !== "Escape" || !app.search.text) return;
    e.preventDefault();
    setSearch("");
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<header>
  <!-- Only without the menu: who hid it by mistake, or uses the mouse, finds the way back where it was. -->
  {#if app.settings.menu_hidden}
    <button class="btn sq show" class:right={app.settings.menu_side === "right"} aria-label={t.showMenu} title={t.withKey(t.showMenu, "Ctrl+S")} onclick={toggleMenu}><Icon name="sidebar" /></button>
  {/if}
  <search class="find">
    <Icon name="search" />
    <input
      id="search-field"
      type="search"
      bind:this={field}
      bind:value={() => app.search.text, setSearch}
      placeholder={t.search.label}
      aria-label={t.search.label}
      aria-keyshortcuts="Control+K"
      autocomplete="off"
      spellcheck="false"
      onkeydown={onKey} />
    <kbd aria-hidden="true">{t.search.keys}</kbd>
    <select bind:value={app.search.type} aria-label={t.search.type}>
      <option value="all">{t.types.all.one}</option>
      {#each onTypes(app.settings) as type (type)}
        <option value={type}>{t.types[type].many}</option>
      {/each}
    </select>
  </search>
</header>

<style>
  header{position:relative;display:flex;justify-content:center;align-items:center;height:var(--top);flex:none;padding:0 26px;border-bottom:1px solid var(--line);background:var(--side)}
  header .show{position:absolute;left:14px}
  header .right{left:auto;right:14px}
  .right :global(svg){transform:scaleX(-1)}
  .find{flex:0 1 620px;min-width:0;display:flex;align-items:center;gap:10px;background:var(--panel);border:1px solid var(--line);border-radius:calc(var(--r)*.9);padding:0 6px 0 14px;height:2.6em;transition:border-color .12s,box-shadow .12s}
  .find:focus-within{border-color:var(--accent);box-shadow:0 0 0 3px color-mix(in srgb,var(--accent) 22%,transparent)}
  .find :global(.ic){color:var(--dim)}
  input{flex:1;min-width:0;border:0;background:none;outline:0;font-size:1.04em;height:100%;text-overflow:ellipsis}
  input::placeholder{color:var(--dim)}
  input::-webkit-search-cancel-button{display:none}
  select{border:0;background:transparent;color:var(--dim);padding:6px 4px 6px 10px;border-left:1px solid var(--line);border-radius:0}
  select:hover{color:var(--ink)}
  option{background:var(--panel);color:var(--ink)}
  @media (max-width:900px){
    header{padding:0 14px;gap:10px}
    header .show{position:static;flex:none}
    .right{order:1}
    .find{margin:0 auto} /* the button stays in the corner */
    kbd{display:none}
  }
</style>
