<script lang="ts">
  import * as api from "../../lib/api";
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import SectionHead from "../../lib/parts/SectionHead.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { sourceName } from "../../lib/sources";
  import { fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Person, Shown } from "../../lib/types";
  import { photoPage } from "../../lib/work";

  // The cast or the crew, as a row of portraits the size of the covers. `said` words the role: a character is "as …", a job is itself.
  const { title, people, said = (role) => role }: { title: string; people: Shown<Person[]>; said?: (role: string) => string } = $props();
  const initials = (name: string) => name.split(/\s+/).slice(0, 2).map((word) => word[0]).join("").toUpperCase();
  const free = $derived(people.data.some((person) => photoPage(person.photo)));
</script>

{#snippet portrait(person: Person)}
  <span class="art"><Thumb source={people.source} url={person.photo}><span class="mark" aria-hidden="true">{initials(person.name)}</span></Thumb></span>
  <b>{person.name}</b>
  {#if person.role}<span title={said(person.role)}>{said(person.role)}</span>{/if}
{/snippet}

<div>
  <SectionHead {title} via={t.work.via(sourceName(people.source === "wikipedia" ? "wikidata" : people.source))} />
  <PosterRow label={title} items={people.data} key={(_, i) => i}>
    {#snippet item(person, i, tab)}
      {@const page = photoPage(person.photo)}
      {@const label = [person.name, person.role && said(person.role)].filter(Boolean).join(", ")}
      {#if page}
        <button class="poster" aria-label={`${label}. ${t.work.photo.open}`} title={t.work.photo.open} data-i={i} tabindex={tab} onclick={() => api.openLink(page).catch(fail)}>{@render portrait(person)}</button>
      {:else}
        <!-- Not a button, since it opens nothing: it takes the focus so that the arrow keys reach the far end of the row. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="poster" role="group" aria-label={label} data-i={i} tabindex={tab}>{@render portrait(person)}</div>
      {/if}
    {/snippet}
  </PosterRow>
  <!-- Their licenses ask for the author: the page of each photo names them. -->
  {#if free}<p>{t.work.photo.credit}</p>{/if}
</div>

<style>
  /* A name is never cut; a role is, at three lines, and its title has it whole. */
  .poster b{-webkit-line-clamp:none;line-clamp:none}
  .mark{display:grid;place-items:center;height:100%;font:600 2.2em/1 var(--num);color:var(--dim)}
  p{margin-top:8px;font-size:.86em;color:var(--dim)}
</style>
