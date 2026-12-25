import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { modals } from "../lib/test-dialog";
import { LIBRARY } from "../lib/test-settings";
import { card, comes, work } from "../lib/test-works";
import type { CalendarDates, Cinema, Out, OwnCinema, Playing, Settings } from "../lib/types";
import Calendar from "./Calendar.svelte";

vi.mock("../lib/api");

const x = t.theaters;
const until = t.calendar.theatersUntil;
const movie = (title: string, on: string, over: Partial<Out> = {}) => comes(title, { media_type: "movie", source: "tmdb", on, ...over });
const DUNE = card("Dune", { media_type: "movie", status: "planned" });
const SEEN = card("Seen", { media_type: "movie", status: "finished" });
const LEFT = card("Left", { media_type: "movie", status: "planned" });
const LONG = card("Long Run", { media_type: "movie", status: "in_progress" });
const SOON = card("Soon", { media_type: "movie", status: "planned" });
const LIST = [DUNE, SEEN, LEFT, LONG, SOON];
const SP = "São Paulo, SP";
const cinema = (id: string, name: string, chain: string | null, told = "2026-12-20", city = SP): Cinema => ({ id, name, chain, city, district: "Centro", told });
const runs = (at: string, left = "", last = "2026-12-20") => [...[...at].map((id) => ({ cinema: id, last, left: false })), ...[...left].map((id) => ({ cinema: id, last: "2026-12-16", left: true }))];
// The cinemas know movies by the name of Brazil and by the first one, in their own way of writing.
const PLAYING: Playing = {
  asked_at: "2026-12-22T14:00:00",
  until: "2026-12-20",
  cities: ["Porto Alegre, RS", SP],
  cinemas: [cinema("1", "Big Mall", "Big Chain"), cinema("2", "Big Avenue", "Big Chain"), cinema("3", "Cine Alone", null), cinema("4", "Public Hall", "Spcine", "2026-12-09"), cinema("5", "Cine South", null, "2026-12-20", "Porto Alegre, RS")],
  movies: [
    { title: "Duna", original: "Dune", year: 2026, at: runs("13", "2") },
    { title: "Conhecido - O Filme", original: "Known: The Movie", year: 2026, at: [...runs("123"), ...runs("4", "", "2026-12-09")] },
    { title: "Visto", original: "Seen", year: 2026, at: runs("", "1") },
    { title: "Filme de Arte", original: "Film d'Art", year: 2026, at: runs("3") },
    { title: "Atrasado", original: null, year: 2026, at: runs("4", "", "2026-12-09") },
    { title: "Left", original: null, year: 2026, at: runs("1") },
  ],
  problem: null,
};
let theaters: CalendarDates["theaters"];
let works = LIST;
let own: OwnCinema[] = [];
const MASP: OwnCinema = { id: 1, name: "MASP", country: "BR", city: SP, works: [] };

beforeEach(() => {
  vi.useFakeTimers({ now: new Date("2026-12-22T15:00:00"), toFake: ["Date"] });
  own = [];
  modals();
  return () => vi.useRealTimers();
});

async function open(out: Out[] | null, last: [number, string][] = [], over: Partial<Settings> = {}) {
  vi.resetAllMocks();
  works = LIST;
  theaters = last.map(([work_id, on]) => ({ work_id, on }));
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue({ ...LIBRARY, calendar_planned: false, releases_off: ["movie"], ...over }); // the filters of the other views
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  vi.mocked(api.cinemas).mockImplementation(async (city) => ({ ...PLAYING, cinemas: PLAYING.cinemas.filter((c) => c.city === city), movies: city === SP ? PLAYING.movies : [] }));
  // What Rust does with the cinemas of the person.
  const change = (to: OwnCinema[]) => Promise.resolve((own = to));
  vi.mocked(api.listOwnCinemas).mockImplementation(() => change(own));
  vi.mocked(api.addOwnCinema).mockImplementation((name) => change([...own, { id: own.length + 1, name, country: app.settings.watch_country, city: app.settings.cinema_city, works: [] }]));
  vi.mocked(api.renameOwnCinema).mockImplementation((id, name) => change(own.map((c) => (c.id === id ? { ...c, name } : c))));
  vi.mocked(api.deleteOwnCinema).mockImplementation((id) => change(own.filter((c) => c.id !== id)));
  vi.mocked(api.showInOwnCinema).mockImplementation((id, work, on) => change(own.map((c) => (c.id === id ? { ...c, works: on ? [...c.works, work] : c.works.filter((w) => w !== work) } : c))));
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockImplementation(async () => works);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.released).mockResolvedValue({ asked_at: out && "2026-12-22T14:00:00", out: out ?? [], problem: null });
  vi.mocked(api.getCalendar).mockImplementation(async () => ({ schedules: [], parts: [], releases: [{ work_id: SOON.id, on: "2027-01-07", source: "tmdb" }], airing: [], theaters }));
  vi.mocked(api.setTheatersUntil).mockImplementation(async (id, on) => {
    theaters = [...theaters.filter((d) => d.work_id !== id), ...(on ? [{ work_id: id, on }] : [])];
    return work({ id, theaters_until: on });
  });
  await start();
  app.released = {};
  app.playing = {};
  app.cinemas = [];
  app.added = {};
  app.route = { screen: "calendar" };
  app.calendar = { ...app.calendar, view: "theaters" };
  render(Calendar);
}
const rows = (name: string) => [...screen.getByRole("region", { name }).querySelectorAll<HTMLElement>("li.movie")];
const titles = (name: string) => rows(name).map((li) => li.querySelector("b")!.textContent);
const field = (title: string) => screen.getByLabelText(`${until}: ${title}`) as HTMLInputElement;
async function write(title: string, text: string) {
  field(title).focus();
  await fireEvent.input(field(title), { target: { value: text } });
  await fireEvent.keyDown(field(title), { key: "Enter" });
}

test("only movies in theaters show: those of the list by who leaves first, then the others, best known first", async () => {
  await open(
    [movie("Known", "2026-12-17"), movie("Dune", "2026-12-17"), movie("Seen", "2026-11-26"), movie("Left", "2026-11-12"), movie("Tomorrow", "2026-12-23"), movie("Abroad", "2026-12-10", { kind: "abroad" }), movie("Other", "2026-12-03")],
    [[LEFT.id, "2026-12-21"], [LONG.id, "2026-12-28"], [SOON.id, "2027-02-01"]],
  );
  await screen.findByText("Known");
  expect(vi.mocked(api.released).mock.calls).toEqual([["movie", "2026-11-10", "2026-12-22", false]]);
  // Long Run opened long ago, and is there because of its day. Left is over, and Soon did not open yet.
  await waitFor(() => expect(titles(x.mine)).toEqual(["Long Run", "Seen", "Dune"]));
  expect(titles(x.others)).toEqual(["Known", "Other"]);
  expect(rows(x.mine).map((li) => li.querySelector("strong")?.textContent)).toEqual(["6 days left", undefined, undefined]);
  expect(rows(x.mine)[2].querySelector(".text")!.textContent).toContain("Planned, opened 17 Dec 2026");
  expect(screen.getByText(x.about("Brazil", 6))).toBeTruthy();
  // Nothing of the other views stays.
  expect(screen.queryByRole("switch")).toBeNull();
  expect(screen.queryByRole("button", { name: t.calendar.new })).toBeNull();
});

test("the last day is written in the list, which puts the movie in its place and keeps the focus", async () => {
  await open([movie("Dune", "2026-12-17"), movie("Seen", "2026-11-26")]);
  await waitFor(() => expect(titles(x.mine)).toEqual(["Seen", "Dune"]));
  await write("Dune", "23/12/2026");
  await waitFor(() => expect(titles(x.mine)).toEqual(["Dune", "Seen"]));
  expect(vi.mocked(api.setTheatersUntil).mock.calls).toEqual([[DUNE.id, "2026-12-23"]]);
  expect(rows(x.mine)[0].querySelector("strong")!.textContent).toBe(x.left(1));
  await waitFor(() => expect(field("Dune").value).toBe("23/12/2026"));
  expect(document.activeElement).toBe(field("Dune"));
  // A day that went by takes it away, and says so.
  await write("Dune", "20/12/2026");
  await waitFor(() => expect(titles(x.mine)).toEqual(["Seen"]));
  expect(app.toast!.text).toBe(x.gone("Dune"));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: x.title })));
  await (app.toast as { undo: () => unknown }).undo();
  await waitFor(() => expect(titles(x.mine)).toEqual(["Dune", "Seen"]));
  expect(vi.mocked(api.setTheatersUntil).mock.lastCall).toEqual([DUNE.id, "2026-12-23"]);
});

test("a day that is refused after a shortcut left the page is still said", async () => {
  await open([movie("Dune", "2026-12-17")]);
  let refuse!: () => void;
  vi.mocked(api.setTheatersUntil).mockImplementation(() => new Promise((_, no) => (refuse = () => no("The dates must be from 1900 to 2999."))));
  await waitFor(() => expect(titles(x.mine)).toEqual(["Dune"]));
  await write("Dune", "31/01/0026");
  await waitFor(() => expect(api.setTheatersUntil).toHaveBeenCalled());
  cleanup();
  refuse();
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "error", text: "The dates must be from 1900 to 2999." }));
});

test("a movie that is not in the list is added from here, and its last day is the next thing to write", async () => {
  await open([movie("Known", "2026-12-17")]);
  const add = await screen.findByRole("button", { name: t.found.bookmark("Known") });
  expect(screen.queryByRole("region", { name: x.mine })).toBeNull();
  const known = card("Known", { media_type: "movie", status: "planned" });
  vi.mocked(api.addFromSource).mockImplementation(async () => {
    works = [...LIST, known];
    return { id: known.id, existing: false, missed: [] } as Awaited<ReturnType<typeof api.addFromSource>>;
  });
  add.focus();
  await fireEvent.click(add);
  await waitFor(() => expect(titles(x.mine)).toEqual(["Known"]));
  await waitFor(() => expect(document.activeElement).toBe(field("Known")));
});

test("without a key for TMDB it says what is missing, and still shows the days that were written", async () => {
  await open(null, [[LONG.id, "2026-12-22"]]);
  await screen.findByText(x.needs);
  await waitFor(() => expect(titles(x.mine)).toEqual(["Long Run"]));
  expect(rows(x.mine)[0].querySelector("strong")!.textContent).toBe(x.left(0));
  await fireEvent.click(screen.getByRole("button", { name: t.found.openSources }));
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
});

const HERE = { cinema_city: SP };
const places = (title: string) => screen.getAllByText(title).map((b) => b.closest("li")!.querySelector(".at")?.textContent?.replace(/\s+/g, " ").trim())[0];

test("with a city, the cinemas say what is in theaters: also what TMDB does not know, and not what they stopped showing", async () => {
  await open([movie("Known, the Movie", "2026-12-03"), movie("Dune", "2026-12-03"), movie("Seen", "2026-11-26"), movie("Elsewhere", "2026-12-10"), movie("Brand New", "2026-12-22")], [[LEFT.id, "2026-12-21"]], HERE);
  await screen.findByText("Filme de Arte");
  expect(vi.mocked(api.cinemas).mock.calls).toEqual([[SP, false]]);
  // Seen left the cinemas, and what no cinema shows is not there, even inside the weeks of the other list. Left has a day that went by, and no session after it.
  expect(titles(x.mine)).toEqual(["Dune"]);
  expect(titles(x.others)).toEqual(["Known, the Movie", "Filme de Arte", "Atrasado"]);
  expect(titles(x.fresh("20 Dec 2026"))).toEqual(["Brand New"]);
  expect(places("Dune")).toBe(`${x.only("Big Mall and Cine Alone")} ${x.stopped(1)}`);
  expect(places("Known, the Movie")).toContain(x.at(4));
  expect(places("Known, the Movie")).toContain(x.told("9 Dec 2026", 1));
  expect(places("Atrasado")).toBe(`${x.only("Public Hall")} ${x.told("9 Dec 2026")}`);
  expect(screen.getByText(x.aboutCity(SP, "20 Dec 2026"))).toBeTruthy();
  // What has no page to open is searched for by its first title, which the Sources know.
  await fireEvent.click(screen.getByRole("button", { name: x.findOf("Filme de Arte") }));
  expect([app.route.screen, app.search.text]).toEqual(["search", "Film d'Art"]);
});

test("a movie of the list with a last day still ahead stays, and the cinemas say that they do not show it", async () => {
  await open([], [[LONG.id, "2026-12-28"], [LEFT.id, "2026-12-10"]], HERE);
  // Left was shown after the day that was written.
  await waitFor(() => expect(titles(x.mine)).toEqual(["Left", "Long Run", "Dune"]));
  expect(places("Long Run")).toBe(x.noneTold("20 Dec 2026"));
});

test("chains and single cinemas are chosen in one window, and each choice has a way out", async () => {
  await open([movie("Known, the Movie", "2026-12-03")], [], HERE);
  await fireEvent.click(await screen.findByRole("button", { name: t.filter.title }));
  expect(within(screen.getByRole("group", { name: x.chains })).getAllByRole("checkbox").map((c) => c.closest("label")!.textContent!.trim())).toEqual([x.ofChain("Big Chain", 2), x.ofChain("Spcine", 1)]);
  await fireEvent.click(screen.getByLabelText("Cine Alone, Centro"));
  await fireEvent.click(screen.getByLabelText(x.ofChain("Spcine", 1)));
  expect(screen.getByText(x.chosen(2, 4))).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.filter.apply }));
  await waitFor(() => expect(app.settings.cinemas).toEqual(["3", "Spcine"]));
  // Dune is only counted where the person goes.
  await waitFor(() => expect(places("Dune")).toBe(x.only("Cine Alone")));
  expect(titles(x.others)).toEqual(["Known, the Movie", "Filme de Arte", "Atrasado"]);
  await fireEvent.click(screen.getByRole("button", { name: t.filter.remove("Cine Alone") }));
  await waitFor(() => expect(titles(x.allOthers)).toEqual(["Known, the Movie", "Atrasado"]));
  expect(app.settings.cinemas).toEqual(["Spcine"]);
});

test("nothing is asked of the cinemas before the person wants to choose, and another city forgets the choice", async () => {
  await open([movie("Known", "2026-12-17")], [], { cinemas: ["Big Chain"] });
  await screen.findByText("Known");
  expect(api.cinemas).not.toHaveBeenCalled();
  const choose = screen.getByRole("button", { name: x.choose });
  choose.focus();
  await fireEvent.click(choose);
  const city = await screen.findByLabelText<HTMLSelectElement>(x.city);
  await waitFor(() => expect(document.activeElement).toBe(city));
  expect([...city.options].map((o) => o.text)).toEqual([x.everyCity, "Porto Alegre, RS", SP]);
  await fireEvent.change(city, { target: { value: SP } });
  await screen.findByText("Filme de Arte");
  expect([app.settings.cinema_city, app.settings.cinemas]).toEqual([SP, []]);
  expect(vi.mocked(api.cinemas).mock.calls).toEqual([[null, false], [SP, false]]);
});

test("another country asks again for its movies, and has no cinemas to choose", async () => {
  await open([movie("Known", "2026-12-17")], [], HERE);
  await screen.findByText("Filme de Arte");
  await fireEvent.change(screen.getByLabelText(x.country), { target: { value: "PT" } });
  await screen.findByText(x.onlyBrazil);
  expect(app.settings.watch_country).toBe("PT");
  await waitFor(() => expect(screen.getByText(x.about("Portugal", 6))).toBeTruthy());
  await waitFor(() => expect(titles(x.allOthers)).toEqual(["Known"]));
  expect(api.released).toHaveBeenCalledTimes(2);
  expect(screen.queryByText("Filme de Arte")).toBeNull();
});

test("when the cinemas cannot be read it says so, and the movies of the country show", async () => {
  await open([movie("Known", "2026-12-17")], [], HERE);
  await screen.findByText("Filme de Arte");
  app.playing = {};
  vi.mocked(api.cinemas).mockResolvedValue({ asked_at: null, until: null, cities: [], cinemas: [], movies: [], problem: "The site did not answer." });
  app.route = { screen: "calendar" };
  await fireEvent.click(screen.getByRole("button", { name: t.discover.refresh }));
  await screen.findByText(/The site did not answer/);
  expect(titles(x.allOthers)).toEqual(["Known"]);
  expect(screen.getByLabelText<HTMLSelectElement>(x.city).value).toBe(SP);
});

const box = (title: string) => screen.getByRole<HTMLInputElement>("checkbox", { name: new RegExp(`^${title}`) });

test("a cinema that tells nobody is written by the person, who says which movies are in it", async () => {
  await open([movie("Dune", "2026-12-17")], [], HERE);
  await screen.findByText("Filme de Arte");
  expect(titles(x.mine)).not.toContain("Long Run");
  const opener = screen.getByRole("button", { name: x.addOwn });
  opener.focus();
  await fireEvent.click(opener);
  const field = screen.getByLabelText<HTMLInputElement>(x.newName);
  await fireEvent.input(field, { target: { value: "MASP" } });
  await fireEvent.submit(field.closest("form")!);
  await screen.findByRole("region", { name: "MASP" });
  expect([field.value, document.activeElement]).toEqual(["", field]);
  // Every movie of the list is there to choose, also one that is in no other cinema.
  await fireEvent.input(screen.getByLabelText(x.findMovie), { target: { value: "long" } });
  expect(within(screen.getByRole("list", { name: x.moviesOf("MASP") })).getAllByRole("checkbox")).toHaveLength(1);
  await fireEvent.click(box("Long Run"));
  await screen.findByText(x.shows(1));
  expect(api.showInOwnCinema).toHaveBeenCalledWith(1, LONG.id, true);
  await fireEvent.input(screen.getByLabelText(x.findMovie), { target: { value: "" } });
  expect(screen.getAllByRole("checkbox").map((b) => (b as HTMLInputElement).checked)).toEqual([true, false, false, false, false]);
  await fireEvent.click(box("Dune"));
  await screen.findByText(x.shows(2));
  await fireEvent.click(screen.getByRole("button", { name: x.done }));
  expect(document.activeElement).toBe(opener);
  await waitFor(() => expect(titles(x.mine)).toContain("Long Run"));
  expect(places("Long Run")).toBe(x.only("MASP"));
  // Beside those that ANCINE knows of.
  expect(places("Dune")).toBe(`${x.at(3)} MASPBig Mall, CentroCine Alone, Centro ${x.stopped(1)}`);
});

test("only a cinema of the person chosen: nothing shows but what the person said is in it", async () => {
  own = [{ ...MASP, works: [SEEN.id] }, { ...MASP, id: 2, name: "Elsewhere", city: "Porto Alegre, RS" }];
  await open([movie("Dune", "2026-12-17"), movie("Brand New", "2026-12-22")], [[LONG.id, "2026-12-28"]], HERE);
  await screen.findByText("Filme de Arte");
  await fireEvent.click(screen.getByRole("button", { name: t.filter.title }));
  expect(within(screen.getByRole("group", { name: x.yours })).getAllByRole("checkbox").map((c) => c.closest("label")!.textContent!.trim())).toEqual(["MASP"]);
  await fireEvent.click(screen.getByLabelText("MASP"));
  await fireEvent.click(screen.getByRole("button", { name: t.filter.apply }));
  await waitFor(() => expect(titles(x.mine)).toEqual(["Seen"]));
  expect(app.settings.cinemas).toEqual(["own-1"]);
  expect(screen.getByText(x.aboutOwn)).toBeTruthy();
  for (const name of [x.others, x.allOthers, x.fresh("20 Dec 2026")]) expect(screen.queryByRole("region", { name })).toBeNull();
  // Without the cinema, the choice of it does not count, and everything is back.
  await fireEvent.click(screen.getByRole("button", { name: x.own }));
  await fireEvent.click(screen.getByRole("button", { name: x.deleteOf("MASP") }));
  await fireEvent.click(within(screen.getByRole("dialog", { name: x.deleteTitle("MASP") })).getByRole("button", { name: x.delete }));
  await waitFor(() => expect(api.deleteOwnCinema).toHaveBeenCalledWith(1));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(x.newName)));
  await fireEvent.click(screen.getByRole("button", { name: x.done }));
  await screen.findByText("Filme de Arte");
  expect(screen.queryByRole("group", { name: t.filter.used })).toBeNull();
});

test("a name that is refused stays in the field with the reason, and so does a movie that could not be saved", async () => {
  own = [MASP];
  await open([], [], HERE);
  await fireEvent.click(await screen.findByRole("button", { name: x.own }));
  const field = screen.getByLabelText<HTMLInputElement>(x.newName);
  vi.mocked(api.addOwnCinema).mockRejectedValueOnce("Taken.");
  await fireEvent.input(field, { target: { value: "masp" } });
  await fireEvent.submit(field.closest("form")!);
  await waitFor(() => expect(document.getElementById(field.getAttribute("aria-describedby")!)!.textContent).toBe("Taken."));
  expect([field.value, field.getAttribute("aria-invalid")]).toEqual(["masp", "true"]);
  const name = screen.getByLabelText<HTMLInputElement>(x.nameOf("MASP"));
  await fireEvent.change(name, { target: { value: "Masp Auditorium" } });
  await screen.findByRole("region", { name: "Masp Auditorium" });
  expect(field.getAttribute("aria-invalid")).toBeNull();
  vi.mocked(api.showInOwnCinema).mockRejectedValueOnce("Not saved.");
  await fireEvent.click(box("Dune"));
  await screen.findByText("Not saved.");
  expect(box("Dune").checked).toBe(false);
  // What is not in the list is looked for in the Sources.
  await fireEvent.input(screen.getByLabelText(x.findMovie), { target: { value: "Limite" } });
  await fireEvent.click(screen.getByRole("button", { name: x.findOf("Limite") }));
  expect([app.route.screen, app.search.text]).toEqual(["search", "Limite"]);
});

test("in a country where nobody tells, the cinemas of the person are there, and those of other places are not", async () => {
  own = [MASP, { id: 2, name: "Nimas", country: "PT", city: null, works: [LONG.id] }];
  await open([movie("Known", "2026-12-17")], [], { watch_country: "PT", cinema_city: SP, cinemas: ["Big Chain", "own-1"] });
  await waitFor(() => expect(places("Long Run")).toBe(x.only("Nimas")));
  expect(titles(x.others)).toEqual(["Known"]);
  expect(screen.getByText(x.going(1, 1))).toBeTruthy();
  // What was chosen in the other country does not count here.
  expect(screen.queryByRole("group", { name: t.filter.used })).toBeNull();
  expect(api.cinemas).not.toHaveBeenCalled();
});
