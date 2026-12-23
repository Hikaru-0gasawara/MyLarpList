<script lang="ts">
  import NoPictures from "../../lib/parts/NoPictures.svelte";
  import PersonSheet from "../../lib/parts/PersonSheet.svelte";
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import SectionHead from "../../lib/parts/SectionHead.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { sourceName } from "../../lib/sources";
  import { t } from "../../lib/strings";
  import type { Person, Shown } from "../../lib/types";
  import { photoPage } from "../../lib/work";

  // The cast or the crew, as a row of portraits the size of the covers; each opens who that is. `said` words the role: a character is "as …", a job is itself.
  // `lack`: what to say of the photos, when some are missing.
  const { title, people, said = (role) => role, lack = false }: { title: string; people: Shown<Person[]>; said?: (role: string) => string; lack?: string | false } = $props();
  const free = $derived(people.data.some((person) => photoPage(person.photo)));
  const bare = $derived(people.data.some((person) => !person.photo));
  let sheet = $state<PersonSheet>();
</script>

<div>
  <SectionHead {title} via={t.work.via(sourceName(people.source === "wikipedia" ? "wikidata" : people.source))} />
  {#if lack && bare}<NoPictures text={lack} />{/if}
  <PosterRow label={title} items={people.data} key={(_, i) => i}>
    {#snippet item(person, i, tab)}
      {@const role = person.role && said(person.role)}
      <button class="poster" aria-haspopup="dialog" aria-label={[person.name, role].filter(Boolean).join(", ")} data-i={i} tabindex={tab} onclick={() => sheet?.show({ ...person, role, source: people.source })}>
        <span class="art"><Thumb source={people.source} url={person.photo}><span class="mark" aria-hidden="true">{t.person.initials(person.name)}</span></Thumb></span>
        <b>{person.name}</b>
        {#if role}<span title={role}>{role}</span>{/if}
      </button>
    {/snippet}
  </PosterRow>
  <!-- Their licenses ask for the author: the page of each photo names them, and who that is has the link to it. -->
  {#if free}<p>{t.work.photo.credit}</p>{/if}
</div>
<PersonSheet bind:this={sheet} />

<style>
  /* A name is never cut; a role is, at three lines, and its title has it whole. */
  .poster b{-webkit-line-clamp:none;line-clamp:none}
  .mark{display:grid;place-items:center;height:100%;font:600 2.2em/1 var(--num);color:var(--dim)}
  p{margin-top:8px;font-size:.86em;color:var(--dim)}
</style>
