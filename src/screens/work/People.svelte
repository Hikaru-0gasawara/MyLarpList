<script lang="ts">
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import SectionHead from "../../lib/parts/SectionHead.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { sourceName } from "../../lib/sources";
  import { t } from "../../lib/strings";
  import type { Person, Shown } from "../../lib/types";

  // The cast or the crew, as a row of portraits the size of the covers. `said` words the role: a character is "as …", a job is itself.
  const { title, people, said = (role) => role }: { title: string; people: Shown<Person[]>; said?: (role: string) => string } = $props();
  const initials = (name: string) => name.split(/\s+/).slice(0, 2).map((word) => word[0]).join("").toUpperCase();
</script>

<div>
  <SectionHead {title} via={t.work.via(sourceName(people.source))} />
  <PosterRow label={title} items={people.data} key={(_, i) => i}>
    {#snippet item(person, i, tab)}
      <!-- Not a button, since it opens nothing: it takes the focus so that the arrow keys reach the far end of the row. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="poster" role="group" aria-label={[person.name, person.role && said(person.role)].filter(Boolean).join(", ")} data-i={i} tabindex={tab}>
        <span class="art"><Thumb source={people.source} url={person.photo}><span class="mark" aria-hidden="true">{initials(person.name)}</span></Thumb></span>
        <b>{person.name}</b>
        {#if person.role}<span title={said(person.role)}>{said(person.role)}</span>{/if}
      </div>
    {/snippet}
  </PosterRow>
</div>

<style>
  /* A name is never cut; a role is, at three lines, and its title has it whole. */
  .poster b{-webkit-line-clamp:none;line-clamp:none}
  .mark{display:grid;place-items:center;height:100%;font:600 2.2em/1 var(--num);color:var(--dim)}
</style>
