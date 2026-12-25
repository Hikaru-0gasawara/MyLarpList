<script lang="ts">
  import { untrack } from "svelte";
  import * as api from "../api";
  import { toHex } from "../color";
  import { COLORS, firstSign, ICONS, isDrawing } from "../folders";
  import { ofType, searchWorks } from "../library";
  import { afterClose } from "../motion";
  import { app, dropFolder, inOrder, notify, refreshFolders, sentence, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Folder, MediaType } from "../types";
  import Confirm from "./Confirm.svelte";
  import Cover from "./Cover.svelte";
  import FolderArt from "./FolderArt.svelte";
  import Icon from "./Icon.svelte";

  // The window of a Folder: its name, how it looks and what is in it. Nothing changes until Save: Esc and Cancel leave everything as it was.
  // `type`: where a new one stands. `show` opens it, on a Folder that is there or on a new one.
  let { type }: { type: MediaType | "all" } = $props();
  const x = t.folders;
  const uid = $props.id();
  const MOST = 60; // at a time: a list may have thousands

  let dialog = $state<HTMLDialogElement>();
  let sure = $state<Confirm>();
  let open = $state(false);
  let folder = $state.raw<Folder | null>(null);
  let name = $state("");
  let icon = $state<string | null>(null);
  let color = $state<string | null>(null);
  let own = $state(false); // it wears a picture of the person
  let chosen = $state.raw<{ src: string; bytes: ArrayBuffer } | null>(null);
  let picked = $state.raw<number[]>([]);
  let first = $state.raw<number[]>([]); // the ones that were in it come first, and stay there: a row does not run away from the mouse
  let text = $state("");
  let error = $state("");
  let busy = false;
  let picture = $state<HTMLInputElement>();

  const src = $derived(own ? (chosen?.src ?? (folder?.cover ? api.coverUrl(folder.cover) : null)) : null);
  const all = $derived(ofType(shownWorks(), type));
  const works = $derived.by(() => {
    const found = text.trim() ? searchWorks(all, text, "all") : all;
    return [...found.filter((w) => first.includes(w.id)), ...found.filter((w) => !first.includes(w.id))].slice(0, MOST);
  });
  const inside = $derived(all.filter((w) => picked.includes(w.id)));
  /** The other Folder of this place that a work is in, which it leaves for this one. */
  const elsewhere = (ids: number[]) => app.folders.find((f) => f.id !== folder?.id && (f.media_type ?? "all") === type && ids.includes(f.id));

  export function show(which: Folder | null = null) {
    [folder, name, icon, color, own, chosen, text, error] = [which, which?.name ?? "", which?.icon ?? null, which?.color ?? null, !!which?.cover, null, "", ""];
    first = picked = which ? untrack(() => all).filter((w) => w.folders.includes(which.id)).map((w) => w.id) : [];
    open = true;
    dialog?.showModal();
  }

  async function choose(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = ""; // the same file again is a choice too
    if (!file) return;
    const read = new FileReader();
    read.onload = async () => ([chosen, own, error] = [{ src: read.result as string, bytes: await file.arrayBuffer() }, true, ""]);
    read.onerror = () => (error = x.badPicture);
    read.readAsDataURL(file);
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const look = { name, icon, color };
      // Those of a type that is off are not shown, and stay in it.
      const hidden = folder ? app.works.filter((w) => w.folders.includes(folder!.id) && !all.includes(w)).map((w) => w.id) : [];
      const id = await inOrder(() => api.saveFolder(folder?.id ?? null, type === "all" ? null : type, look, [...picked, ...hidden]));
      folder = { id, media_type: type === "all" ? null : type, cover: folder?.cover ?? null, ...look }; // a picture that is refused leaves it here, to be saved again
      if (own && chosen) await inOrder(() => api.setFolderCover(id, chosen!.bytes));
      else if (!own && folder.cover) await inOrder(() => api.removeFolderCover(id));
      dialog?.close();
    } catch (e) {
      error = sentence(e);
    }
    busy = false;
    await refreshFolders();
  }

  async function remove() {
    const { id, name } = folder!;
    sure?.close();
    try {
      await inOrder(() => api.deleteFolder(id));
    } catch (e) {
      return void (error = sentence(e));
    }
    dialog?.close();
    dropFolder(id);
    await refreshFolders();
    notify(x.deleted(name));
  }
</script>

<dialog bind:this={dialog} aria-labelledby="{uid}-head" onclose={(e) => e.target === e.currentTarget && afterClose(e, () => (open = false))}>
  {#if open}
    <form onsubmit={save}>
      <h2 id="{uid}-head">{folder ? x.edit : x.new}</h2>
      <div class="parts">
        <div class="look">
          <span class="art"><FolderArt {type} {icon} {color} {src} works={inside} /></span>
          <b>{name.trim() || x.unnamed}</b>
          <span class="dim">{t.home.works(inside.length)}</span>
        </div>
        <div class="choices">
          <label class="name"><span class="head">{x.name}</span><input class="field" bind:value={name} maxlength="80" required autocomplete="off" aria-invalid={error ? "true" : undefined} aria-describedby="{uid}-error" /></label>

          <fieldset>
            <legend>{x.cover}</legend>
            <div class="row">
              <label class="way"><input type="radio" name="{uid}-cover" checked={!own} onchange={() => (own = false)} />{x.fromInside}</label>
              <label class="way"><input type="radio" name="{uid}-cover" checked={own} onchange={() => (own = true)} />{x.ownPicture}</label>
              {#if own}<button type="button" class="btn" onclick={() => picture?.click()}><Icon name="photo" />{src ? x.another : x.choose}</button>{/if}
              <input class="sr" type="file" accept="image/png,image/jpeg,image/webp" tabindex="-1" aria-label={x.choose} bind:this={picture} onchange={choose} />
            </div>
          </fieldset>

          <fieldset>
            <legend>{x.color}</legend>
            <div class="row">
              <label class="dab auto" title={x.themeColor}><input class="sr" type="radio" name="{uid}-color" checked={color === null} onchange={() => (color = null)} /><i></i><span class="sr">{x.themeColor}</span></label>
              {#each COLORS as [hex, name] (hex)}
                <label class="dab" title={name} style:--c={hex}><input class="sr" type="radio" name="{uid}-color" checked={color === hex} onchange={() => (color = hex)} /><i></i><span class="sr">{name}</span></label>
              {/each}
              <label class="any">{x.anyColor}<input type="color" value={color ?? toHex(getComputedStyle(document.documentElement).getPropertyValue("--accent")) ?? "#000000"} oninput={(e) => (color = e.currentTarget.value)} /></label>
            </div>
          </fieldset>

          <fieldset>
            <legend>{x.icon}</legend>
            <div class="icons">
              <label class="pick" title={x.typeIcon}><input class="sr" type="radio" name="{uid}-icon" checked={icon === null} onchange={() => (icon = null)} /><Icon name={type === "all" ? "folder" : type} /><span class="sr">{x.typeIcon}</span></label>
              {#each ICONS.filter((i) => i !== (type === "all" ? "folder" : type)) as key (key)}
                <label class="pick" title={x.icons[key]}><input class="sr" type="radio" name="{uid}-icon" checked={icon === key} onchange={() => (icon = key)} /><Icon name={key} /><span class="sr">{x.icons[key]}</span></label>
              {/each}
            </div>
            <label class="sign">{x.emoji}<input class="field" value={icon && !isDrawing(icon) ? icon : ""} maxlength="40" autocomplete="off" title={x.emojiHint} oninput={(e) => ((icon = firstSign(e.currentTarget.value)), (e.currentTarget.value = icon ?? ""))} /></label>
          </fieldset>

          <fieldset>
            <legend>{x.works(picked.length)}</legend>
            <input class="field find" bind:value={text} placeholder={x.find} aria-label={x.find} maxlength="300" autocomplete="off" onkeydown={(e) => e.key === "Enter" && e.preventDefault()} />
            <ul>
              {#each works as w (w.id)}
                {@const there = picked.includes(w.id) ? undefined : elsewhere(w.folders)}
                <li>
                  <label class="work">
                    <input type="checkbox" checked={picked.includes(w.id)} onchange={() => (picked = picked.includes(w.id) ? picked.filter((id) => id !== w.id) : [...picked, w.id])} />
                    <span class="thumb"><Cover work={w} thumb /></span>
                    <span>{w.title}{#if w.year}<span class="dim">, {w.year}</span>{/if}{#if there}<span class="dim there"><Icon name="folder" />{there.name}</span>{/if}</span>
                  </label>
                </li>
              {:else}
                <li class="dim">{x.noWork}</li>
              {/each}
            </ul>
          </fieldset>
        </div>
      </div>
      <p class="err" role="alert" id="{uid}-error">{error}</p>
      <div class="acts">
        {#if folder}<button type="button" class="btn off" onclick={() => sure?.show()}><Icon name="trash" />{x.delete}</button>{/if}
        <button type="button" class="btn" onclick={() => dialog?.close()}>{t.form.cancel}</button>
        <button class="btn main">{folder ? t.form.save : x.create}</button>
      </div>
    </form>
  {/if}
</dialog>
<Confirm bind:this={sure} title={x.deleteTitle(folder?.name ?? "")} text={x.deleteText} yes={x.deleteYes} onyes={remove} />

<style>
  dialog{width:min(58em,calc(100vw - 40px));max-height:calc(100dvh - 40px);padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade)}
  /* The name and the buttons stay in sight, and what is between them scrolls. */
  form{display:grid;grid-template-rows:auto minmax(0,1fr) auto auto;max-height:calc(100dvh - 42px)}
  h2{margin:0;padding:20px 24px 12px}
  .parts{display:grid;grid-template-columns:13em minmax(0,1fr);gap:8px 28px;padding:4px 24px 16px;overflow-y:auto;overscroll-behavior:contain}
  .look{position:sticky;top:6px;align-self:start;display:grid;gap:2px;text-align:center;overflow-wrap:anywhere}
  .look .art{position:relative;display:block;aspect-ratio:2/3;margin-bottom:10px;container-type:inline-size}
  .choices{display:grid;gap:18px;min-width:0}
  fieldset{min-width:0;margin:0;padding:0;border:0}
  legend,.head{display:block;padding:0;margin-bottom:7px;font-weight:600}
  .name .field{width:100%}
  .row{display:flex;flex-wrap:wrap;align-items:center;gap:8px 10px}
  .way{display:flex;align-items:center;gap:8px;min-height:2.3em;margin-right:8px}
  .dab{display:grid;place-items:center;width:2.15em;height:2.15em;border-radius:50%;cursor:pointer}
  .dab i{width:1.6em;height:1.6em;border-radius:50%;background:var(--c);box-shadow:0 0 0 1px color-mix(in srgb,var(--ink) 26%,transparent);transition:scale .3s var(--spring)}
  .auto{--c:var(--accent)}
  .dab:hover i{scale:1.1}
  .dab:has(:checked){box-shadow:0 0 0 2px var(--ink)}
  .any{display:flex;align-items:center;gap:8px;margin-left:6px;color:var(--dim)}
  [type=color]{width:38px;height:30px;padding:2px;border:1px solid var(--line);border-radius:calc(var(--r)*.5);background:var(--panel)}
  .icons{display:grid;grid-template-columns:repeat(auto-fill,minmax(2.7em,1fr));gap:4px}
  .pick{display:grid;place-items:center;height:2.7em;border-radius:calc(var(--r)*.6);background:color-mix(in srgb,var(--ink) 6%,transparent);cursor:pointer;transition:background-color .16s}
  .pick:hover{background:color-mix(in srgb,var(--ink) 14%,transparent)}
  .pick:has(:checked){background:var(--pop);color:var(--on-pop)}
  .pick :global(svg.ic){width:1.4em;height:1.4em}
  :is(.pick,.dab):has(:focus-visible){outline:2px solid var(--accent);outline-offset:2px}
  .sign{display:flex;align-items:center;gap:10px;margin-top:10px;color:var(--dim)}
  .sign .field{width:4em;text-align:center}
  .find{width:100%;margin-bottom:6px}
  ul{list-style:none;margin:0 -8px;padding:0;max-height:16em;overflow-y:auto;overscroll-behavior:contain}
  li.dim{padding:6px 8px}
  .work{display:flex;align-items:center;gap:10px;padding:3px 8px;border-radius:calc(var(--r)*.5)}
  .work:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}
  .work:has(:checked){background:color-mix(in srgb,var(--pop) 16%,transparent)}
  .work>span:last-child{min-width:0;overflow-wrap:anywhere;line-height:1.25}
  .thumb{flex:none;width:26px;height:38px;border-radius:3px;overflow:hidden}
  .there{display:inline-flex;align-items:center;gap:4px;margin-left:10px}
  .there :global(svg.ic){width:1em;height:1em}
  .work input,.way input{flex:none;--check:var(--pop);--check-on:var(--on-pop)}
  .err{min-height:1.4em;margin:0;padding:2px 24px}
  .acts{display:flex;flex-wrap:wrap;justify-content:flex-end;gap:8px;padding:12px 24px;border-top:1px solid var(--line)}
  .off{margin-right:auto}
  @media (forced-colors:active){.dab i{forced-color-adjust:none}:is(.pick,.dab):has(:checked){outline:2px solid CanvasText}:is(.pick,.dab):has(:focus-visible){outline:4px double CanvasText}}
  @media (max-width:720px){.parts{grid-template-columns:minmax(0,1fr)}.look{position:static;justify-self:center;width:9em}}
</style>
