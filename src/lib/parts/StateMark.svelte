<script lang="ts">
  import { KINDS, statusName, type Verb } from "../library";
  import type { MediaType, Status } from "../types";
  import Icon, { type IconName } from "./Icon.svelte";

  // The status at a glance: each has a color and a drawing of its own, and what is in progress is drawn by what one does with it. `ribbon`: it hangs from the top of a cover, as a bookmark does. Without it, a small square beside the name of the status.
  // It is never the only word on it: what holds it says the status to a screen reader too.
  let { status, type = "all", ribbon = false }: { status: Status; type?: MediaType | "all"; ribbon?: boolean } = $props();
  const DOING: Record<Verb, IconName> = { watch: "play", read: "manga", listen: "audiobook", play: "game" };
  const icon = $derived<IconName>(status === "in_progress" ? DOING[type === "all" ? "watch" : KINDS[type].verb] : status === "planned" ? "clock" : status === "finished" ? "check" : "ban");
</script>

<span class="state {status}" class:ribbon title={statusName(status, type)} aria-hidden="true"><i><Icon name={icon} /></i></span>

<style>
  .state{display:inline-block;flex:none;vertical-align:-.3em}
  i{display:grid;place-items:center;width:1.45em;height:1.45em;border-radius:calc(var(--r)*.35);background:var(--b);color:var(--sign);transition:background-color .3s,color .3s}
  i :global(svg.ic){width:1.05em;height:1.05em;stroke-width:2.4}
  .planned{--b:var(--st-planned);--sign:#fff}
  .in_progress{--b:var(--st-in-progress);--sign:#1d1300}
  .in_progress i :global(svg.ic){stroke-width:2}
  .finished{--b:var(--st-finished);--sign:#fff}
  .dropped{--b:var(--st-dropped);--sign:#fff}
  /* The shadow is of the shape that is left, which a shadow of the cut one would not be. */
  .ribbon{position:absolute;top:0;right:max(9px,calc(var(--r)*.8));filter:drop-shadow(0 1px 2px #000a)}
  .ribbon i{width:clamp(25px,calc(var(--cover)*.18),34px);height:auto;aspect-ratio:25/35;padding-bottom:18%;border-radius:0;clip-path:polygon(0 0,100% 0,100% 100%,50% 82%,0 100%)}
  .ribbon i :global(svg.ic){width:64%;height:auto}
</style>
