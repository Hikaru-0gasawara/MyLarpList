<script lang="ts">
  import { untrack } from "svelte";
  import { askFirst, isRead, kindOf, narrowsOf } from "../../lib/discover.svelte";
  import { collator, flip } from "../../lib/library";
  import FilterDialog, { type Group } from "../../lib/parts/FilterDialog.svelte";
  import { app, noPicks, type Picks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { MediaType } from "../../lib/types";

  // The one place where Discover is filtered: media types, genres, decades and the order. `types`: those this part has. `lists`: whether it has lists to narrow, or only types.
  let { types, lists, picked, ordered, on, onpick }: { types: MediaType[]; lists: boolean; picked: Picks; ordered: boolean; on: number; onpick: (picks: Picks, ordered: boolean) => unknown } = $props();

  export const focus = () => box?.focus();

  type Order = "popular" | "rating" | "title";
  const x = t.discover;
  const ORDERS: Record<Order, string> = { popular: x.byPopularity, rating: x.byRating, title: x.fromAToZ };
  const DECADES = Array.from({ length: 11 }, (_, i) => Math.floor(new Date().getFullYear() / 10) * 10 - i * 10);
  let box = $state<FilterDialog>();
  let draft = $state.raw(noPicks());
  let order = $state<Order>("popular");
  let open = $state(false);

  // Nothing checked is every type.
  const asked = $derived(types.filter((key) => draft.types.includes(key)));
  const chosen = $derived(asked.length ? asked : types);
  const replies = $derived(chosen.flatMap((key) => app.popular.of[key]?.reply ?? []));
  const topics = $derived([...new Set(replies.flatMap((r) => r.topics ?? []))].sort(collator.compare));
  const dated = $derived(replies.some((r) => r.titles));
  /** What is checked, without what the types that are left do not have. In the order of the window, so that the same choices are the same place. */
  const wanted = $derived<Picks>(lists ? { types: asked, topics: topics.filter((name) => draft.topics.includes(name)), decades: dated ? DECADES.filter((year) => draft.decades.includes(year)) : [], best: order === "rating" && replies.some((r) => r.best) } : { ...noPicks(), types: asked });
  // From A to Z is all of one type, which only a Catalog has.
  const orders = $derived<Order[]>(["popular", ...(replies.some((r) => r.best) ? ["rating" as const] : []), ...(chosen.length === 1 && dated && !wanted.topics.length && !wanted.decades.length ? ["title" as const] : [])]);
  const by = $derived(orders.includes(order) ? order : "popular");

  // The genres are known once the first answer of each type is here.
  $effect(() => {
    if (!open || !lists) return;
    const missing = chosen;
    untrack(() => askFirst(missing));
  });

  const groups = $derived<Group[]>([
    { name: x.type, items: types.map((key) => ({ key, name: t.types[key].many, icon: key })), picked: draft.types, pick: (key) => (draft = { ...draft, types: flip(draft.types, key as MediaType) }) },
    ...(lists && topics.length ? [{ name: x.genre, items: topics.map((key) => ({ key, name: key })), picked: draft.topics, pick: (key: string) => (draft = { ...draft, topics: flip(draft.topics, key) }) }] : []),
    ...(lists && dated ? [{ name: x.decade, items: DECADES.map((year) => ({ key: String(year), name: x.decadeOf(year) })), picked: draft.decades.map(String), pick: (key: string) => (draft = { ...draft, decades: flip(draft.decades, Number(key)) }) }] : []),
    ...(lists && orders.length > 1 ? [{ name: x.order, one: true, items: orders.map((key) => ({ key, name: ORDERS[key] })), picked: [by], pick: (key: string) => (order = key as Order) }] : []),
  ]);

  const hint = $derived.by(() => {
    if (!lists) return "";
    if (!chosen.every(isRead)) return x.asking;
    const names = (of: MediaType[]) => t.and(of.map(kindOf));
    const reached = chosen.filter((key) => narrowsOf(key, wanted).length);
    const unrated = wanted.best && wanted.topics.length ? reached.filter((key) => !narrowsOf(key, wanted).some((n) => n.best)) : [];
    return [!reached.length ? x.onlyNone : reached.length < chosen.length ? x.only(names(reached)) : "", unrated.length ? x.unrated(names(unrated)) : ""].filter(Boolean).join(" ");
  });

  function start() {
    draft = { ...picked, types: picked.types.filter((x) => types.includes(x)) }; // the page of a type may have no list
    order = ordered ? "title" : picked.best ? "rating" : "popular";
    open = true;
  }
  const clear = () => ((draft = noPicks()), (order = "popular"));
  const any = $derived(draft.types.length + draft.topics.length + draft.decades.length > 0 || by !== "popular");
</script>

<FilterDialog bind:this={box} {on} {groups} {hint} onopen={start} onclear={any ? clear : undefined} onapply={() => onpick(wanted, by === "title")} />
