// What stands in for Rust in the demo: the commands of src/lib/api.ts over a list in memory. Nothing is stored, and nothing leaves the page.
import { CARD, write, type Item } from "../src/lib/board";
import { today } from "../src/lib/dates";
import { collator, fold, isOf, TYPES } from "../src/lib/library";
import { SOURCE_CATALOG } from "../src/lib/sources";
import { addDays } from "../src/lib/stats";
import { DEFAULTS } from "../src/lib/test-settings";
import type { CalendarDates, Candidate, CollectionCard, Credit, ExternalRating, Folder, Found, JournalDay, JournalEntry, JournalKind, MediaType, Narrow, News, NewWork, Note, Out, OwnCinema, Part, PartUnit, Period, Person, Playing, Queue, Rule, Schedule, Settings, Shown, Status, Tag, Volume, Work, WorkEdit } from "../src/lib/types";
import { cover, portrait, scene, seeded, type Art } from "./covers";
import { cardOf, spentOn, type Event, type Row } from "./row";
import { compute } from "./stats";
import { CINEMAS, CITY, COLLECTIONS, FIRST, FOLDERS, LINKS, MADE, SECOND, TAGS, type Made } from "./works";

/** The name of the only Source there is. */
const SOURCE = "Demo data";
export const DESKTOP_ONLY = "This works only in the desktop app, not in this demo.";
const NOT_FOUND = "That work could not be found. It may have been deleted.";

const now = today();
const day = (from: number) => addDays(now, from);
const clock = () => new Date().toTimeString().slice(0, 8);
const stamp = () => `${today()}T${clock()}`;
const codeOf = (type: string, title: string) => `${type}-${title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")}`;
const madeCode = (m: Made) => codeOf(m.type, m.title);
const byCode = new Map(MADE.map((m) => [madeCode(m), m]));
const shown = <T>(data: T): Shown<T> => ({ source: SOURCE, fetched_on: now, data });
const people = (text = ""): Person[] => text.split(", ").filter(Boolean).map((one) => one.split(" as ")).map(([name, role]) => ({ name, role, photo: `face/${name}` }));
const yearOf = (m: Made) => m.year || Number(day(m.out!).slice(0, 4));

// Pictures.

const shapeOf = (type: MediaType) => (type === "music" || type === "podcast" ? "square" : type === "video" ? "wide" : "tall");
const artOf = (m: Made): Art => ({ title: m.title, by: m.by, art: m.look[0], hue: m.look[1], face: m.look[2] });
const pictures = new Map<string, string>([["own-1.png", scene({ title: "The harbor, from memory", art: "boat", hue: "sand" }, 480, 300)]]);
/** The address of a picture by the name of its file: a cover, a banner, a face, or what the visitor chose. */
export function picture(name: string) {
  const known = pictures.get(name);
  if (known) return known;
  const banner = name.startsWith("banner-");
  const m = byCode.get(banner ? name.slice(7) : name);
  const made = m ? (banner ? scene({ ...artOf(m), title: `${m.title} ` }) : cover(artOf(m), shapeOf(m.type))) : name.startsWith("face/") ? portrait(name.slice(5)) : "";
  pictures.set(name, made);
  return made;
}
/** Keeps a picture that the visitor gives, until the page is closed, and answers its name. */
function keep(photo: BlobPart, type = "image/png") {
  const name = `own-${Date.now()}-${pictures.size}.png`;
  pictures.set(name, URL.createObjectURL(new Blob([photo], { type })));
  return name;
}
const pick = (accept: string) => new Promise<File | null>((end) => {
  const input = Object.assign(document.createElement("input"), { type: "file", accept });
  input.onchange = () => end(input.files?.[0] ?? null);
  input.oncancel = () => end(null);
  input.click();
});

// The works, from what works.ts says of them.

const UNITS: Partial<Record<MediaType, PartUnit>> = { series: "episode", anime: "episode", podcast: "episode", comic: "issue", music: "track", audiobook: "chapter" };
/** Which sites rate each type, and out of how much. The numbers in the demo are not theirs. */
const SITES: Partial<Record<MediaType, [string, 5 | 10 | 100][]>> = {
  movie: [["imdb", 10], ["rotten_tomatoes", 100], ["rotten_tomatoes_audience", 100], ["metacritic", 100], ["letterboxd", 5]],
  series: [["imdb", 10], ["tvmaze", 10], ["rotten_tomatoes", 100], ["rotten_tomatoes_audience", 100]],
  anime: [["myanimelist", 10], ["kitsu", 100]],
  manga: [["myanimelist", 10], ["mangadex", 10]],
  book: [["openlibrary", 5], ["neodb", 10]],
  music: [["metacritic", 100], ["neodb", 10]],
  game: [["metacritic", 100], ["opencritic", 100], ["igdb", 100], ["steam", 100]],
  podcast: [["neodb", 10]],
  board_game: [["boardgamegeek", 10]],
};
const PERCENT = ["rotten_tomatoes", "rotten_tomatoes_audience", "steam", "kitsu"];

function ratingsOf(m: Made): ExternalRating[] {
  const r = seeded(`${madeCode(m)} ratings`);
  return (m.pub === undefined ? [] : (SITES[m.type] ?? [])).map(([origin, out_of]) => {
    const percent = Math.min(99, Math.round(m.pub! + (r() - 0.45) * 9));
    const value = out_of === 100 ? percent : Math.round((percent * out_of) / 10) / 10;
    return { origin, value, out_of, shown: out_of < 100 ? `${value.toFixed(1)}/${out_of}` : PERCENT.includes(origin) ? `${value}%` : `${value}/100`, votes: origin.startsWith("rotten") || origin === "metacritic" ? null : Math.round(10 ** (3 + r() * 2.4)), via: null, fetched_on: now, certified: origin === "rotten_tomatoes" && percent >= 80 };
  });
}

/** The day it came out. */
const startOf = (m: Made) => (m.out !== undefined && !m.kind?.match(/season|volume/) ? day(m.out) : `${yearOf(m)}-${String(1 + Math.floor(seeded(madeCode(m))() * 9)).padStart(2, "0")}-${String(2 + Math.floor(seeded(m.title)() * 26)).padStart(2, "0")}`);

function partsOf(m: Made): Part[] {
  const unit = UNITS[m.type];
  const r = seeded(`${madeCode(m)} parts`);
  const [start, aired] = [startOf(m), unit === "episode" || unit === "issue"];
  const step = unit === "issue" ? 30 : 7;
  const one = (list: string[]) => list[Math.floor(r() * list.length)];
  let left = m.mine?.scored ?? 0;
  const score = () => (left-- > 0 ? Math.max(20, Math.min(100, Math.round((m.mine!.score ?? 80) + (r() - 0.6) * 24))) : null);
  if (m.type === "manga") return Array.from({ length: Math.max(m.mine?.owned ?? 0, m.mine?.scored ?? 0) }, (_, i) => ({ unit: "volume", season: 1, number: i + 1, title: "", aired_on: null, rating: null, source: null, score: score(), review: "", owned: i < (m.mine?.owned ?? 0) }));
  // What goes on without a season has its newest one some days ago.
  const running = m.release === "running" && m.out === undefined && m.parts?.length === 1;
  return !unit ? [] : (m.parts ?? []).flatMap((count, s) => Array.from({ length: count }, (_, i): Part => ({
    unit, season: s + 1, number: i + 1, title: `${one(FIRST)} ${one(SECOND)}`,
    aired_on: !aired ? null : running ? day((i - count) * step + 3) : addDays(start, 364 * s + step * i),
    rating: unit === "episode" && m.pub ? Math.round((m.pub / 10 + (r() - 0.45) * 1.5) * 10) / 10 : null, source: SOURCE, score: score(), review: "", owned: false,
  })));
}

/** The days the volumes came out: every four months, and later in the other countries. */
function volumesOf(m: Made): Volume[] {
  const goes = m.release === "running" ? 1 : 0;
  const first = goes ? day(9 - 122 * m.volumes!) : startOf(m);
  return Array.from({ length: m.volumes! + goes }, (_, i) => {
    const on = (late: number) => (addDays(first, 122 * i + late) < day(200) ? addDays(first, 122 * i + late) : null);
    return { number: i + 1, original: on(0), br: on(410), pt: null, en: on(290) };
  });
}

function workOf(m: Made, id: number): Work {
  const code = madeCode(m);
  const start = startOf(m);
  const weekly = m.type === "anime" && m.release === "running";
  const facts = { start, ...(weekly && { airs: `${start}T23:30`, until: addDays(start, 7 * (m.total! - 1)) }), ...m.facts };
  const role = ({ movie: "Director", series: "Creator", manga: "Author, Artist", book: "Author", comic: "Writer", music: "Artist", audiobook: "Author", board_game: "Designer" } as Partial<Record<MediaType, string>>)[m.type];
  const crew = [...(role ? [{ name: m.by, role, photo: m.type === "music" ? null : `face/${m.by}` }] : []), ...people(m.crew)];
  const cast = people(m.cast);
  const r = seeded(`${code} members`);
  return {
    id, media_type: m.type, anime_film: !!m.film, title: m.title, year: yearOf(m), creator: m.by, synopsis: m.story ?? "", cover: id ? code : null, banner: m.mine?.banner && id ? `banner-${code}` : null,
    status: "planned", score: null, review: "", topics: [...m.topics], tags: [], passes: [{ id: 1, started_on: null, finished_on: null, done: 0, minutes: null }], spent: { minutes: 0, estimated: 0 }, added_on: now,
    total: m.total ?? null, volumes: m.volumes ?? null, article: null, notes: 0, source: SOURCE, codes: [[SOURCE, code]], original_title: m.original ?? null, release: m.release ?? null, latest: m.latest ?? null,
    ratings: ratingsOf(m), fetched_on: now, cast: cast.length ? shown(cast) : null, crew: crew.length ? shown(crew) : null,
    watch: m.watch ? shown({ country: "BR", offers: [...m.watch.map((name) => ({ kind: "stream" as const, name, logo: null })), { kind: "rent", name: "Kiosk 24", logo: null }, { kind: "buy", name: "Kiosk 24", logo: null }] }) : null,
    trailer: null, facts: shown(Object.entries(facts).map(([key, value]) => ({ key, value }))),
    popularity: (m.type === "anime" || m.type === "manga") && m.pub ? shown({ rank: Math.round((100 - m.pub) ** 2.1), members: Math.round(4000 + r() * 90_000 * (m.pub / 60) ** 4) }) : null,
    parts: partsOf(m), listed: m.volumes ? shown(volumesOf(m)) : null, edition: null, volumes_out: [], links: [], theaters_until: m.mine?.theaters !== undefined ? day(m.mine.theaters) : null,
  };
}

/** The hours in which this person has time: some breakfasts, some lunches and most evenings. */
const HOURS = [7, 8, 12, 13, 17, 18, 19, 19, 20, 20, 21, 21, 21, 22, 22, 23];
let nextPass = 1;

/** A work of the list with its days, as if the person had marked each one. */
function lived(m: Made, id: number): Row {
  const mine = m.mine!;
  const r = seeded(`${madeCode(m)} days`);
  const [from, to] = [mine.from ?? 0, mine.to ?? 0];
  // Nothing of today is later than now.
  const at = (ago: number) => {
    const time = `${String(HOURS[Math.floor(r() * HOURS.length)]).padStart(2, "0")}:${String(Math.floor(r() * 60)).padStart(2, "0")}`;
    return ago || time < clock() ? time : "00:20";
  };
  const w = workOf(m, id);
  const events: Event[] = [];
  const done = mine.done ?? (mine.status === "finished" ? (m.total ?? 0) : 0);
  const time = at(to);
  const ended = mine.status === "finished" ? day(-to) : null;
  if (mine.status === "planned") events.push({ kind: "planned", on: day(-from), at: at(from) });
  else {
    const times = m.type === "board_game" || (from === to && mine.status === "finished") ? 0 : Math.min(done, Math.round((from - to) * 0.62) + 1);
    const free = Array.from({ length: Math.max(0, from - to - 1) }, (_, i) => to + 1 + i).map((ago) => [r(), ago]).sort(([a], [b]) => a - b).map(([, ago]) => ago);
    const on = (times > 1 ? [from, ...free.slice(0, times - 2), to] : times ? [to] : []).sort((a, b) => b - a);
    on.forEach((ago, i) => events.push({ kind: "progress", on: day(-ago), at: ago === to ? time : at(ago), done: Math.max(1, Math.round((done * (i + 1)) / on.length)) }));
    // A score of what goes on was given on the way.
    if (mine.score !== undefined) events.push({ kind: "scored", on: day(-(ended || mine.status === "dropped" ? to : Math.round((from + to) / 2))), at: time, score: mine.score });
    if (mine.status === "dropped") events.push({ kind: "dropped", on: day(-to), at: time });
    if (mine.review) events.push({ kind: "reviewed", on: day(-(ended || mine.status === "dropped" ? to : Math.round((from + to) / 2))), at: time });
  }
  const before = (mine.before ?? []).map(([a, b]) => ({ id: nextPass++, started_on: day(-a), finished_on: day(-b), done: m.total ?? done, minutes: null, time: at(b) }));
  Object.assign(w, {
    status: mine.status, score: mine.score ?? null, review: mine.review ?? "", tags: [...(mine.tags ?? [])].sort(), added_on: day(-(mine.before?.[0][0] ?? from) - 2),
    passes: [...before, { id: nextPass++, started_on: mine.status === "planned" ? null : day(-from), finished_on: ended, done, minutes: null, time: ended && time }],
  });
  return { work: w, events, changed: `${day(-(mine.status === "planned" ? from : to))}T${mine.status === "planned" ? events[0].at : time}:00` };
}

/** Everything the demo knows, new at each start. */
function seed() {
  const listed = MADE.filter((m) => m.mine);
  const rows = new Map(listed.map((m, i) => [i + 1, lived(m, i + 1)]));
  const ids = new Map([...rows].map(([id, r]) => [r.work.codes[0][1], id]));
  const id = (name: string) => {
    const [type, ...title] = name.split("/");
    const found = ids.get(codeOf(type, title.join("/")));
    if (!found) throw new Error(`The demo has no ${name}.`);
    return found;
  };
  const links = LINKS.map(([a, b]): [number, number] => [id(a), id(b)]);
  for (const [a, b] of links) (rows.get(a)!.work.links.push(b), rows.get(b)!.work.links.push(a));

  const rule = (more: Partial<Rule>): Rule => ({ work_id: null, title: "", repeat: "weekly", weekdays: [], every_days: null, time: null, zone: Intl.DateTimeFormat().resolvedOptions().timeZone, starts_on: day(-60), ends_on: null, paused_on: null, paused_until: null, ...more });
  const schedules: Schedule[] = [
    rule({ work_id: id("podcast/The Cold Case Kettle"), weekdays: [new Date(`${day(-4)}T00:00:00Z`).getUTCDay()], time: "07:00" }),
    rule({ work_id: id("manga/Lantern Street Exorcists"), weekdays: [0], time: "12:00", zone: "Asia/Tokyo" }),
    rule({ title: "Library books are due", repeat: "every", every_days: 21, starts_on: day(-59) }),
    rule({ title: "Board games at Tomé's", weekdays: [5], time: "20:30" }),
    rule({ work_id: id("book/The Arithmetic of Foxes"), repeat: "once", starts_on: day(10), time: "19:30" }),
  ].map((x, i) => ({ id: i + 1, ...x }));

  const card = (n: number, name: string, x: number, y: number): Item => ({ t: "work", id: n, work: id(name), title: name.split("/")[1], x, y, ...CARD });
  const notes: (Note & { work: number })[] = [
    { work: id("book/The Saltglass Coast"), title: "Who writes the letters?", items: [
      { t: "text", id: 1, x: 50, y: 40, w: 560, h: 44, text: "Who writes the letters?", color: "ink", size: 3 },
      { t: "sticky", id: 2, x: 60, y: 130, w: 250, h: 150, text: "Letter 1: the keeper.\nHe is the only one with a furnace.", color: "yellow", size: 1 },
      { t: "sticky", id: 3, x: 370, y: 160, w: 250, h: 150, text: "Letter 4 is dated BEFORE the storm. So it was not him?", color: "pink", size: 1 },
      { t: "arrow", id: 4, x: 315, y: 205, x2: 365, y2: 225, color: "red", size: 1 },
      { t: "photo", id: 5, x: 700, y: 80, w: 420, h: 262, file: "own-1.png" },
      { t: "text", id: 6, x: 705, y: 352, w: 400, h: 30, text: "The harbor, as I see it in chapter 9", color: "ink", size: 1 },
      { t: "pen", id: 7, pts: [420, 330, 470, 336, 530, 326, 600, 334], color: "red", size: 1 },
    ] as Item[] },
    { work: id("game/Hollow Crown Valley"), title: "Bosses I still owe", items: [
      { t: "sticky", id: 1, x: 60, y: 60, w: 300, h: 190, text: "[x] The Sleeping Knight\n[x] Twin Bells\n[ ] The one under the mill\n[ ] The mill", color: "green", size: 1 },
      { t: "text", id: 2, x: 420, y: 90, w: 420, h: 60, text: "Do not fight the mill at night.", color: "red", size: 2 },
    ] as Item[] },
  ].map((n, i) => ({ id: i + 1, work: n.work, title: n.title, body: write(n.items), changed_at: `${day(-9 - i * 40)}T21:14:00` }));
  for (const n of notes) rows.get(n.work)!.work.notes++;
  const canvases: Note[] = [
    { title: "The Saltglass world", items: [
      { t: "group", id: 1, x: 0, y: 0, w: 660, h: 420, text: "One story, four ways to meet it", color: "blue" },
      card(2, "book/The Saltglass Coast", 40, 80), card(3, "movie/The Saltglass Coast", 370, 80), card(4, "audiobook/The Saltglass Coast", 40, 270), card(5, "game/Saltglass: Tidebound", 370, 270),
      { t: "arrow", id: 6, x: 290, y: 130, x2: 370, y2: 130, from: 2, to: 3, text: "film", color: "blue", size: 1 },
      { t: "arrow", id: 7, x: 165, y: 180, x2: 165, y2: 270, from: 2, to: 4, text: "read aloud", color: "blue", size: 1 },
      { t: "arrow", id: 8, x: 290, y: 170, x2: 370, y2: 280, from: 2, to: 5, text: "40 years before", color: "purple", size: 1 },
      { t: "sticker", id: 9, name: "heart", x: 600, y: -34, w: 76, h: 76 },
      { t: "sticky", id: 10, x: 740, y: 30, w: 250, h: 150, text: "Read the book first. Then the film, then the game. The audiobook is for the second time.", color: "yellow", size: 1 },
      { t: "group", id: 11, x: 740, y: 230, w: 330, h: 320, text: "Same sea, other books", color: "green" },
      card(12, "book/What the Lighthouse Swallowed", 780, 300), card(13, "game/Deep Sea Librarian", 780, 425),
      { t: "sticker", id: 14, name: "question", x: 1030, y: 200, w: 64, h: 64 },
    ] as Item[] },
    { title: "What to watch with friends", items: [
      { t: "group", id: 1, x: 0, y: 0, w: 330, h: 330, text: "They will like it", color: "green" }, card(2, "movie/Last Train to Vermilion", 40, 80), card(3, "movie/The Beekeeper's Alibi", 40, 205),
      { t: "group", id: 4, x: 380, y: 0, w: 330, h: 330, text: "Only if it rains", color: "orange" }, card(5, "movie/House of Nine Keys", 420, 80), card(6, "anime/Orbital Bento Delivery", 420, 205),
      { t: "sticker", id: 7, name: "crown", x: 285, y: -30, w: 70, h: 70 },
    ] as Item[] },
  ].map((n, i) => ({ id: i + 1, title: n.title, body: write(n.items), changed_at: `${day(-3 - i * 20)}T20:02:00` }));

  const collections: CollectionCard[] = COLLECTIONS.map((c, i) => ({ id: i + 1, name: c.name, description: c.description, work_ids: c.works.map(id) }));
  const folders = FOLDERS.map(({ type, name, icon, color, works }, i): Folder & { works: number[] } => ({ id: i + 1, media_type: type, name, icon, color, cover: null, works: works.map(id) }));
  const sequel = MADE.find((m) => m.title === "Lantern Street Exorcists Season 2")!;
  const news: News[] = [
    { id: 1, work_id: id("anime/Lantern Street Exorcists"), said: "The sequel is out", found_on: day(-2), found: foundOf(sequel) },
    { id: 2, work_id: id("series/Harbor Nine"), said: "Season 4 is out", found_on: day(-41), found: null },
  ];
  const settings: Settings = {
    ...DEFAULTS, motion: "on", menu_side: "left", menu_types: DEFAULTS.menu_types.map((x) => ({ ...x, shown: true })), catalogs_offered: SOURCE_CATALOG.map((x) => x.id), cinema_city: CITY,
    home_rows: DEFAULTS.home_rows.map((x) => ({ ...x, shown: true })), source_order: Object.fromEntries(TYPES.map((x) => [x, SOURCE_CATALOG.filter((c) => c.types.includes(x) && c.roles.includes("data") && !c.unavailable).map((c) => c.id)])) as Settings["source_order"],
  };
  const tags: Tag[] = TAGS.map(([name, color]) => ({ name, color }));
  const own: OwnCinema[] = [{ id: 1, name: "The sheet on Lena's wall", country: "BR", city: null, works: [id("movie/Every Door in the City")] }];
  return { rows, links, schedules, notes, canvases, collections, folders, news, settings, tags, own, queue: null as Queue | null, off: new Set<string>(), hidden: [] as Found[], next: 1000 };
}

/** A work as a Source would give it in a list. */
const foundOf = (m: Made): Found => ({ source: SOURCE, code: madeCode(m), media_type: m.type, title: m.title, year: yearOf(m), creator: m.by, thumb: madeCode(m), adult: false, anime_like: !!m.film, topics: m.topics, on: m.out === undefined ? null : day(m.out) });
const outOf = (m: Made): Out => {
  const weekly = m.type === "anime" && !m.film && m.release === "running";
  return { ...foundOf(m), kind: "work", part: null, at: null, airs: weekly ? `${day(m.out!)}T23:30` : null, until: weekly ? day(m.out! + 7 * (m.total! - 1)) : null, original: m.original ?? null };
};

export function backend() {
  const db = seed();
  const row = (id: number) => {
    const found = db.rows.get(id);
    if (!found) throw NOT_FOUND;
    return found;
  };
  const sameText = (a: string, b: string) => fold(a.trim()) === fold(b.trim());
  const idOf = (code: string) => [...db.rows.values()].find((r) => r.work.codes.some(([, c]) => c === code))?.work.id;
  const read = (id: number) => ({ ...row(id).work, spent: spentOn(row(id), db.settings) });
  /** Changes a work, and answers it as the program does. */
  const change = (id: number, how: (w: Row["work"], r: Row) => void) => {
    const r = row(id);
    how(r.work, r);
    r.changed = stamp();
    return read(id);
  };
  /** One event of a kind a day: the last one stands. */
  const log = (r: Row, kind: JournalKind, more: Partial<Event> = {}) => {
    r.events = r.events.filter((e) => e.kind !== kind || e.on !== today());
    r.events.push({ kind, on: today(), at: clock().slice(0, 5), ...more });
  };
  const cards = () => [...db.rows.values()].sort((a, b) => b.changed.localeCompare(a.changed) || b.work.id - a.work.id).map((r) => cardOf(r, db.folders.filter((f) => f.works.includes(r.work.id)).map((f) => f.id)));
  const start = (w: Row["work"]) => void (w.passes.at(-1)!.started_on ??= today());
  const status = (w: Row["work"], r: Row, to: Status) => {
    const p = w.passes.at(-1)!;
    w.status = to;
    if (to === "in_progress") start(w);
    if (to === "finished" && !p.finished_on) Object.assign(p, { finished_on: today(), time: clock().slice(0, 5), done: w.total ?? p.done });
    if (to === "planned" || to === "dropped") log(r, to);
  };
  type Place = { unit: PartUnit; season: number; number: number };
  const partAt = (w: Work, { unit, season, number }: Place) => {
    let found = w.parts.find((p) => p.unit === unit && p.season === season && p.number === number);
    if (!found) w.parts.push((found = { unit, season, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: false }));
    w.parts.sort((a, b) => a.season - b.season || a.number - b.number);
    return found;
  };
  const insert = (work: Work, planned = true) => {
    const id = db.next++;
    const r: Row = { work: { ...work, id, passes: [{ ...work.passes[0], id: db.next++ }], added_on: today() }, changed: stamp(), events: [] };
    if (planned) log(r, "planned");
    db.rows.set(id, r);
    return r;
  };
  const one = <T extends { id: number }>(all: T[], id: number) => {
    const found = all.find((x) => x.id === id);
    if (!found) throw "That could not be found. It may have been deleted.";
    return found;
  };
  const without = <T extends { id: number }>(all: T[], id: number) => (one(all, id), all.filter((x) => x.id !== id));
  const written = (title: string, body: string): Note => ({ id: db.next++, title, body, changed_at: stamp() });
  const plain = ({ id, title, body, changed_at }: Note): Note => ({ id, title, body, changed_at });
  const found = (type: MediaType, wanted: (m: Made) => boolean) => MADE.filter((m) => m.type === type && wanted(m));
  const asked = () => stamp();

  return {
    boot: () => ({ problem: null, backup_problem: null, covers_dir: "covers", version: "demo" }),
    list_works: cards,
    get_work: ({ id }: { id: number }) => read(id),
    create_work: ({ new: x }: { new: NewWork }) => {
      if (!x.title.trim()) throw "A work needs a title.";
      const blank: Made = { type: x.media_type, title: x.title.trim(), year: x.year ?? 1, by: x.creator, look: ["moon", "dusk"], topics: x.topics, story: x.synopsis };
      const r = insert({ ...workOf(blank, 0), year: x.year, source: null, codes: [], facts: null, crew: null, fetched_on: null }, x.status === "planned");
      if (x.status !== "planned") status(r.work, r, x.status);
      if (x.status === "finished" && !x.finished_now) Object.assign(r.work.passes[0], { finished_on: x.finished_on, time: null });
      return read(r.work.id);
    },
    edit_work: ({ id, edit }: { id: number; edit: WorkEdit }) => change(id, (w) => Object.assign(w, edit)),
    delete_work: ({ id }: { id: number }) => {
      row(id);
      db.rows.delete(id);
      for (const r of db.rows.values()) r.work.links = r.work.links.filter((x) => x !== id);
      for (const c of db.collections) c.work_ids = c.work_ids.filter((x) => x !== id);
      for (const f of db.folders) f.works = f.works.filter((x) => x !== id);
      for (const c of db.own) c.works = c.works.filter((x) => x !== id);
      db.links = db.links.filter((x) => !x.includes(id));
      db.news = db.news.filter((x) => x.work_id !== id);
      db.schedules = db.schedules.filter((x) => x.work_id !== id);
    },
    set_status: ({ id, status: to }: { id: number; status: Status }) => change(id, (w, r) => status(w, r, to)),
    start_again: ({ id }: { id: number }) => change(id, (w) => {
      w.status = "in_progress";
      w.passes.push({ id: db.next++, started_on: today(), finished_on: null, done: 0, minutes: null });
    }),
    set_progress: ({ id, done }: { id: number; done: number }) => {
      const { total } = row(id).work;
      if (total !== null && done > total) throw `There are only ${total}.`;
      return change(id, (w, r) => {
        if (w.status === "planned") status(w, r, "in_progress");
        w.passes.at(-1)!.done = done;
        log(r, "progress", { done });
        const marks = r.events.filter((e) => e.kind === "progress");
        // Back where the day before ended, so nothing was done today.
        if ((marks.at(-2)?.done ?? 0) === done) r.events = r.events.filter((e) => e !== marks.at(-1));
      });
    },
    set_total: ({ id, total }: { id: number; total: number | null }) => change(id, (w) => (w.total = total)),
    set_pass_dates: ({ id, passId, startedOn, finishedOn }: { id: number; passId: number; startedOn: string | null; finishedOn: string | null }) => {
      if (startedOn && finishedOn && finishedOn < startedOn) throw "The last day cannot be before the first one.";
      return change(id, (w) => Object.assign(one(w.passes, passId), { started_on: startedOn, finished_on: finishedOn, time: null }));
    },
    set_pass_minutes: ({ id, passId, minutes }: { id: number; passId: number; minutes: number | null }) => change(id, (w) => (one(w.passes, passId).minutes = minutes)),
    set_theaters_until: ({ id, until }: { id: number; until: string | null }) => change(id, (w) => (w.theaters_until = until)),
    set_score: ({ id, score }: { id: number; score: number | null }) => change(id, (w, r) => {
      w.score = score;
      if (score !== null) log(r, "scored", { score });
      else r.events = r.events.filter((e) => e.kind !== "scored" || e.on !== today());
    }),
    set_review: ({ id, review }: { id: number; review: string }) => change(id, (w, r) => {
      w.review = review;
      if (review.trim()) log(r, "reviewed");
    }),
    set_part_score: ({ id, at, score }: { id: number; at: Place; score: number | null }) => change(id, (w) => (partAt(w, at).score = score)),
    set_part_review: ({ id, at, review }: { id: number; at: Place; review: string }) => change(id, (w) => (partAt(w, at).review = review)),
    set_part_count: ({ id, unit, season, count }: { id: number; unit: PartUnit; season: number; count: number }) => change(id, (w) => {
      w.parts = w.parts.filter((p) => p.unit !== unit || p.season !== season || p.number <= count);
      for (let number = 1; number <= count; number++) partAt(w, { unit, season, number });
    }),
    set_owned: ({ id, numbers, owned }: { id: number; numbers: number[]; owned: boolean }) => change(id, (w) => numbers.forEach((number) => (partAt(w, { unit: "volume", season: 1, number }).owned = owned))),
    follow_edition: ({ id, edition, count }: { id: number; edition: NonNullable<Work["edition"]>; count: number | null }) => change(id, (w) => {
      w.edition = edition;
      if (count !== null) w.volumes_out = [...w.volumes_out.filter(([e]) => e !== edition), ...(count ? [[edition, count] as [typeof edition, number]] : [])];
    }),
    set_link: ({ id, other, linked }: { id: number; other: number; linked: boolean }) => {
      db.links = db.links.filter(([a, b]) => !(a === id && b === other) && !(a === other && b === id));
      if (linked) db.links.push([id, other]);
      for (const [a, b] of [[id, other], [other, id]]) row(a).work.links = [...row(a).work.links.filter((x) => x !== b), ...(linked ? [b] : [])];
      return read(id);
    },
    set_tags: ({ id, tags }: { id: number; tags: string[] }) => {
      const names = [...new Set(tags.map((x) => x.trim()).filter(Boolean))].map((name) => db.tags.find((x) => sameText(x.name, name))?.name ?? (db.tags.push({ name, color: null }), name));
      return change(id, (w) => (w.tags = names.sort(collator.compare)));
    },
    pick_picture: async ({ id, which }: { id: number; which: "cover" | "banner" }) => {
      const file = await pick("image/png,image/jpeg,image/webp");
      return file && change(id, (w) => (w[which] = keep(file, file.type)));
    },
    remove_picture: ({ id, which }: { id: number; which: "cover" | "banner" }) => change(id, (w) => (w[which] = null)),
    sync_work: () => "Up to date. In the desktop app, this asks the Sources.",

    list_tags: () => [...db.tags].sort((a, b) => collator.compare(a.name, b.name)),
    set_tag_color: ({ name, color }: Tag) => void (db.tags.find((x) => x.name === name)!.color = color),
    rename_tag: ({ old, new: to }: { old: string; new: string }) => {
      if (!to.trim()) throw "A tag needs a name.";
      if (db.tags.some((x) => x.name !== old && sameText(x.name, to))) throw "Another tag already has that name.";
      db.tags.find((x) => x.name === old)!.name = to.trim();
      for (const { work } of db.rows.values()) work.tags = work.tags.map((x) => (x === old ? to.trim() : x));
    },
    delete_tag: ({ name }: { name: string }) => {
      db.tags = db.tags.filter((x) => x.name !== name);
      for (const { work } of db.rows.values()) work.tags = work.tags.filter((x) => x !== name);
    },
    list_topics: () => [...new Set(MADE.flatMap((m) => m.topics).concat([...db.rows.values()].flatMap((r) => r.work.topics)))].sort(collator.compare),

    list_folders: () => db.folders.map(({ works: _, ...f }) => f).sort((a, b) => collator.compare(a.name, b.name)),
    save_folder: ({ id, mediaType, look, works }: { id: number | null; mediaType: MediaType | null; look: Pick<Folder, "name" | "icon" | "color">; works: number[] }) => {
      if (!look.name.trim()) throw "A folder needs a name.";
      const f = id === null ? { id: db.next++, media_type: mediaType, cover: null, works: [], ...look } : one(db.folders, id);
      if (id === null) db.folders.push(f);
      Object.assign(f, look, { works });
      for (const other of db.folders) if (other !== f && other.media_type === f.media_type) other.works = other.works.filter((x) => !works.includes(x));
      return f.id;
    },
    put_in_folder: ({ id, workId, on }: { id: number; workId: number; on: boolean }) => {
      const f = one(db.folders, id);
      for (const other of db.folders) if (other.media_type === f.media_type) other.works = other.works.filter((x) => x !== workId);
      if (on) f.works.push(workId);
    },
    delete_folder: ({ id }: { id: number }) => void (db.folders = without(db.folders, id)),
    set_folder_cover: (photo: ArrayBuffer, headers: Record<string, string>) => void (one(db.folders, Number(headers.folder)).cover = keep(photo)),
    remove_folder_cover: ({ id }: { id: number }) => void (one(db.folders, id).cover = null),

    list_collections: () => db.collections,
    get_collection: ({ id }: { id: number }) => one(db.collections, id),
    create_collection: ({ name, description }: { name: string; description: string }) => {
      if (!name.trim()) throw "A collection needs a name.";
      db.collections.unshift({ id: db.next++, name: name.trim(), description, work_ids: [] });
      return db.collections[0].id;
    },
    edit_collection: ({ id, name, description }: { id: number; name: string; description: string }) => {
      if (!name.trim()) throw "A collection needs a name.";
      Object.assign(one(db.collections, id), { name: name.trim(), description });
    },
    delete_collection: ({ id }: { id: number }) => void (db.collections = without(db.collections, id)),
    add_to_collection: ({ id, workId }: { id: number; workId: number }) => {
      const c = one(db.collections, id);
      if (!c.work_ids.includes(workId)) c.work_ids.push(workId);
    },
    remove_from_collection: ({ id, workId }: { id: number; workId: number }) => {
      const c = one(db.collections, id);
      c.work_ids = c.work_ids.filter((x) => x !== workId);
    },
    move_in_collection: ({ id, workId, index }: { id: number; workId: number; index: number }) => {
      const c = one(db.collections, id);
      const rest = c.work_ids.filter((x) => x !== workId);
      c.work_ids = [...rest.slice(0, index), workId, ...rest.slice(index)];
    },
    collections_of_work: ({ workId }: { workId: number }) => db.collections.filter((c) => c.work_ids.includes(workId)).map((c): [number, string] => [c.id, c.name]).sort(([, a], [, b]) => collator.compare(a, b)),

    list_notes: ({ workId }: { workId: number }) => db.notes.filter((n) => n.work === workId).map(plain).sort((a, b) => b.changed_at.localeCompare(a.changed_at)),
    add_note: ({ workId, title, body }: { workId: number; title: string; body: string }) => {
      row(workId).work.notes++;
      db.notes.push({ ...written(title, body), work: workId });
      return plain(db.notes.at(-1)!);
    },
    save_note: ({ id, title, body }: { id: number; title: string; body: string }) => plain(Object.assign(one(db.notes, id), { title, body, changed_at: stamp() })),
    delete_note: ({ workId, id }: { workId: number; id: number }) => {
      const n = one(db.notes, id);
      db.notes = without(db.notes, id);
      row(workId).work.notes--;
      return plain(n);
    },
    add_photo: (photo: ArrayBuffer) => keep(photo),
    list_canvases: () => db.canvases.map((c) => ({ id: c.id, title: c.title, work_ids: [...new Set((c.body ? (JSON.parse(c.body).items as Item[]) : []).flatMap((i) => (i.t === "work" && i.work && db.rows.has(i.work) ? [i.work] : [])))] })),
    open_canvas: ({ id }: { id: number }) => {
      const c = one(db.canvases, id);
      db.canvases = [c, ...without(db.canvases, id)];
      return c;
    },
    add_canvas: ({ title, body }: { title: string; body: string }) => {
      db.canvases.unshift(written(title, body));
      return db.canvases[0];
    },
    save_canvas: ({ id, title, body }: { id: number; title: string; body: string }) => Object.assign(one(db.canvases, id), { title, body, changed_at: stamp() }),
    delete_canvas: ({ id }: { id: number }) => {
      const c = one(db.canvases, id);
      db.canvases = without(db.canvases, id);
      return c;
    },

    journal_page: ({ types, until, days }: { types: MediaType[]; until: string | null; days: number }) => {
      const TICKETS: JournalKind[] = ["finished", "dropped", "scored", "reviewed"];
      const by = new Map<string, JournalEntry[]>();
      for (const { work: w, events } of db.rows.values()) {
        if (!isOf(w, ...types)) continue;
        const all: Event[] = [...events, ...w.passes.flatMap((p) => (p.finished_on ? [{ kind: "finished" as const, on: p.finished_on, at: p.time ?? null }] : []))];
        const reviewed = all.filter((e) => e.kind === "reviewed").map((e) => e.on).sort().at(-1);
        for (const on of new Set(all.map((e) => e.on))) {
          if ((until && on > until) || db.off.has(`${w.id}/${on}`)) continue;
          const mine = all.filter((e) => e.on === on);
          const kinds = TICKETS.filter((k) => mine.some((e) => e.kind === k));
          const scores = all.filter((e) => e.kind === "scored" && e.on <= on).sort((a, b) => a.on.localeCompare(b.on));
          const entry: JournalEntry = {
            work_id: w.id, title: w.title, media_type: w.media_type, cover: w.cover, total: w.total, ticket: kinds.length > 0,
            kinds: kinds.length ? kinds : [mine.some((e) => e.kind === "progress") ? "progress" : "planned"],
            score: kinds.length ? (scores.at(-1)?.score ?? w.score) : null, done: mine.find((e) => e.kind === "progress")?.done ?? null,
            at: mine.map((e) => e.at).filter((x) => x !== null).sort().at(-1) ?? null, review: reviewed === on && w.review.trim() ? w.review.slice(0, 280) : null,
          };
          by.set(on, [...(by.get(on) ?? []), entry]);
        }
      }
      return [...by].sort(([a], [b]) => b.localeCompare(a)).slice(0, days).map(([on, entries]): JournalDay => ({ day: on, entries: entries.sort((a, b) => (b.at ?? "").localeCompare(a.at ?? "") || collator.compare(a.title, b.title)) }));
    },
    hide_journal_entry: ({ workId, day: on }: { workId: number; day: string }) => void db.off.add(`${workId}/${on}`),
    get_stats: ({ types, period }: { types: MediaType[]; period: Period }) => compute([...db.rows.values()], new Map(cards().map((c) => [c.id, c])), types, period, today(), db.settings, db.links),
    works_of_person: ({ name }: { name: string }) => [...db.rows.values()].flatMap(({ work: w }): Credit[] => {
      const of = (all: Shown<Person[]> | null) => all?.data.find((p) => sameText(p.name, name));
      const [crew, cast] = [of(w.crew), of(w.cast)];
      return crew ? [{ id: w.id, role: crew.role, cast: false }] : cast ? [{ id: w.id, role: cast.role, cast: true }] : sameText(w.creator, name) ? [{ id: w.id, role: "", cast: false }] : [];
    }),

    get_calendar: ({ from, to, workId }: { from: string; to: string; workId: number | null }): CalendarDates => {
      const works = [...db.rows.values()].map((r) => r.work).filter((w) => w.status !== "dropped" && (workId === null || w.id === workId));
      const fact = (w: Work, key: string) => w.facts?.data.find((f) => f.key === key)?.value ?? null;
      const [a, b] = [addDays(from, -2), addDays(to, 2)];
      const inside = (on: string | null): on is string => !!on && on >= a && on <= b;
      return {
        schedules: db.schedules.filter((x) => workId === null || x.work_id === workId),
        parts: works.filter((w) => !fact(w, "airs")).flatMap((w) => w.parts.flatMap(({ unit, season, number, aired_on, source }) => (source && inside(aired_on) ? [{ work_id: w.id, unit, season, number, on: aired_on, at: null, source }] : []))),
        releases: works.flatMap((w) => (inside(fact(w, "start")) ? [{ work_id: w.id, on: fact(w, "start")!, source: SOURCE }] : [])),
        airing: works.flatMap((w) => (w.release === "running" && fact(w, "airs") ? [{ work_id: w.id, airs: fact(w, "airs")!, until: fact(w, "until"), source: SOURCE }] : [])),
        theaters: works.flatMap((w) => (w.theaters_until && w.theaters_until >= from && w.theaters_until <= to ? [{ work_id: w.id, on: w.theaters_until }] : [])),
      };
    },
    add_schedule: ({ rule }: { rule: Rule }) => {
      db.schedules.push({ ...rule, id: db.next++, paused_on: rule.paused_until ? (rule.paused_on ?? today()) : null });
      return db.schedules.at(-1);
    },
    save_schedule: ({ id, rule }: { id: number; rule: Rule }) => Object.assign(one(db.schedules, id), rule, { paused_on: rule.paused_until ? (rule.paused_on ?? today()) : null }),
    delete_schedule: ({ id }: { id: number }) => void (db.schedules = without(db.schedules, id)),

    get_settings: () => db.settings,
    save_settings: ({ settings }: { settings: Settings }) => (db.settings = settings),
    reset_tiers: () => (db.settings = { ...db.settings, tiers: DEFAULTS.tiers }),
    sources_state: () => SOURCE_CATALOG.filter((x) => x.roles.includes("data") && !x.unavailable).map((x) => ({ id: x.id, types: x.types, needs_key: x.connect === "key", key_saved: true, on: !db.settings.sources_off.includes(x.id), checked_at: null, problem: null, auth_failed: false })),
    catalogs_state: () => [],
    import_state: () => null,
    import_close: () => {},
    open_link: ({ url }: { url: string }) => void window.open(url, "_blank", "noopener"),

    search_sources: ({ mediaType, text, skip }: { mediaType: MediaType; text: string; skip: string[] }) => {
      if (skip.includes(SOURCE)) return { source: null, catalog: false, found: [], in_list: [], more: false, asked: [] };
      const all = found(mediaType, (m) => fold([m.title, m.original ?? "", m.by, ...m.topics].join("\n")).includes(fold(text.trim())));
      const listed = all.map((m) => idOf(madeCode(m)));
      return { source: SOURCE, catalog: false, found: all.filter((_, i) => !listed[i]).map(foundOf), in_list: listed.filter((x) => x !== undefined), more: false, asked: [SOURCE] };
    },
    discover: ({ mediaType, page, filter }: { mediaType: MediaType; page: number; filter: Partial<Narrow> }) => {
      const all = page > 1 ? [] : found(mediaType, (m) => (m.release !== "upcoming" || !filter.best) && (!filter.topic || m.topics.includes(filter.topic)) && (!filter.decade || Math.floor(yearOf(m) / 10) * 10 === filter.decade));
      const known = (m: Made) => seeded(`${madeCode(m)} known`)() + (m.pub ?? 0) / 60;
      return { source: SOURCE, catalog: false, found: all.sort((a, b) => (filter.best ? (b.pub ?? 0) - (a.pub ?? 0) : known(b) - known(a))).map(foundOf), more: false, titles: null, topics: [...new Set(found(mediaType, () => true).flatMap((m) => m.topics))].sort(), best: true, problem: null };
    },
    suggested: ({ mediaType, liked }: { mediaType: MediaType; liked: number[] }) => ({
      asked_at: asked(), problem: null,
      found: found(mediaType, (m) => !idOf(madeCode(m)) && m.release !== "upcoming").map((m): Candidate => ({ ...foundOf(m), because: liked.filter((id) => db.rows.get(id)?.work.topics.filter((x) => m.topics.includes(x)).length! >= 2) })),
    }),
    releases: ({ mediaType }: { mediaType: MediaType }) => {
      const near = found(mediaType, (m) => m.out !== undefined && m.out > -100 && !m.kind?.match(/season|volume/)).sort((a, b) => Math.abs(a.out!) - Math.abs(b.out!));
      return { asked_at: asked(), problem: null, lists: [{ kind: "new", source: SOURCE, found: near.filter((m) => m.out! <= 0).map(foundOf) }, { kind: "soon", source: SOURCE, found: near.filter((m) => m.out! > 0).map(foundOf) }].filter((x) => x.found.length) };
    },
    released: ({ mediaType, from, to }: { mediaType: MediaType; from: string; to: string }) => {
      const inside = (o: Out) => o.on! >= from && o.on! <= to;
      const works = found(mediaType, (m) => m.out !== undefined).map((m) => ({ ...outOf(m), kind: m.kind === "season" ? "season" : "work", part: m.part ?? null }));
      // The next volume of what goes on.
      const volumes = mediaType === "manga" ? found("manga", (m) => m.release === "running").map((m): Out => ({ ...outOf(m), on: volumesOf(m).at(-1)!.original, kind: "volume", part: String(m.volumes! + 1) })) : [];
      return { asked_at: asked(), problem: null, out: [...works.filter((o) => mediaType !== "manga" || inside(o)), ...volumes].filter(inside) };
    },
    season: ({ mediaType, day: on }: { mediaType: MediaType; day: string }) => {
      const season = (d: string) => `${d.slice(0, 4)}/${Math.floor((Number(d.slice(5, 7)) - 1) / 3)}`;
      return { asked_at: asked(), problem: null, out: found(mediaType, (m) => m.out !== undefined && season(day(m.out)) === season(on)).map((m) => ({ ...outOf(m), kind: m.kind ?? (m.film ? "movie" : mediaType === "anime" ? "tv" : "manga") })) };
    },
    cinemas: ({ city }: { city: string | null }): Playing => ({
      asked_at: asked(), problem: null, cities: [CITY], until: city ? today() : null,
      cinemas: city ? CINEMAS.map((c) => ({ ...c, city, told: today() })) : [],
      movies: !city ? [] : MADE.filter((m) => (m.type === "movie" || m.film) && m.out !== undefined && m.out <= 0 && m.out > -42).map((m) => ({ title: m.title, original: null, year: yearOf(m), at: CINEMAS.filter((c) => seeded(m.title + c.id)() > 0.3).map((c) => ({ cinema: c.id, last: today(), left: false })) })),
    }),
    list_own_cinemas: () => db.own,
    add_own_cinema: ({ name }: { name: string }) => (db.own = [...db.own, { id: db.next++, name: name.trim(), country: db.settings.watch_country, city: db.settings.cinema_city, works: [] }]),
    rename_own_cinema: ({ id, name }: { id: number; name: string }) => {
      one(db.own, id).name = name.trim();
      return db.own;
    },
    delete_own_cinema: ({ id }: { id: number }) => (db.own = without(db.own, id)),
    show_in_own_cinema: ({ id, workId, on }: { id: number; workId: number; on: boolean }) => {
      const c = one(db.own, id);
      c.works = [...c.works.filter((x) => x !== workId), ...(on ? [workId] : [])];
      return db.own;
    },
    hide_work: ({ found: x }: { found: Found }) => void db.hidden.push(x),
    unhide_work: ({ source, code }: { source: string; code: string }) => void (db.hidden = db.hidden.filter((x) => x.source !== source || x.code !== code)),
    list_hidden: () => db.hidden,
    list_news: () => db.news,
    close_news: ({ id }: { id: number }) => void (db.news = without(db.news, id)),
    get_queue: () => db.queue,
    keep_queue: ({ queue }: { queue: Queue }) => void (db.queue = queue),
    best_known: () => [],
    list_codes: () => [...db.rows.values()].flatMap((r) => r.work.codes.map(([source, code]): [string, string, number] => [source, code, r.work.id])),
    preview_from_source: ({ code }: { code: string }) => {
      const listed = idOf(code) ?? null;
      const m = byCode.get(code)!;
      return { work: listed ? null : { ...workOf(m, 0), codes: [] }, listed, cover: listed ? null : code, missed: [] };
    },
    add_from_source: ({ code }: { code: string }) => {
      const existing = idOf(code);
      return { id: existing ?? insert(workOf(byCode.get(code)!, 1)).work.id, existing: existing !== undefined, missed: [] };
    },
    // Here a picture has no address: its name is enough.
    search_thumb: ({ url }: { url: string }) => url,
    catalog_thumb: () => null,
    catalog_pictures: () => ({}),
  };
}

/** Puts the demo where Tauri puts its bridge, before the app starts. */
export function install() {
  const commands = backend() as unknown as Record<string, (args: unknown, headers?: Record<string, string>) => unknown>;
  let last = 0;
  const internals = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback: () => ++last,
    unregisterCallback: () => {},
    // "covers\name" and "search\name" are the same here.
    convertFileSrc: (path: string) => picture(path.slice(path.lastIndexOf("\\") + 1)),
    // Nothing ever happens in the window that a page would tell the app of, so a listener is only counted.
    invoke: async (command: string, args: unknown, options?: { headers?: Record<string, string> }) => {
      if (command.startsWith("plugin:")) return ++last;
      if (!Object.hasOwn(commands, command)) throw DESKTOP_ONLY;
      // A copy, as what crosses the real bridge is.
      return structuredClone(await commands[command](args, options?.headers));
    },
  };
  Object.assign(window, { __TAURI_INTERNALS__: internals, __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} } });
}
