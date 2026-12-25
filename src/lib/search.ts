import { SOURCE_CATALOG, sourceName } from "./sources";
import { t } from "./strings";
import type { MediaType } from "./types";

const once = (list: string[]) => [...new Set(list)];

/** Where the text of a search went, in one sentence, from the rows that answered: a Catalog on this computer, or a live Source. "" when none did. */
export function whereSent(rows: { type: MediaType; source: string; catalog: boolean }[]): string {
  const part = (r: (typeof rows)[number]) => r.catalog && SOURCE_CATALOG.find((x) => x.id === r.source)?.catalogPart;
  const types = (list: typeof rows) => t.and(once(list.map((r) => part(r) || t.types[r.type].many.toLowerCase())));
  const here = rows.filter((r) => r.catalog);
  const live = rows.filter((r) => !r.catalog);
  return [here.length ? t.found.searchedHere(types(here)) : "", live.length ? t.found.sentTo(types(live), t.and(once(live.map((r) => sourceName(r.source))))) : ""].filter(Boolean).join(" ");
}
