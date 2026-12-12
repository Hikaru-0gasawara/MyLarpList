<script lang="ts">
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { sourceName } from "../../lib/sources";
  import { t } from "../../lib/strings";
  import type { Person, Shown } from "../../lib/types";

  const { cast }: { cast: Shown<Person[]> } = $props();
  const initials = (name: string) => name.split(/\s+/).slice(0, 2).map((word) => word[0]).join("").toUpperCase();
</script>

<div>
  <div class="head">
    <h2>{t.work.cast}</h2>
    <span class="via">{t.work.ratingVia(sourceName(cast.source))}</span>
  </div>
  <ul>
    {#each cast.data as person, i (i)}
      <li>
        <span class="face"><Thumb source={cast.source} url={person.photo}><span class="mark" aria-hidden="true">{initials(person.name)}</span></Thumb></span>
        <b>{person.name}</b>
        {#if person.role}<span class="dim">{t.work.as(person.role)}</span>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .head{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 12px;margin-bottom:12px}
  .head h2{margin:0}
  .via{font-size:.86em;color:var(--dim)}
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(200px,100%),1fr));gap:12px 18px}
  li{display:grid;grid-template-columns:44px minmax(0,1fr);gap:2px 12px;align-items:center}
  .face{grid-row:1/3;width:44px;height:44px;border-radius:50%;overflow:hidden;background:var(--raise)}
  .mark{display:grid;place-items:center;height:100%;font:600 .95em/1 var(--num);color:var(--dim)}
  b{font-weight:600;line-height:1.25;align-self:end;overflow-wrap:anywhere}
  /* Without a role, the name stands in the middle of the photo. */
  b:last-child{grid-row:1/3;align-self:center}
  li .dim{font-size:.86em;align-self:start;overflow-wrap:anywhere}
</style>
