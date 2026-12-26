<script lang="ts">
  import { coverUrl } from "../api";
  import { placeOf } from "../folders";
  import { openFolder } from "../state.svelte";
  import { t } from "../strings";
  import type { Folder, WorkCard } from "../types";
  import FolderArt from "./FolderArt.svelte";

  // A Folder among the covers of the library, with the works in it. A cover that is held can be let go over it (see StateByHand).
  let { folder, works }: { folder: Folder; works: WorkCard[] } = $props();
</script>

<button class="poster folder" data-folder={folder.id} data-drop="folder:{folder.id}" aria-label={t.folders.card(folder.name, works.length)} onclick={() => openFolder(folder)}>
  <span class="art"><FolderArt type={placeOf(folder)} icon={folder.icon} color={folder.color} src={folder.cover && coverUrl(folder.cover)} {works} /></span>
  <b>{folder.name}</b>
  <span>{t.home.works(works.length)}</span>
</button>

<style>
  /* Its own shape, in place of the one of a cover. */
  .art{container-type:inline-size;overflow:visible!important;border-radius:0!important;background:none!important;box-shadow:none!important}
  .art::after{display:none}
  .folder:global([data-over]) .art{transform:scale(1.07);filter:drop-shadow(0 0 9px var(--pop))}
</style>
