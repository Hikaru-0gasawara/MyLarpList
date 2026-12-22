// End-to-end smoke test: runs the built program on a few data folders and inspects its window over the WebView2 debug port.
// Some runs share a data folder, so that what was saved is read by another process. To add a check to one of the lists:
// check(list, name, async (evaluate, dir, send, child, started) => boolean). `send` calls a method of the debug protocol, for
// real keys and clicks; `child` is the running program, started at `started` (Date.now()).
// With --big it runs only the measurements of a long list.
// With --shots <folder> it seeds invented works in a temporary folder and saves a PNG of every screen, in three themes, for a visual review.
import { spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { crc32 } from "node:zlib";

const PORT = 9333;
// Another copy can be named, as when the usual one is open and may not be replaced: it needs an identifier of its own to run beside it.
const exe = process.env.MYLARPLIST_EXE ?? "src-tauri/target/release/mylarplist.exe";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const check = (list, name, fn) => list.push({ name, fn });

const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64");
const NOT_FOUND = "That work could not be found. It may have been deleted.";

// Calls a command the way the screen does and never throws: { ok } or { err }.
const call = (evaluate, cmd, args = {}) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (err) => ({ err: String(err) }))`);

// Does an <img> pointing at this file load through the asset protocol?
const imageLoads = (evaluate, path) =>
  evaluate(`new Promise((done) => {
    const img = new Image();
    img.onload = () => done(true);
    img.onerror = () => done(false);
    img.src = window.__TAURI_INTERNALS__.convertFileSrc(${JSON.stringify(path)}, "asset");
  })`);

const healthy = [];
const adding = [];
const killed = [];
const closed = [];
const pages = [];
const damaged = [];
const blocked = [];

check(healthy, "the window has the app name", async (evaluate) =>
  (await evaluate("document.title")) === "MyLarpList");

check(healthy, "an empty list says so", async (evaluate) =>
  (await evaluate("document.querySelector('main').textContent")).includes("Your list is empty."));

check(healthy, "the window itself does not scroll, only what is inside it", async (evaluate) =>
  evaluate("document.documentElement.scrollHeight <= innerHeight && document.documentElement.scrollWidth <= innerWidth"));

check(healthy, "boot reports no problem and the covers folder", async (evaluate, dir) => {
  const { ok } = await call(evaluate, "boot");
  return ok?.problem === null && ok?.backup_problem === null && ok?.covers_dir.toLowerCase() === join(dir, "covers").toLowerCase();
});

check(healthy, "a daily copy was written to <data>/backups", async (_evaluate, dir) =>
  readdirSync(join(dir, "backups")).some((f) => /^mylarplist-\d{4}-\d{2}-\d{2}\.zip$/.test(f)));

check(healthy, "a work can be created and listed", async (evaluate) => {
  const made = await call(evaluate, "create_work", {
    new: { media_type: "movie", title: "Smoke", year: null, creator: "", synopsis: "", topics: ["Horror"], status: "planned", finished_on: null, finished_now: false },
  });
  const list = await call(evaluate, "list_works");
  return made.ok?.title === "Smoke" && list.ok?.length === 1 && list.ok[0].title === "Smoke";
});

// The capability grants only what closing the window needs; core:default would answer this one.
check(healthy, "a command of Tauri that the screen never calls is refused", async (evaluate) => {
  const r = await call(evaluate, "plugin:app|version");
  console.log(`     ${r.err ?? `answered ${r.ok}`}`);
  return r.ok === undefined && /not allowed/.test(r.err);
});

check(healthy, "a pass of another work is refused with a sentence", async (evaluate) => {
  const r = await call(evaluate, "set_pass_dates", { id: 1, passId: 999, startedOn: null, finishedOn: null });
  return r.err === NOT_FOUND;
});

check(healthy, "a cover inside the covers folder loads, a file outside does not", async (evaluate, dir) => {
  const inside = await imageLoads(evaluate, join(dir, "covers", "own-1-1.png"));
  const outside = await imageLoads(evaluate, join(dir, "outside.png"));
  return inside === true && outside === false;
});

// The works on screen, as text.
const shown = "[...document.querySelectorAll('[data-work]')].map((e) => e.textContent.trim())";
// Waits until the screen shows what is expected.
const until = async (evaluate, js) => {
  for (let i = 0; i < 20; i++) {
    if (await evaluate(js).catch(() => false)) return true; // the page may be reloading
    await sleep(100);
  }
  console.log(`     never true: ${js}`);
  console.log(`     on screen: ${JSON.stringify(await evaluate(shown))}`);
  return false;
};
// A real key, so that the program and WebView2 both see it.
const press = async (send, key, code, modifiers = 0) => {
  await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key, windowsVirtualKeyCode: code, modifiers });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key, windowsVirtualKeyCode: code, modifiers });
};
const ALT = 1, CTRL = 2;

check(healthy, "the library shows 3 works, the search shows 1 of them and Esc brings the 3 back", async (evaluate, _dir, send) => {
  for (const [media_type, title, topics] of [["anime", "Pokémon", ["Adventure"]], ["book", "The Shining", ["Horror"]]]) {
    await call(evaluate, "create_work", { new: { media_type, title, year: 1997, creator: "", synopsis: "", topics, status: "planned", finished_on: null, finished_now: false } });
  }
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')")) || !(await library(evaluate, send))) return false;
  if (!(await until(evaluate, `${shown}.length === 3`))) return false;
  await press(send, "k", 75, CTRL);
  await send("Input.insertText", { text: "pokemon" });
  if (!(await until(evaluate, `${shown}.length === 1 && ${shown}[0].includes("Pokémon")`))) return false;
  await press(send, "Escape", 27);
  return until(evaluate, `${shown}.length === 3 && document.querySelector("h1").textContent === "Everything"`);
});

check(healthy, "a work opens from a filtered library, and Alt+Left returns to the same filter", async (evaluate, _dir, send) => {
  await evaluate("[...document.querySelectorAll('.chip')].find((e) => e.textContent === 'Horror').click()");
  if (!(await until(evaluate, `${shown}.length === 2`))) return false;
  await evaluate("document.querySelector('[data-work]').click()");
  if (!(await until(evaluate, "document.querySelector('h1').textContent === 'The Shining'"))) return false;
  await press(send, "ArrowLeft", 37, ALT);
  return until(evaluate, `${shown}.length === 2 && document.querySelector(".chip[aria-pressed=true]").textContent === "Horror"`);
});

// Tab stops twice in a date field, on the text and then on its calendar button. Only a real window has that button.
check(healthy, "a date field keeps its focus ring while its calendar button has the focus", async (evaluate, _dir, send) => {
  await call(evaluate, "create_work", {
    new: { media_type: "book", title: "Dated", year: null, creator: "", synopsis: "", topics: [], status: "finished", finished_on: "2026-11-21", finished_now: false },
  });
  await evaluate("location.reload()");
  if (!(await until(evaluate, `${shown}.some((t) => t.includes("Dated")) && performance.getEntriesByType("paint").length > 0`))) return false;
  await evaluate(`[...document.querySelectorAll("[data-work]")].find((e) => e.textContent.includes("Dated")).click()`);
  if (!(await until(evaluate, heading("Dated")))) return false;
  await evaluate("document.querySelector('.dateinput .field').focus()");
  await press(send, "Tab", 9);
  return until(evaluate, `(() => {
    const field = document.querySelector(".dateinput .field"), s = getComputedStyle(field);
    return document.activeElement === document.querySelector(".dateinput .pick") && s.outlineStyle === "solid" && s.outlineWidth === "2px";
  })()`);
});

// A real click in the middle of the first element that matches and whose text starts with `text`.
const click = async (evaluate, send, selector, text = "") => {
  const at = await evaluate(`(() => {
    const e = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => e.textContent.trim().startsWith(${JSON.stringify(text)}));
    if (!e) return null;
    e.scrollIntoView({ block: "center" });
    const r = e.getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  })()`);
  if (!at) throw new Error(`nothing to click: ${selector} ${text}`);
  const [x, y] = at;
  for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1 });
};
const type = (send, text) => send("Input.insertText", { text });
const enter = async (send) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", windowsVirtualKeyCode: 13, text: "\r" });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", windowsVirtualKeyCode: 13 });
};
const heading = (title) => `document.querySelector("h1")?.textContent === ${JSON.stringify(title)}`;
// The program opens on Home: these go to the library, and to a tab of Settings.
const library = async (evaluate, send) => {
  await click(evaluate, send, "nav button", "Everything");
  return until(evaluate, heading("Everything"));
};
const settings = async (evaluate, send, tab) => {
  await click(evaluate, send, "nav button", "Settings");
  if (!(await until(evaluate, heading("Settings")))) return false;
  await click(evaluate, send, "[role=tab]", tab);
  return until(evaluate, `document.querySelector("[role=tab][aria-selected=true]")?.textContent === ${JSON.stringify(tab)}`);
};
const stub = "[...document.querySelectorAll('.stub > *')].map((e) => e.textContent).join()";
const review = "document.querySelector('.story textarea')?.value";

check(adding, "Hereditary is added by hand with the keyboard, and its page opens", async (evaluate, _dir, send) => {
  await click(evaluate, send, ".empty button", "Add");
  if (!(await until(evaluate, "document.activeElement.name === 'title'"))) return false;
  await type(send, "Hereditary");
  await press(send, "Tab", 9);
  await type(send, "2018");
  await enter(send);
  if (!(await until(evaluate, heading("Hereditary")))) return false;
  const { ok } = await call(evaluate, "list_works");
  return ok.length === 1 && ok[0].media_type === "movie" && ok[0].year === 2018;
});

check(adding, "a typed 9.2 is saved, and the stub says Awesome", async (evaluate, _dir, send) => {
  await click(evaluate, send, ".num .field");
  await type(send, "9.2");
  await enter(send);
  return until(evaluate, `${stub} === "9.2,Awesome"`);
});

check(adding, "a review is typed, and the program is killed 700 ms later without leaving the field", async (evaluate, _dir, send, child) => {
  await click(evaluate, send, ".story textarea");
  await type(send, "The car scene.");
  await sleep(700);
  child.kill();
  return true;
});

check(killed, "score, tier and review are there after the program was killed", async (evaluate, _dir, send) => {
  await until(evaluate, `${shown}.length === 1`);
  await click(evaluate, send, "[data-work]");
  return until(evaluate, `${heading("Hereditary")} && ${stub} === "9.2,Awesome" && ${review} === "The car scene."`);
});

check(killed, "the window closes the normal way right after a key", async (evaluate, _dir, send, child) => {
  await click(evaluate, send, ".story textarea");
  await press(send, "End", 35, CTRL);
  await type(send, " And the end.");
  const gone = new Promise((r) => child.once("exit", r));
  const start = Date.now();
  spawnSync("taskkill", ["/PID", `${child.pid}`]); // without /F it asks the window to close, like the X does
  const ended = await Promise.race([gone.then(() => true), sleep(5000)]);
  console.log(`     closed after ${Date.now() - start} ms`);
  return ended === true;
});

check(closed, "the text typed just before closing is there", async (evaluate, _dir, send) => {
  await until(evaluate, `${shown}.length === 1`);
  await click(evaluate, send, "[data-work]");
  return until(evaluate, `${review} === "The car scene. And the end."`);
});

check(closed, "Settings shows <data>/backups as the folder of the copies until one is chosen", async (evaluate, dir, send) => {
  if (!(await settings(evaluate, send, "Data"))) return false;
  return until(evaluate, `document.querySelector(".path")?.textContent.toLowerCase() === ${JSON.stringify(join(dir, "backups").toLowerCase())}`);
});

check(closed, "Back up now writes a copy there and says where", async (evaluate, dir, send) => {
  await click(evaluate, send, "button", "Back up now");
  if (!(await until(evaluate, `document.querySelector(".toasts")?.textContent.includes(${JSON.stringify(join(dir, "backups", "mylarplist-manual-"))})`))) return false;
  return readdirSync(join(dir, "backups")).some((f) => /^mylarplist-manual-\d{4}-\d{2}-\d{2}-\d{6}\.zip$/.test(f));
});

check(closed, "Letters shows A- on the card of Hereditary, and 0 to 10 shows 9.2 again", async (evaluate, _dir, send) => {
  const format = async (name, expected) => {
    if (!(await settings(evaluate, send, "Scores"))) return false;
    await click(evaluate, send, ".seg button", name);
    if (!(await until(evaluate, `[...document.querySelectorAll(".seg button[aria-pressed=true]")].some((e) => e.textContent === ${JSON.stringify(name)})`))) return false;
    if (!(await library(evaluate, send))) return false;
    return until(evaluate, `${shown}.length === 1 && ${shown}[0].includes(${JSON.stringify(expected)})`);
  };
  if (!(await format("Letters", "A-")) || !(await format("0 to 10", "9.2"))) return false;
  const { ok } = await call(evaluate, "list_works");
  return ok[0].score === 92;
});

check(closed, "a tier is added in Settings and stored with its name, and removed again", async (evaluate, _dir, send) => {
  if (!(await settings(evaluate, send, "Scores"))) return false;
  const rows = `document.querySelectorAll(".tier").length`;
  const before = await evaluate(rows);
  await evaluate(`document.querySelector(".add input").focus()`);
  await type(send, "5");
  await enter(send);
  if (!(await until(evaluate, `${rows} === ${before + 1} && document.activeElement?.value === "New tier"`))) return false;
  await type(send, "Meh"); // over the name, which is selected
  await enter(send);
  const meh = async () => (await call(evaluate, "get_settings")).ok.tiers.some((x) => x.name === "Meh" && x.min === 50);
  if (!(await until(evaluate, `!!document.querySelector("[aria-label='Remove Meh']")`)) || !(await meh())) return false;
  await click(evaluate, send, "[aria-label='Remove Meh']");
  return (await until(evaluate, `${rows} === ${before}`)) && !(await meh());
});

// The dialogs are the browser's own: only the real window shows where the focus goes. Nothing is deleted or restored: each one is left.
check(closed, "each dialog opens on Cancel and gives the focus back to its button, with Enter and with Esc", async (evaluate, _dir, send) => {
  const focusOn = (text) => `document.activeElement?.textContent.trim() === ${JSON.stringify(text)}`;
  const ask = async (opener, leave) => {
    await evaluate(`[...document.querySelectorAll("main button")].find((e) => !e.closest("dialog") && e.textContent.trim() === ${JSON.stringify(opener)}).focus()`);
    await enter(send);
    if (!(await until(evaluate, `!!document.activeElement?.closest("dialog[open]") && ${focusOn("Cancel")}`))) return false;
    await leave();
    return until(evaluate, `!document.querySelector("dialog[open]") && ${focusOn(opener)}`);
  };
  if (!(await settings(evaluate, send, "Scores")) || !(await ask("Reset tiers", () => enter(send)))) return false;
  if (!(await settings(evaluate, send, "Data")) || !(await ask("Restore", () => press(send, "Escape", 27)))) return false;
  if (!(await library(evaluate, send))) return false;
  if (!(await until(evaluate, `${shown}.length === 1`))) return false;
  await click(evaluate, send, "[data-work]");
  if (!(await until(evaluate, heading("Hereditary")))) return false;
  return (await ask("Delete from list", () => enter(send))) && (await ask("Delete from list", () => press(send, "Escape", 27)));
});

const fresh = (media_type, title, extra = {}) => ({
  new: { media_type, title, year: null, creator: "", synopsis: "", topics: [], status: "planned", finished_on: null, finished_now: false, ...extra },
});
const page = (evaluate, send, name) => click(evaluate, send, "nav button", name);

check(pages, "a work moves through Progress", async (evaluate, _dir, send) => {
  await call(evaluate, "create_work", fresh("manga", "Chapter Test"));
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')")) || !(await library(evaluate, send))) return false;
  await click(evaluate, send, "[data-work]");
  if (!(await until(evaluate, heading("Chapter Test")))) return false;
  for (const [label, n] of [["Total", "10"], ["Done", "3"]]) {
    await click(evaluate, send, ".count label", label);
    await type(send, n);
    await enter(send);
    await sleep(300);
  }
  await page(evaluate, send, "Progress");
  return until(evaluate, `${heading("Progress")} && document.querySelector("main").textContent.includes("7 chapters left")`);
});

check(pages, "the Journal shows today's finish", async (evaluate, _dir, send) => {
  await call(evaluate, "create_work", fresh("book", "Finished Today", { status: "finished", finished_now: true }));
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await page(evaluate, send, "Journal");
  return until(evaluate, `${heading("Journal")} && document.querySelector("main").textContent.includes("Finished Today")`);
});

check(pages, "a theme changes the colors", async (evaluate, _dir, send) => {
  const bg = "document.documentElement.style.getPropertyValue('--bg').trim()";
  const before = await evaluate(bg);
  if (!(await settings(evaluate, send, "Appearance"))) return false;
  await click(evaluate, send, "button[aria-pressed]", "Nord");
  return (await until(evaluate, `${bg} === "#2e3440"`)) && before !== "#2e3440";
});

check(pages, "typing in the search shows the hint and asks no Source", async (evaluate, _dir, send) => {
  if (!(await library(evaluate, send))) return false;
  await press(send, "k", 75, CTRL);
  await type(send, "salt");
  return until(evaluate, `document.querySelector(".found")?.textContent.includes("Press Enter to search your Sources too.") && !document.querySelector(".found [aria-busy]")`);
});

// Only reads: no key is typed or saved.
check(pages, "the volumes of a manga are counted, one gets a score and a review, and both are stored", async (evaluate, _dir, send) => {
  const { ok } = await call(evaluate, "create_work", fresh("manga", "Lantern Road"));
  await evaluate("location.reload()");
  await until(evaluate, "!!document.querySelector('nav')");
  await library(evaluate, send);
  await click(evaluate, send, "[data-work]", "Lantern Road");
  if (!(await until(evaluate, "!!document.querySelector('[aria-label=\"Episodes and other parts\"] .count input')"))) return false;
  await click(evaluate, send, '[aria-label="Episodes and other parts"] .count input');
  await type(send, "12");
  await enter(send);
  if (!(await until(evaluate, "document.querySelectorAll('.cell').length === 12"))) return false;
  await click(evaluate, send, ".cell[data-i='2']");
  await click(evaluate, send, ".editor .num .field");
  await type(send, "8.7");
  await enter(send);
  await click(evaluate, send, ".editor textarea");
  await type(send, "The best one.");
  await click(evaluate, send, ".cell[data-i='5']"); // before the text is saved by itself: it must go to the volume it was typed for
  if (!(await until(evaluate, "document.querySelector(\".cell[data-i='2']\").textContent.trim() === '8.7'"))) return false;
  await sleep(700);
  const { parts, score } = (await call(evaluate, "get_work", { id: ok.id })).ok;
  const told = parts.filter((p) => p.score !== null || p.review).map((p) => `${p.unit} ${p.number}: ${p.score} ${p.review}`).join();
  return told === "volume 3: 87 The best one." && score === null;
});

check(pages, "Settings › Sources shows every known source with its state, opens TMDB, and Alt+Left returns to its card", async (evaluate, _dir, send) => {
  if (!(await settings(evaluate, send, "Sources"))) return false;
  const card = (id) => `document.querySelector('[data-source="${id}"]')`;
  if (!(await until(evaluate, `document.querySelectorAll("[data-source]").length > 90 && ${card("tvmaze")}.textContent.includes("No key needed")`))) return false;
  await click(evaluate, send, '[data-source="tmdb"]');
  if (!(await until(evaluate, `document.querySelector(".open h2")?.textContent === "TMDB" && document.querySelector(".open .state").textContent.includes("Needs key")`))) return false;
  await press(send, "ArrowLeft", 37, ALT);
  return until(evaluate, `document.activeElement === ${card("tmdb")}`);
});

// How the real window hands over the side buttons can only be seen here: its own history must not move too.
check(pages, "the side buttons of the mouse go back and forward between the tabs of Settings", async (evaluate, _dir, send) => {
  if (!(await settings(evaluate, send, "Data")) || !(await settings(evaluate, send, "Scores"))) return false;
  const opened = (tab) => until(evaluate, `document.querySelector("[role=tab][aria-selected=true]")?.textContent === ${JSON.stringify(tab)}`);
  const side = async (button) => { for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: 400, y: 300, button, clickCount: 1 }); };
  await side("back");
  if (!(await opened("Data"))) return false;
  await side("forward");
  return opened("Scores");
});

// Offline: no Source gives its popular works, and the invented Catalog still gives the books from A to Z.
check(pages, "Discover says why it has no covers, and shows the books of the Catalog from A to Z, one of them added and undone", async (evaluate, dir, send) => {
  const planted = plantCatalog(dir);
  try {
    await click(evaluate, send, "nav button", "Discover");
    if (!(await until(evaluate, `${heading("Discover")} && document.querySelectorAll("main section").length === 5 && document.querySelectorAll("main .box").length === 5 && document.querySelector("main").textContent.includes("Movies need a free TMDB key")`))) return false;
    await click(evaluate, send, "main .chip", "Books");
    await until(evaluate, "!!document.querySelector('main .seg')");
    await click(evaluate, send, "main .seg button", "A to Z");
    const covers = `[...document.querySelectorAll("main .grid b")].map((b) => b.textContent)`;
    if (!(await until(evaluate, `${covers}.length === ${INVENTED_BOOKS.length + 1} && ${covers}[0] === "Cinza em Órbita"`))) return false;
    await click(evaluate, send, "main .letters button", "H");
    if (!(await until(evaluate, `${covers}.join() === "A House of Green Glass,Sea Glass Weather" && document.activeElement?.dataset.found?.startsWith("openlibrary/")`))) return false;
    await press(send, "Tab", 9);
    await enter(send);
    if (!(await until(evaluate, `document.querySelectorAll("main .grid [data-work]").length === 1 && !!document.querySelector(".toasts .btn")`))) return false;
    await click(evaluate, send, ".toasts .btn", "Undo");
    return await until(evaluate, `document.querySelectorAll("main .grid [data-work]").length === 0 && document.activeElement?.dataset.act === "bookmark"`);
  } finally {
    rmSync(planted);
  }
});

check(damaged, "the window shows the problem and nothing else", async (evaluate, dir) => {
  const text = await evaluate("document.body.innerText");
  return text.includes(join(dir, "mylarplist.db")) && text.includes("Your list was not changed.") && !(await evaluate("!!document.querySelector('nav, input')"));
});

check(damaged, "boot names the file and how to recover", async (evaluate, dir) => {
  const { ok } = await call(evaluate, "boot");
  const file = join(dir, "mylarplist.db");
  console.log(`     problem: ${ok?.problem}`);
  return typeof ok?.problem === "string" && ok.problem.includes(file) && ok.problem.includes("restore a backup") && ok.backup_problem === null;
});

check(damaged, "other commands answer with the same text", async (evaluate) => {
  const { ok } = await call(evaluate, "boot");
  const r = await call(evaluate, "list_works");
  return r.err === ok.problem;
});

check(blocked, "the window says that today's copy was not made", async (evaluate) =>
  (await evaluate("document.body.innerText")).includes("Today's backup copy was not made."));

check(blocked, "a file named covers does not stop the list from opening", async (evaluate) => {
  const { ok } = await call(evaluate, "boot");
  const made = await call(evaluate, "create_work", {
    new: { media_type: "book", title: "Still works", year: null, creator: "", synopsis: "", topics: [], status: "planned", finished_on: null, finished_now: false },
  });
  console.log(`     backup_problem: ${ok?.backup_problem}`);
  return ok?.problem === null && typeof ok?.backup_problem === "string" && made.ok?.title === "Still works";
});

// --big: how long the program takes with 5000 works of 3 topics each, 300 of them with a cover of 200 kB.
const BIG = 5000;
const WORDS = ["Salt", "Glass", "Harbor", "Winter", "Moth", "Orbit", "Ember", "River", "Ghost", "Garden", "Iron", "Night", "Paper", "Static", "Tide", "Copper"];
const TOPICS = ["Horror", "Drama", "Comedy", "Sci-fi", "Crime", "Fantasy", "Mystery", "Family", "War", "Romance"];
const chunk = (type, data) => {
  const body = Buffer.concat([Buffer.from(type), data]);
  const out = Buffer.alloc(body.length + 8);
  out.writeUInt32BE(data.length);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), body.length + 4);
  return out;
};
// A real image with 200 kB of noise in a chunk that viewers skip: covers are photos, and photos do not shrink in a zip.
const PHOTO = Buffer.concat([PNG.subarray(0, -12), chunk("noIs", randomBytes(200_000)), PNG.subarray(-12)]);

function fill(dir) {
  const db = new DatabaseSync(join(dir, "mylarplist.db"));
  const topics = TOPICS.map((name) => {
    db.prepare("INSERT OR IGNORE INTO topic (name) VALUES (?)").run(name);
    return db.prepare("SELECT id FROM topic WHERE name = ?").get(name).id;
  });
  const work = db.prepare("INSERT INTO work (media_type, title, year, creator, cover, status, score, added_on, changed_at) VALUES (?, ?, ?, ?, ?, ?, ?, '2026-01-01', '2026-01-01T10:00:00')");
  const pass = db.prepare("INSERT INTO pass (work_id) VALUES (?)");
  const link = db.prepare("INSERT INTO work_topic (work_id, topic_id, position) VALUES (?, ?, ?)");
  db.exec("BEGIN");
  for (let i = 0; i < BIG; i++) {
    const cover = i < 300 ? `own-${i + 1}-1.png` : null;
    if (cover) writeFileSync(join(dir, "covers", cover), PHOTO);
    const title = `${WORDS[i % 16]} ${WORDS[(i * 7 + 3) % 16]} ${i}`;
    const { lastInsertRowid: id } = work.run(["movie", "series", "anime", "manga", "book"][i % 5], title, 1900 + (i % 126), `Creator ${i % 400}`, cover, ["planned", "in_progress", "finished", "dropped"][i % 4], i % 3 ? i % 101 : null);
    pass.run(id);
    for (let k = 0; k < 3; k++) link.run(id, topics[(i + k * 3) % 10], k);
  }
  db.exec("COMMIT");
  db.close();
}

// Milliseconds from the next real event of this type, sent by `act`, to the frame painted after it. Within 100 passes.
async function timed(evaluate, type, act) {
  await evaluate(`void (window.__frame = new Promise((done) => addEventListener(${JSON.stringify(type)}, (e) => requestAnimationFrame(() => setTimeout(() => done(Math.round(performance.now() - e.timeStamp)))), { capture: true, once: true })))`);
  await act();
  const ms = await evaluate("window.__frame");
  console.log(`     ${ms} ms`);
  return ms <= 100;
}
const letter = async (send, key, code) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key, text: key, windowsVirtualKeyCode: code });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key, windowsVirtualKeyCode: code });
};
const chip = `document.querySelector(".chip[aria-pressed=true]")?.textContent`;
const big = [];

check(big, "the first card is painted within 2 s of starting the program", async (evaluate, _dir, _send, _child, started) => {
  await until(evaluate, "!!document.querySelector('[data-work]') && performance.getEntriesByType('paint').some((e) => e.name === 'first-contentful-paint')");
  const painted = await evaluate("performance.timeOrigin + performance.getEntriesByType('paint').find((e) => e.name === 'first-contentful-paint').startTime");
  console.log(`     ${Math.round(painted - started)} ms`);
  return painted - started <= 2000;
});

check(big, "a topic filter", async (evaluate, _dir, send) =>
  (await timed(evaluate, "click", () => click(evaluate, send, ".chip", "Horror"))) && until(evaluate, `${chip} === "Horror"`));

check(big, "the same topic off, back to every work", async (evaluate, _dir, send) =>
  (await timed(evaluate, "click", () => click(evaluate, send, ".chip", "Horror"))) && until(evaluate, `${chip} === undefined`));

check(big, "the first letter in the search, which every work matches", async (evaluate, _dir, send) => {
  await press(send, "k", 75, CTRL);
  return (await timed(evaluate, "keydown", () => letter(send, "a", 65))) && until(evaluate, `document.querySelector("h2 .n")?.textContent === "${BIG}"`);
});

check(big, "erasing it, back to every work", async (evaluate, _dir, send) =>
  (await timed(evaluate, "keydown", () => press(send, "Backspace", 8))) && until(evaluate, heading("Everything")));

check(big, "the table", async (evaluate, _dir, send) =>
  (await timed(evaluate, "click", () => click(evaluate, send, ".seg button", "Table"))) && until(evaluate, "!!document.querySelector('table')"));

check(big, "Back to a work of the second page, to the same place and card", async (evaluate, _dir, send) => {
  await click(evaluate, send, ".seg button", "Covers");
  // To the end of the first page (200 works, PAGE in state.svelte.ts), which brings the second.
  await evaluate("(() => { const main = document.querySelector('main'); main.scrollTop = main.scrollHeight; })()");
  if (!(await until(evaluate, "document.querySelectorAll('[data-work]').length > 250"))) return false;
  const [id, scroll] = await evaluate(`(() => {
    const card = document.querySelectorAll("[data-work]")[250];
    card.scrollIntoView({ block: "center" });
    return [card.dataset.work, document.querySelector("main").scrollTop];
  })()`);
  console.log(`     scrolled ${scroll} px`);
  await sleep(300);
  await click(evaluate, send, `[data-work="${id}"]`);
  if (!(await until(evaluate, "!document.querySelector('[data-work]')"))) return false;
  return (await timed(evaluate, "keydown", () => press(send, "ArrowLeft", 37, ALT))) &&
    until(evaluate, `document.querySelector('main').scrollTop === ${scroll} && document.activeElement.dataset.work === "${id}"`);
});

check(big, "Tab from the last work drawn goes on to the next one", async (evaluate, _dir, send) => {
  const drawn = await evaluate("(() => { const all = document.querySelectorAll('[data-work]'); all[all.length - 1].focus(); return all.length; })()");
  await sleep(300);
  await press(send, "Tab", 9);
  return drawn < BIG && until(evaluate, `[...document.querySelectorAll("[data-work]")].indexOf(document.activeElement) === ${drawn}`);
});

// --shots: a PNG of each new screen in three themes, from invented data in a temporary folder.
const THEMES = [["dark", "dark"], ["light", "light"], ["catppuccin_latte", "latte"]];
const SETTINGS_TABS = ["Appearance", "Menu and pages", "Scores", "Data"];
const isoDay = (d) => d.toLocaleDateString("sv");
const daysAgo = (n) => isoDay(new Date(Date.now() - n * 86_400_000));
const lastYear = (month, day) => `${new Date().getFullYear() - 1}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;

// Two invented works as Sync would leave them, written before the program opens: no command writes ratings or the sections of a Source.
// Each with the shot of its scores, then of its other sections. Offline, a cast photo or a logo shows its letters.
const SYNCED = [
  ["The Lantern Keeper", "work-scores-movie", [["Details", "work-details-movie"], ["Where to watch", "work-watch-movie"], ["People, trailer and times", "work-people-movie"]]],
  ["Courier of the Night Garden", "work-scores-anime", [["Details", "work-details-anime"]]],
];
function synced(dir) {
  const db = new DatabaseSync(join(dir, "mylarplist.db"));
  const today = isoDay(new Date());
  const now = new Date().toLocaleString("sv"); // "YYYY-MM-DD HH:MM:SS", as the program writes it
  const work = db.prepare("INSERT INTO work (media_type, title, year, creator, status, score, added_on, changed_at, source, fetched_at, checked_at) VALUES (?, ?, ?, ?, 'finished', ?, ?, ?, ?, ?, ?)");
  const rating = db.prepare("INSERT INTO external_rating (work_id, origin, value, out_of, shown, votes, via, fetched_on) VALUES (?, ?, ?, ?, ?, ?, ?, ?)");
  const section = (id, kind, source, data) => db.prepare("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?, ?, ?, ?, ?)").run(id, kind, source, JSON.stringify(data), today);
  const facts = (...pairs) => pairs.map(([key, value]) => ({ key, value }));
  const invented = (path) => `https://example.org/${path}`;
  const add = (media_type, [title], year, creator, score, source, code) => {
    const { lastInsertRowid: id } = work.run(media_type, title, year, creator, score, today, now, source, now, now);
    db.prepare("INSERT INTO pass (work_id, started_on, finished_on) VALUES (?, ?, ?)").run(id, daysAgo(12), daysAgo(10));
    db.prepare("INSERT INTO work_code (work_id, source, code) VALUES (?, ?, ?)").run(id, source, code);
    return id;
  };
  // A 7-digit vote count, as any well-known film has: it must not break in the middle of the number.
  const movie = add("movie", SYNCED[0], 2019, "Invented Director", 84, "tmdb", "movie/900000001");
  rating.run(movie, "imdb", 7.9, 10, "7.9/10", 2_000_000, "mdblist", today);
  rating.run(movie, "rotten_tomatoes", 91, 100, "91%", null, "mdblist", today);
  rating.run(movie, "metacritic", 74, 100, "74/100", null, "mdblist", today);
  db.prepare("UPDATE work SET release = 'ended' WHERE id = ?").run(movie);
  section(movie, "facts", "tmdb", facts(["runtime", "112 min"], ["language", "en"], ["studio", "Invented Pictures, Sample Light"], ["start", "2019-10-04"]));
  const offer = (kind, name) => ({ kind, name, logo: invented(`logos/${name.toLowerCase().replace(/\W+/g, "-")}.png`) });
  section(movie, "watch", "tmdb", { country: "BR", offers: [offer("stream", "Harbor Plus"), offer("stream", "Vesper"), offer("free", "Lantern TV"), offer("rent", "Quayside Store"), offer("buy", "Quayside Store")] });
  const people = [["Ines Calloway", "Mara Venn"], ["Tobias Rehn", "Aldo Venn"], ["Priya Lakeworth", "Detective Noor Haddad"], ["Grant Oyelaran", "Fitz Morrow"], ["Linnea Sorvik", ""], ["Marcus Tolle", "Harbourmaster Croft"], ["Yusra Adeyemi", "The Widow"], ["Bastian Falk", "Young Aldo"], ["Corin Maddox", "Ferryman"], ["Helga Straus", "Sister Benedikta"]];
  const makers = [["Invented Director", "Director, Writer"], ["Wren Aldous", "Composer"], ["Sefa Korkmaz", "Cinematographer"], ["Odile Marchetti", "Production designer"]];
  section(movie, "cast", "tmdb", people.map(([name, role], i) => ({ name, role, photo: invented(`cast/${i}.jpg`) })));
  section(movie, "crew", "tmdb", makers.map(([name, role], i) => ({ name, role, photo: invented(`crew/${i}.jpg`) })));
  section(movie, "trailer", "tmdb", { url: invented("trailer/the-lantern-keeper"), name: "Official Trailer" });
  const anime = add("anime", SYNCED[1], 2025, "Invented Studio", 94, "myanimelist", "900000002");
  rating.run(anime, "myanimelist", 7.48, 10, "7.5/10", 98_412, null, today);
  section(anime, "popularity", "myanimelist", { rank: 1284, members: 241_530 });
  db.prepare("UPDATE work SET total = 13, release = 'ended', original_title = 'Yoru no Niwa no Hakobiya' WHERE id = ?").run(anime);
  section(anime, "facts", "myanimelist", facts(["format", "TV"], ["schedule", "Sundays at 00:30 (JST)"], ["runtime", "24 min"], ["start", "2025-04-06"], ["end", "2025-06-29"], ["based_on", "Light novel"], ["age_rating", "PG-13"]));
  db.close();
}

// A tiny invented Open Library Catalog, as a download leaves it (the schema of src-tauri/src/catalog/build.rs, version 1), so that offline a search shows rows of covers.
// Written just before its shot and removed right after: the other shots stay as they were, and the end of the smoke still finds no Catalog.
const INVENTED_BOOKS = [["The Glass Orchard Letters", 2019, "Ada Wren"], ["A House of Green Glass", 2008, "Tomas Feld"], ["Glassmakers of Low Tide", 2022, "Ines Marrow"], ["The Glass Cartographer", 1996, "Ola Brandt"], ["Sea Glass Weather", 2024, "Priya Lakeworth"]];
// One more, under a Portuguese title that the list does not have: by its code it is the seeded "Orbit of Ash". The search for "glass" does not find it.
const LISTED_BOOK = { id: 900000099, title: "Cinza em Órbita", year: 2012, creator: "Noa Velasquez" };
function plantCatalog(dir) {
  mkdirSync(join(dir, "catalogs"), { recursive: true });
  const at = join(dir, "catalogs", "openlibrary.db");
  const db = new DatabaseSync(at);
  db.exec(`CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
    CREATE TABLE work (id INTEGER PRIMARY KEY, media_type TEXT NOT NULL, title TEXT NOT NULL, original_title TEXT, year INTEGER, creator TEXT NOT NULL DEFAULT '', also TEXT NOT NULL DEFAULT '',
      genres TEXT NOT NULL DEFAULT '', total INTEGER, rating REAL, votes INTEGER, adult INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE code (source TEXT NOT NULL, code TEXT NOT NULL, work INTEGER NOT NULL, PRIMARY KEY (source, code)) WITHOUT ROWID;
    CREATE INDEX code_work ON code (work);
    CREATE VIRTUAL TABLE work_text USING fts5(title, original_title, creator, also, content='work', content_rowid='id', tokenize='unicode61 remove_diacritics 2');`);
  const work = db.prepare("INSERT INTO work (id, media_type, title, year, creator, votes) VALUES (?, 'book', ?, ?, ?, ?)");
  INVENTED_BOOKS.forEach(([title, year, creator], i) => work.run(900000001 + i, title, year, creator, 100 - i));
  work.run(LISTED_BOOK.id, LISTED_BOOK.title, LISTED_BOOK.year, LISTED_BOOK.creator, 1);
  db.exec("INSERT INTO work_text (work_text) VALUES ('rebuild')");
  // Built now, so that the refresh at open does not find it due.
  for (const [key, value] of [["schema", "1"], ["built_at", new Date().toLocaleString("sv")], ["cast", "0"]]) db.prepare("INSERT INTO meta VALUES (?, ?)").run(key, value);
  db.close();
  return at;
}

// Two invented works in progress for the cards of the Home: one with a few left, one all done. The seed below adds one with no total.
function progressing(dir) {
  const db = new DatabaseSync(join(dir, "mylarplist.db"));
  const now = new Date().toLocaleString("sv");
  const work = db.prepare("INSERT INTO work (media_type, title, year, status, total, added_on, changed_at) VALUES (?, ?, ?, 'in_progress', ?, ?, ?)");
  for (const [media_type, title, year, done, total] of [["series", "Saltmarsh Exchange", 2024, 40, 44], ["anime", "Lamplighter Garden", 2025, 13, 13]]) {
    const { lastInsertRowid: id } = work.run(media_type, title, year, total, isoDay(new Date()), now);
    db.prepare("INSERT INTO pass (work_id, started_on, done) VALUES (?, ?, ?)").run(id, daysAgo(30), done);
  }
  db.close();
}

async function seed(evaluate) {
  const make = async (media_type, title, extra = {}, then = {}) => {
    const { ok, err } = await call(evaluate, "create_work", { ...fresh(media_type, title, extra) });
    if (err) throw new Error(`seed ${title}: ${err}`);
    const id = ok.id;
    for (const [cmd, args] of Object.entries(then)) {
      const r = await call(evaluate, cmd, { id, ...args });
      if (r.err) throw new Error(`seed ${title} ${cmd}: ${r.err}`);
    }
    return id;
  };
  const done = (on) => ({ status: "finished", finished_on: on });
  const ids = {
    shining: await make("movie", "Salt Harbor", done(daysAgo(3)), { set_score: { score: 88 }, set_review: { review: "Slow, cold and beautiful. The last ten minutes stay with you." }, set_tags: { tags: ["favorite", "slow burn"] } }),
    orbit: await make("movie", "The Last Orbit", done(daysAgo(40)), { set_score: { score: 71 } }),
    ember: await make("movie", "Ember Night", { status: "dropped" }),
    moth: await make("anime", "Winter Moth", done(daysAgo(100)), { set_score: { score: 95 }, set_tags: { tags: ["favorite"] } }),
    garden: await make("anime", "Iron Garden", { status: "in_progress" }, { set_total: { total: 24 }, set_progress: { done: 9 } }),
    tide: await make("anime", "Paper Tide", {}),
    river: await make("manga", "Static River", { status: "in_progress" }, { set_total: { total: 120 }, set_progress: { done: 45 }, set_tags: { tags: ["favorite", "slow burn"] } }),
    ghost: await make("manga", "Copper Ghost", done(lastYear(3, 14)), { set_score: { score: 54 } }),
    winter: await make("manga", "Glass Winter", { status: "in_progress" }, { set_progress: { done: 12 } }),
    glass: await make("book", "The Quiet Glass", done(lastYear(9, 2)), { set_score: { score: 33 }, set_tags: { tags: ["favorite"] } }),
    ash: await make("book", "Orbit of Ash", done(daysAgo(200)), { set_score: { score: 62 } }),
    kingdom: await make("game", "Moth Kingdom", { status: "in_progress" }, { set_progress: { done: 14 } }),
    runner: await make("game", "Tide Runner", { status: "dropped" }),
    garden2: await make("book", "Static Garden", {}),
  };
  for (const [season, scores] of [[1, [72, 81, 90, 66]], [2, [85, 97, 54, 88, 100]]]) {
    await call(evaluate, "set_part_count", { id: ids.tide, unit: "episode", season, count: scores.length + 1 }); // the last one has no score
    for (const [i, score] of scores.entries()) await call(evaluate, "set_part_score", { id: ids.tide, at: { unit: "episode", season, number: i + 1 }, score });
  }
  await call(evaluate, "set_tag_color", { name: "favorite", color: "#e5484d" });
  await call(evaluate, "set_tag_color", { name: "slow burn", color: "#3e9b6a" });
  const made = await call(evaluate, "create_collection", { name: "Midnight Marathon", description: "Things to watch and read with the lights off, in this order." });
  for (const id of [ids.shining, ids.moth, ids.ghost, ids.glass]) await call(evaluate, "add_to_collection", { id: made.ok, workId: id });
}

async function shots(evaluate, send, out, dir) {
  mkdirSync(out, { recursive: true });
  await seed(evaluate);
  const frame = async (width, height) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  const ready = () => until(evaluate, "!!document.querySelector('nav') && performance.getEntriesByType('paint').length > 0");
  const snap = async (name, theme, narrow = "") => {
    await sleep(500);
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(out, `${name}-${theme}${narrow}.png`), Buffer.from(data, "base64"));
    console.log(`     ${name}-${theme}${narrow}.png`);
  };
  const reopen = async (change) => {
    const { ok } = await call(evaluate, "get_settings");
    const saved = await call(evaluate, "save_settings", { settings: { ...ok, ...change } });
    if (saved.err) throw new Error(saved.err);
    await evaluate("location.reload()");
    await ready();
  };
  const mark = (selector, text) => evaluate(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => e.textContent.includes(${JSON.stringify(text)})); if (e) e.dataset.shot = "1"; return !!e; })()`);
  const open = async (button) => { await click(evaluate, send, "nav button", button); await sleep(300); };
  // The work page of each synced work: its scores section in the middle of the window, then each other section from its top.
  const scores = async (label, narrow = "") => {
    for (const [title, name, more] of SYNCED) {
      await open("Everything");
      await click(evaluate, send, "[data-work]", title);
      if (!(await until(evaluate, `${heading(title)} && !!document.querySelector('section[aria-label="Score and ratings"] .nums')`))) throw new Error(`the scores of ${title} did not show`);
      await evaluate(`document.querySelector('section[aria-label="Score and ratings"]').scrollIntoView({ block: "center" })`);
      await snap(name, label, narrow);
      for (const [region, shot] of more) {
        const at = `document.querySelector('section[aria-label=${JSON.stringify(region)}]')`;
        if (!(await evaluate(`!!${at}`))) throw new Error(`${region} of ${title} did not show`);
        await evaluate(`${at}.scrollIntoView({ block: "start" })`);
        await snap(shot, label, narrow);
      }
    }
  };

  for (const [theme, label] of THEMES) {
    await frame(1280, 800);
    await reopen({ theme, menu_side: "left" });
    await snap("home", label);

    await open("Everything");
    await click(evaluate, send, "[data-work]", "Static River");
    if (!(await until(evaluate, heading("Static River")))) throw new Error("the work page did not open");
    await snap("work", label);
    await evaluate("document.querySelector('main').scrollTop = 1e6");
    await snap("work-more", label);
    await scores(label);

    await frame(1280, 2300);
    await open("Statistics");
    await snap("statistics", label);
    await frame(1280, 900);
    await open("Everything");
    await click(evaluate, send, "[data-work]", "Paper Tide");
    if (!(await until(evaluate, heading("Paper Tide")))) throw new Error("the work with scored episodes did not open");
    for (const view of ["Wrapped", "Timeline", "List", "Grid"]) { // Grid last: the page opens on it
      await click(evaluate, send, 'section[aria-label="Episodes and other parts"] .seg button', view);
      await evaluate(`document.querySelector('section[aria-label="Episodes and other parts"]').scrollIntoView({ block: "center" })`);
      await snap(`work-parts-${view.toLowerCase()}`, label);
    }
    await frame(1280, 800);

    await open("Everything");
    await click(evaluate, send, ".chip", "favorite");
    await until(evaluate, `${shown}.length === 4`);
    await snap("library-tag", label);

    // Typing alone asks no Source: the screen shows the hint. Enter is never sent to this field.
    await open("Everything");
    await press(send, "k", 75, CTRL);
    await type(send, "salt");
    if (!(await until(evaluate, `document.querySelector(".found")?.textContent.includes("Press Enter to search your Sources too.")`))) throw new Error("the hint did not show");
    await snap("search-hint", label);

    // The program is offline here (MYLARPLIST_OFFLINE), so Enter in the search field sends nothing out: that is the only reason it is pressed.
    for (const [kind, name, done] of [["movie", "search-no-ready", "No Source for movies is ready."], ["series", "search-no-answer", "could not be searched"]]) {
      await evaluate(`(() => { const s = document.querySelector("header select"); s.value = ${JSON.stringify(kind)}; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);
      await press(send, "k", 75, CTRL);
      await type(send, "salt");
      await enter(send);
      if (!(await until(evaluate, `!document.querySelector(".found [aria-busy=true]") && document.querySelector(".found [role=status]")?.textContent.includes(${JSON.stringify(done)})`))) throw new Error(`${name} did not show`);
      await snap(name, label);
    }
    const planted = plantCatalog(dir);
    await evaluate(`(() => { const s = document.querySelector("header select"); s.value = "book"; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);
    // A book of the list that only the Catalog knows by the typed word: it shows in "In your list" with its status. The list has its code only during this search, so that the other shots stay as they were.
    const list = (sql) => {
      const db = new DatabaseSync(join(dir, "mylarplist.db"));
      db.exec("PRAGMA busy_timeout = 5000"); // the program has the same file open
      const { changes } = db.prepare(sql).run(`OL${LISTED_BOOK.id}W`);
      db.close();
      if (changes !== 1) throw new Error(`${changes} rows changed: ${sql}`);
    };
    list("INSERT INTO work_code (work_id, source, code) SELECT id, 'openlibrary', ? FROM work WHERE title = 'Orbit of Ash'");
    await press(send, "k", 75, CTRL);
    await type(send, "cinza");
    await enter(send);
    const listed = `(() => {
      const mine = [...document.querySelectorAll('[aria-label="In your list"] [data-work]')];
      return mine.length === 1 && mine[0].querySelector("b").textContent === "Orbit of Ash" && mine[0].querySelector(".badge").textContent === "Read"
        && document.querySelector(".found [role=status]").textContent.trim() === "Everything found on Open Library, on this computer, was already in your list."
        && !document.querySelector(".found [aria-busy=true], .found [data-i]") && document.querySelector(".found").textContent.includes("could not be searched");
    })()`;
    if (!(await until(evaluate, listed))) throw new Error("search-listed did not show");
    await snap("search-listed", label);
    list("DELETE FROM work_code WHERE source = 'openlibrary' AND code = ?");
    // Its page and Back: the same answers, with the focus on its cover. The list no longer has its code, so a new search would not find it.
    // From the keyboard: the pointer stays where it was, and the next shots as they were.
    await evaluate(`document.querySelector('[aria-label="In your list"] [data-work]').focus()`);
    await enter(send);
    if (!(await until(evaluate, heading("Orbit of Ash")))) throw new Error("the listed book did not open from the search");
    await press(send, "ArrowLeft", 37, ALT);
    if (!(await until(evaluate, `${listed} && document.activeElement?.matches('[aria-label="In your list"] [data-work]')`))) throw new Error("Back did not bring the answers of the search");
    // The results as rows of covers: what is in the list with its status, then the Catalog's books. The next ready Source is the live Open Library: offline, it says it could not search.
    await press(send, "k", 75, CTRL);
    await type(send, "glass");
    await enter(send);
    if (!(await until(evaluate, `!document.querySelector(".found [aria-busy=true]") && document.querySelectorAll(".found [data-i]").length === ${INVENTED_BOOKS.length} && document.querySelector(".found")?.textContent.includes("could not be searched")`))) throw new Error("search-results did not show");
    await snap("search-results", label);
    if (theme === "dark") {
      await frame(480, 900); // the least window: only the rows scroll sideways
      await snap("search-results", label, "-480");
      await frame(1280, 800);
    }
    // The page of a result: to look adds nothing, and Back finds the results.
    const books = () => {
      const db = new DatabaseSync(join(dir, "mylarplist.db"), { readOnly: true });
      const { n } = db.prepare("SELECT COUNT(*) AS n FROM work").get();
      db.close();
      return n;
    };
    const before = books();
    await evaluate(`document.querySelector(".found [data-found]").focus()`);
    const looked = await evaluate(`document.activeElement.querySelector("b").textContent`);
    await enter(send);
    if (!(await until(evaluate, `${heading(looked)} && [...document.querySelectorAll(".add .btn")].map((b) => b.textContent).join() === "Planned,Reading,Read,Dropped" && !document.querySelector("main").textContent.includes("Getting the details") && !document.querySelector(".state + .btn")`))) throw new Error("the page of the result did not open");
    await snap("search-look", label);
    if (books() !== before) throw new Error("looking at a result changed the list");
    await press(send, "ArrowLeft", 37, ALT);
    if (!(await until(evaluate, `document.activeElement?.matches(".found [data-found]") && document.activeElement.querySelector("b").textContent === ${JSON.stringify(looked)}`))) throw new Error("Back from a result lost the focus");
    // The round buttons over the first book, from the keyboard, then its status menu. A Catalog hit is added offline too; Undo takes it out again, so the shots after these are as before.
    await evaluate(`document.querySelector(".found [data-i]").focus()`);
    await press(send, "Tab", 9);
    if (!(await until(evaluate, `document.activeElement?.dataset.act === "bookmark"`))) throw new Error("the cover actions did not take the focus");
    await snap("search-actions", label);
    await press(send, "Tab", 9);
    await enter(send);
    if (!(await until(evaluate, `document.activeElement?.getAttribute("role") === "menuitemradio"`))) throw new Error("the status menu did not open");
    await snap("search-menu", label);
    await press(send, "Escape", 27);
    await evaluate(`document.querySelector(".found [data-act=bookmark]").focus()`);
    await enter(send);
    if (!(await until(evaluate, `!!document.querySelector(".toasts [role=status] .btn")`))) throw new Error("the notice with Undo did not show");
    await snap("search-undo", label);
    await click(evaluate, send, ".toasts .btn", "Undo");
    if (!(await until(evaluate, `document.activeElement?.dataset.act === "bookmark" && document.querySelector(".toasts")?.textContent.includes("Undone.")`))) throw new Error("Undo did not take the book out");
    await sleep(6500); // "Undone." goes by itself: no shot after this one shows it
    // Discover offline: what each type needs or why its Source failed, then the invented books from A to Z.
    await open("Discover");
    if (!(await until(evaluate, `document.querySelectorAll("main .box").length === 5`))) throw new Error("Discover did not show");
    await snap("discover", label);
    await click(evaluate, send, "main .chip", "Books");
    await until(evaluate, "!!document.querySelector('main .seg')");
    await click(evaluate, send, "main .seg button", "A to Z");
    if (!(await until(evaluate, `document.querySelectorAll("main .grid li").length === ${INVENTED_BOOKS.length + 1}`))) throw new Error("the books from A to Z did not show");
    await snap("discover-az", label);
    rmSync(planted);
    await evaluate(`(() => { const s = document.querySelector("header select"); s.value = "all"; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);

    for (const page of ["Progress", "Statistics", "Journal", "Collections"]) {
      await open(page);
      await snap(page.toLowerCase(), label);
    }
    await mark("main button", "Midnight Marathon");
    await click(evaluate, send, "[data-shot]");
    await until(evaluate, "document.querySelector('textarea')?.value.includes('Things to watch')");
    await snap("collection", label);

    for (const tab of SETTINGS_TABS) {
      if (!(await settings(evaluate, send, tab))) throw new Error(`the ${tab} tab did not open`);
      await snap(`settings-${tab.split(" ")[0].toLowerCase()}`, label);
    }

    // Up to 900 px the menu is an icon rail.
    await frame(700, 900);
    await reopen({});
    await snap("home", label, "-narrow");
    await open("Everything");
    await click(evaluate, send, "[data-work]", "Static River");
    await until(evaluate, heading("Static River"));
    await snap("work", label, "-narrow");
    await scores(label, "-narrow");
    if (theme === "dark") {
      await frame(480, 900); // the least window: a 7-digit count must still fit its card
      await scores(label, "-480");
    }
    // The IMDb card with its Catalog section, in both themes (nothing is downloaded: the smoke is offline).
    await frame(1280, 800);
    if (!(await settings(evaluate, send, "Sources"))) throw new Error("the Sources tab did not open");
    await until(evaluate, "!!document.querySelector('[data-source]')");
    await click(evaluate, send, '[data-source="imdb"]');
    if (!(await until(evaluate, `document.querySelector(".open h2")?.textContent === "IMDb" && !!document.querySelector(".open section [role=status]")`))) throw new Error("the IMDb card did not open");
    await snap("settings-sources-imdb", label);
    if (theme === "dark") {
      // The Sources tab, the grid and the TMDB card, at both widths. Nothing is typed or saved.
      for (const [width, height, narrow] of [[1280, 800, ""], [700, 900, "-narrow"]]) {
        await frame(width, height);
        if (!(await settings(evaluate, send, "Sources"))) throw new Error("the Sources tab did not open");
        await until(evaluate, "!!document.querySelector('[data-source]')");
        await snap("settings-sources", label, narrow);
        await evaluate("document.querySelector('main').scrollTop = 1e6"); // the order of each type, under the grid
        await snap("settings-sources-order", label, narrow);
        await click(evaluate, send, '[data-source="tmdb"]');
        if (!(await until(evaluate, `document.querySelector(".open h2")?.textContent === "TMDB"`))) throw new Error("the TMDB card did not open");
        await snap("settings-sources-tmdb", label, narrow);
        await evaluate("document.querySelector('main').scrollTop = 1e6");
        await snap("settings-sources-tmdb-more", label, narrow);
      }
      // Settings › Scores in every score format, down to the window's least width: each band's range on one line inside its color.
      for (const format of ["hundred", "percent", "letters", "stars", "ten"]) { // ten last: the shots after these keep the default
        for (const [width, height, narrow] of [[1280, 800, ""], [480, 900, "-480"], [700, 900, "-narrow"]]) { // 700 last, as the shots after expect
          await frame(width, height);
          await reopen({ score_format: format });
          if (!(await settings(evaluate, send, "Scores"))) throw new Error("the Scores tab did not open");
          await snap(`settings-scores-${format}`, label, narrow);
        }
      }
      await reopen({ menu_side: "right" });
      await snap("home-menuright", label, "-narrow");
      await frame(1280, 800);
      await snap("home-menuright", label);
      await frame(640, 900);
      await reopen({ menu_side: "left" });
      await snap("home", label, "-640");
      await frame(1280, 800);
    }
  }
  await controlFits(evaluate, send, { frame, reopen, snap, open });
  await send("Emulation.clearDeviceMetricsOverride");
  return true;
}

// The ticket cut the score control in a window that was not maximized. Only a real window has widths, so it is looked at here: every format, at the widths where the columns change.
// Last of the tour, as it changes a score.
async function controlFits(evaluate, send, { frame, reopen, snap, open }) {
  const score = () => evaluate(`document.querySelector(".score [type=range]")?.getAttribute("aria-valuetext")`);
  const { id } = (await call(evaluate, "list_works")).ok.find((w) => w.title === "Static River");
  for (const text_size of [14, 18]) {
    for (const score_format of ["ten", "percent", "letters", "stars"]) {
      await call(evaluate, "set_score", { id, score: score_format === "percent" ? 100 : 97 }); // the longest readings: 100% and 4.75★
      await frame(1280, 800);
      await reopen({ theme: "dark", menu_side: "left", score_format, text_size });
      await open("Everything");
      await click(evaluate, send, "[data-work]", "Static River");
      if (!(await until(evaluate, heading("Static River")))) throw new Error("the work page did not open");
      for (const width of [1920, 1280, 1101, 901, 861, 721, 480]) {
        await frame(width, 900);
        await sleep(100);
        const cut = await evaluate(`(() => {
          const plate = document.querySelector(".stub").getBoundingClientRect(), main = document.querySelector("main");
          const out = [...document.querySelectorAll(".mine .in :is(button,input,select,p)")].filter((e) => e.getBoundingClientRect().right > plate.left + 0.5).map((e) => e.textContent || e.type);
          const text = document.querySelector(".stub strong").scrollWidth > plate.width;
          return [...out, text && "the score on the plate", main.scrollWidth > main.clientWidth && "the page, sideways"].filter(Boolean).join(", ");
        })()`);
        if (cut) throw new Error(`cut at ${width} px, ${score_format}, text ${text_size}: ${cut}`);
        if (text_size === 14 && [1280, 1101, 901, 480].includes(width) && ["letters", "stars"].includes(score_format)) await snap(`work-score-${score_format}`, "dark", `-${width}`);
      }
    }
  }
  // The pointer lands on the quarter under it, and an arrow moves by one.
  await frame(1280, 800);
  for (const [at, given] of [[4.95, "5 stars"], [4.8, "5 stars"], [4.7, "4.75 stars"], [0.1, "0.25 stars"], [2.05, "2.25 stars"], [2.2, "2.25 stars"]]) {
    const [x, y] = await evaluate(`(() => { const e = document.querySelector(".stars"); e.scrollIntoView({ block: "center" }); const r = e.getBoundingClientRect(); return [r.x + r.width * ${at} / 5, r.y + r.height / 2]; })()`);
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1 });
    if (!(await until(evaluate, `document.querySelector(".score [type=range]").getAttribute("aria-valuetext").startsWith("${given},")`))) throw new Error(`a click at ${at} of the five stars gave ${await score()}, not ${given}`);
  }
  await press(send, "ArrowRight", 39);
  if (!(await until(evaluate, `document.querySelector(".score [type=range]").getAttribute("aria-valuetext").startsWith("2.5 stars")`))) throw new Error(`the arrow gave ${await score()}`);
  await snap("work-score-given", "dark");
}

async function waitForTarget(child, failed) {
  for (let i = 0; i < 60; i++) {
    if (failed()) throw new Error(`could not start ${exe}: ${failed().message}`);
    if (child.exitCode !== null) {
      throw new Error("the program exited right after starting; another MyLarpList may already be running (close it) or its single-instance lock is still held");
    }
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      const page = list.find((p) => p.type === "page" && p.webSocketDebuggerUrl);
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await sleep(250);
  }
  throw new Error(`the program did not open the debug port ${PORT} within 15 s`);
}

async function connect(url) {
  const ws = new WebSocket(url);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = () => rej(new Error("websocket failed")); });
  let id = 0;
  const pending = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    pending.get(m.id)?.(m);
  };
  const send = (method, params = {}) => new Promise((res, rej) => {
    const n = ++id;
    pending.set(n, (m) => (m.error || m.result.exceptionDetails ? rej(new Error(JSON.stringify(m.error ?? m.result.exceptionDetails))) : res(m.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
  const evaluate = async (js) => {
    let timer;
    const late = new Promise((_, no) => (timer = setTimeout(no, 10_000, new Error(`the window did not answer within 10 s: ${js.slice(0, 120)}`))));
    try {
      return (await Promise.race([send("Runtime.evaluate", { expression: js, returnByValue: true, awaitPromise: true }), late])).result.value;
    } finally {
      clearTimeout(timer);
    }
  };
  return { send, evaluate, close: () => ws.close() };
}

// Starts the program on `dir`, runs the checks, stops the program. Returns true when everything passed.
async function run(label, dir, checks) {
  console.log(`-- ${label}`);
  if (await fetch(`http://127.0.0.1:${PORT}/json`).then(() => true, () => false)) {
    console.error(`FAIL port ${PORT} is already in use (another MyLarpList or a browser with a debug port); close it and try again`);
    return false;
  }
  if (!existsSync(exe)) {
    console.error(`FAIL ${exe} does not exist; build it first with: npx tauri build --no-bundle`);
    return false;
  }
  const started = Date.now();
  const child = spawn(exe, [], {
    env: { ...process.env, MYLARPLIST_DATA_DIR: dir, MYLARPLIST_OFFLINE: "1", WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
    stdio: "ignore",
  });
  const exited = new Promise((r) => child.once("exit", r));
  let spawnError = null;
  child.once("error", (e) => { spawnError = e; });
  let failed = false;
  try {
    const page = await connect(await waitForTarget(child, () => spawnError));
    // Until the page has painted once, WebView2 drops the clicks and keys sent to it, even with the screen already in the DOM.
    for (let i = 0; i < 150 && !(await page.evaluate("!!document.querySelector('#app > *') && performance.getEntriesByType('paint').length > 0")); i++) await sleep(100);
    for (const { name, fn } of checks) {
      const ok = await fn(page.evaluate, dir, page.send, child, started).catch((e) => { console.error(e.message); return false; });
      console.log(`${ok ? "ok  " : "FAIL"} ${name}`);
      failed ||= !ok;
    }
    page.close();
  } catch (e) {
    console.error(e.message);
    failed = true;
  } finally {
    if (child.exitCode === null) child.kill();
    await Promise.race([exited, sleep(5000)]); // the next run needs the debug port and the instance lock free
    await sleep(300);
  }
  return !failed;
}

const tmp = [];
const folder = () => { const d = mkdtempSync(join(tmpdir(), "mylarplist-smoke-")); tmp.push(d); return d; };
let ok = true;
try {
  const at = process.argv.indexOf("--shots");
  if (at > 0) {
    const out = process.argv[at + 1];
    if (!out) throw new Error("--shots needs a folder");
    const dir = folder();
    ok = await run("an empty list, to make the file", dir, []);
    if (ok) {
      synced(dir);
      progressing(dir);
      ok = await run("screenshots", dir, [{ name: "a PNG of every screen", fn: (evaluate, dir, send) => shots(evaluate, send, out, dir) }]);
    }
  } else if (process.argv.includes("--big")) {
    const dir = folder();
    if (!(await run("an empty list, to make the file", dir, []))) {
      console.log("FAIL the program did not make its list, so there is nothing to measure");
      ok = false;
    } else {
      fill(dir);
      rmSync(join(dir, "backups"), { recursive: true }); // so that the next opening is the first of the day, and makes the daily copy
      ok = (await run(`${BIG} works, first opening of the day`, dir, big)) && ok;
      ok = (await run(`${BIG} works, opened again the same day`, dir, big.slice(0, 1))) && ok;
    }
  } else {
    const good = folder();
    mkdirSync(join(good, "covers"));
    writeFileSync(join(good, "covers", "own-1-1.png"), PNG);
    writeFileSync(join(good, "outside.png"), PNG);
    ok = (await run("healthy data folder", good, healthy)) && ok;

    const mine = folder();
    ok = (await run("adding a work, then killed", mine, adding)) && ok;
    ok = (await run("the same folder, then closed", mine, killed)) && ok;
    ok = (await run("the same folder again", mine, closed)) && ok;

    ok = (await run("progress, journal and themes", folder(), pages)) && ok;

    // A work from a Source, checked long ago: offline, the check at open does not run, so nothing about it changes and no Source is asked.
    const sourced = folder();
    ok = (await run("an empty list, to make the file", sourced, [])) && ok;
    const LONG_AGO = "2026-01-01 10:00:00";
    let db = new DatabaseSync(join(sourced, "mylarplist.db"));
    const { lastInsertRowid: id } = db
      .prepare("INSERT INTO work (media_type, title, status, added_on, changed_at, source, fetched_at, checked_at) VALUES ('series', 'From a Source', 'finished', '2026-01-01', ?, 'tvmaze', ?, ?)")
      .run(LONG_AGO, LONG_AGO, LONG_AGO);
    db.prepare("INSERT INTO pass (work_id) VALUES (?)").run(id);
    db.prepare("INSERT INTO work_code (work_id, source, code) VALUES (?, 'tvmaze', '169')").run(id);
    db.close();
    ok = (await run("the same folder, with a work from a Source", sourced, [])) && ok;
    db = new DatabaseSync(join(sourced, "mylarplist.db"));
    const left = db.prepare("SELECT checked_at FROM work WHERE id = ?").get(id)?.checked_at === LONG_AGO;
    const quiet = db.prepare("SELECT (SELECT count(*) FROM news) + (SELECT count(*) FROM source_status) AS n").get().n === 0;
    db.close();
    console.log(`${left && quiet ? "ok  " : "FAIL"} offline, the check at open changed no checked_at, wrote no news and asked no Source`);
    ok = left && quiet && ok;

    const bad = folder();
    const garbage = Buffer.from("this is text, not a database");
    writeFileSync(join(bad, "mylarplist.db"), garbage);
    ok = (await run("damaged database file", bad, damaged)) && ok;
    const untouched = readFileSync(join(bad, "mylarplist.db")).equals(garbage) && readdirSync(bad).join() === "mylarplist.db";
    console.log(`${untouched ? "ok  " : "FAIL"} the damaged file is byte for byte the same and nothing was added next to it`);
    ok = untouched && ok;

    const odd = folder();
    writeFileSync(join(odd, "covers"), "a file where the folder should be");
    ok = (await run("a file named covers in the data folder", odd, blocked)) && ok;
  }
  // The smoke is offline and never presses Download, Resume or Update: no Catalog may have been fetched or built.
  const fetched = tmp.flatMap((d) => {
    const at = join(d, "catalogs");
    const left = existsSync(join(at, "downloads")) ? readdirSync(join(at, "downloads")) : [];
    return [...left, ...(existsSync(at) ? readdirSync(at).filter((f) => f.endsWith(".db")) : [])].map((f) => join(at, f));
  });
  console.log(`${fetched.length ? "FAIL" : "ok  "} nothing of a Catalog was downloaded or built${fetched.length ? `: ${fetched.length} file(s) left` : ""}`);
  ok = !fetched.length && ok;
} finally {
  for (const d of tmp) try { rmSync(d, { recursive: true, force: true }); } catch {}
}
if (ok) console.log("smoke: ok");
process.exit(ok ? 0 : 1);
