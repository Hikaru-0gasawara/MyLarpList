// End-to-end smoke test: runs the built program on a few data folders and inspects its window over the WebView2 debug port.
// Some runs share a data folder, so that what was saved is read by another process. To add a check to one of the lists:
// check(list, name, async (evaluate, dir, send, child, started) => boolean). `send` calls a method of the debug protocol, for
// real keys and clicks; `child` is the running program, started at `started` (Date.now()).
// With --big it runs only the measurements of a long list.
// With --shots <folder> it seeds invented works in a temporary folder and saves a PNG of every screen, in three themes, for a visual review.
import { spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { crc32, deflateSync } from "node:zlib";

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
const suggesting = [];
const importing = [];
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
const S = ["s", 83, CTRL];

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
  await topic(evaluate, send, "Horror");
  if (!(await until(evaluate, `${shown}.length === 2`))) return false;
  // Esc leaves the filters as they were, and what was checked meanwhile is dropped.
  await click(evaluate, send, FUNNEL);
  await click(evaluate, send, "dialog[open] label", "Adventure");
  await press(send, "Escape", 27);
  if (!(await until(evaluate, `!document.querySelector("dialog[open]") && document.activeElement?.matches("${FUNNEL}") && ${shown}.length === 2`))) throw new Error("Esc did not leave the filters as they were");
  await evaluate("document.querySelector('[data-work]').click()");
  if (!(await until(evaluate, "document.querySelector('h1').textContent === 'The Shining'"))) return false;
  await press(send, "ArrowLeft", 37, ALT);
  return until(evaluate, `${shown}.length === 2 && !!document.querySelector('.chips [aria-label="Remove the filter: Horror"]')`);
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
  // As a person does, it presses what has come to rest and is in sight, not still under what opens over it: `inert` is the picture of something that is going away.
  const at = await evaluate(`(async () => {
    const rest = () => new Promise((r) => setTimeout(r, 34));
    const find = () => [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => !e.closest("[inert]") && e.textContent.trim().startsWith(${JSON.stringify(text)}));
    for (let i = 0; i < 30 && !find(); i++) await rest();
    const e = find();
    if (!e) return null;
    const middle = () => { e.scrollIntoView({ block: "center" }); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; };
    for (let [i, was] = [0, null]; i < 60 && (String(was) !== String(middle()) || !e.contains(document.elementFromPoint(...was))); i++) {
      was = middle();
      await rest();
    }
    return middle();
  })()`);
  if (!at) throw new Error(`nothing to click: ${selector} ${text}`);
  const [x, y] = at;
  for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: type === "mouseMoved" ? "none" : "left", clickCount: 1 });
};
const type = (send, text) => send("Input.insertText", { text });
/** One of the choices behind Options, on the Calendar. The panel is closed after it, to leave the page in sight. */
const option = async (evaluate, send, selector, text) => {
  await click(evaluate, send, ".tools .btn", "Options");
  await until(evaluate, "!!document.querySelector('.tools .float')");
  await click(evaluate, send, `.tools .float ${selector}`, text);
  if (await evaluate("!!document.querySelector('.tools .float:not([inert])')")) await press(send, "Escape", 27);
};
const FUNNEL = "main .btn.sq[aria-haspopup=dialog]";
// Checks these in the window of the filters, and applies them.
const topic = async (evaluate, send, ...names) => {
  await click(evaluate, send, FUNNEL);
  for (const name of names) {
    await until(evaluate, `[...document.querySelectorAll("dialog[open] label")].some((l) => l.textContent.trim().startsWith(${JSON.stringify(name)}))`);
    await click(evaluate, send, "dialog[open] label", name);
  }
  await click(evaluate, send, "dialog[open] .btn.main");
};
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
const stub = "[...document.querySelectorAll('.stub > *')].map((e) => e.value ?? e.textContent).join()";
const review = "document.querySelector('.cols textarea')?.value";

check(adding, "Hereditary is added by hand with the keyboard, and its page opens", async (evaluate, _dir, send) => {
  await click(evaluate, send, ".empty button", "Add by hand");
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

// The names under the numbers are pressed, not the numbers: all of the stub and of the plate is the field.
check(adding, "a score is typed over the big one on the stub, which is all a field", async (evaluate, _dir, send) => {
  const selected = "document.activeElement.selectionEnd - document.activeElement.selectionStart === document.activeElement.value.length";
  await click(evaluate, send, ".stub span");
  if (!(await until(evaluate, `document.activeElement.matches(".stub input") && ${selected}`))) return false;
  await type(send, "6.7");
  if (!(await until(evaluate, `${stub} === "6.7,Six Seven" && document.querySelector(".num .field").value === "6.7"`))) return false;
  await enter(send);
  if (!(await until(evaluate, `document.activeElement.matches(".stub input") && ${selected}`))) return false;
  await type(send, "9.2"); // over the one just given
  await enter(send);
  if (!(await until(evaluate, `${stub} === "9.2,Awesome"`))) return false;
  await sleep(300);
  return (await call(evaluate, "list_works")).ok[0].score === 92;
});

check(adding, "a review is typed, and the program is killed 700 ms later without leaving the field", async (evaluate, _dir, send, child) => {
  await click(evaluate, send, ".cols textarea");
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
  await click(evaluate, send, ".cols textarea");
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
  const rows = `document.querySelectorAll(".tier:not([inert] *)").length`; // not those of the page that is still fading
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
    await click(evaluate, send, ".fields label", label);
    await type(send, n);
    await enter(send);
    await sleep(300);
  }
  await page(evaluate, send, "Progress");
  return until(evaluate, `${heading("Progress")} && document.querySelector("main").textContent.includes("7 chapters left")`);
});

check(pages, "Ctrl+S hides the menu, also after a reload, and the numbers still open its pages and types", async (evaluate, _dir, send) => {
  const wide = "document.querySelector('main').getBoundingClientRect().width === innerWidth";
  await press(send, ...S);
  if (!(await until(evaluate, `!document.querySelector("nav") && ${wide}`))) return false;
  await evaluate("location.reload()");
  if (!(await until(evaluate, `!!document.querySelector("header .show") && !document.querySelector("nav") && ${wide}`))) return false;
  await press(send, "3", 51, CTRL);
  if (!(await until(evaluate, heading("Progress")))) return false;
  await press(send, "2", 50, ALT);
  if (!(await until(evaluate, heading("Movies")))) return false;
  await press(send, "n", 78, CTRL);
  if (!(await until(evaluate, "document.activeElement?.name === 'title'"))) return false;
  await press(send, ",", 188, CTRL);
  if (!(await until(evaluate, heading("Settings")))) return false;
  await press(send, ...S);
  return until(evaluate, `!!document.querySelector("nav") && !document.querySelector("header .show") && !(${wide})`);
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
check(pages, "a schedule made on the Calendar shows its dates, survives a new start of the page and can be deleted", async (evaluate, _dir, send) => {
  await click(evaluate, send, "nav button", "Calendar");
  if (!(await until(evaluate, `${heading("Calendar")} && !!document.querySelector("main table")`))) return false;
  await option(evaluate, send, ".btn", "New schedule");
  if (!(await until(evaluate, "document.activeElement?.closest('dialog[open]') && document.activeElement.tagName === 'INPUT'"))) return false;
  await type(send, "Smoke Radio");
  for (const day of ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]) if (!(await evaluate(`[...document.querySelectorAll("dialog .chip")].find((c) => c.textContent === "${day}").ariaPressed === "true"`))) await click(evaluate, send, "dialog .chip", day);
  await click(evaluate, send, "dialog .btn.main", "Add schedule");
  const row = `document.querySelector(".own")?.textContent`;
  if (!(await until(evaluate, `!document.querySelector("dialog[open]") && ${row}?.includes("Every day") && document.querySelectorAll("main [data-date]").length > 0`))) return false;
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await click(evaluate, send, "nav button", "Calendar");
  if (!(await until(evaluate, `${row}?.includes("Smoke Radio")`))) return false;
  await click(evaluate, send, ".own .btn", "Edit");
  await until(evaluate, "!!document.querySelector('dialog[open] .quiet')");
  await click(evaluate, send, "dialog .quiet", "Delete schedule");
  return until(evaluate, `!document.querySelector(".own") && document.activeElement?.tagName === "H1"`);
});

check(pages, "what comes out shows on the Calendar and by season, and the switch hides it for good", async (evaluate, dir, send) => {
  plantReleased(dir);
  await evaluate("location.reload()");
  await until(evaluate, "!!document.querySelector('nav')");
  await click(evaluate, send, "nav button", "Calendar");
  await until(evaluate, heading("Calendar"));
  await option(evaluate, send, ".seg button", "Season");
  if (!(await until(evaluate, `document.querySelectorAll("main section .poster").length >= 10 && document.body.textContent.includes("Endless Harbor")`))) return false;
  // The menu of a cover with a countdown opens at its button.
  if (!(await until(evaluate, `!!document.querySelector("main li:has(.clock) .acts button[aria-haspopup=menu]")`))) return false;
  await click(evaluate, send, "main li:nth-child(3):has(.clock) .acts button[aria-haspopup=menu]");
  if (!(await until(evaluate, `!!document.querySelector(".menu[role=menu]")`))) return false;
  const far = await evaluate(`(() => { const [m, b] = [".menu[role=menu]", "main li:nth-child(3) .acts button[aria-haspopup=menu]"].map((s) => document.querySelector(s).getBoundingClientRect()); return Math.max(Math.abs(m.left - b.left), Math.min(Math.abs(m.top - b.bottom), Math.abs(m.bottom - b.top))); })()`);
  if (far > 200) throw new Error(`the menu of a cover opened ${far} px away from its button`);
  await press(send, "Escape", 27);
  await option(evaluate, send, ".seg button", "Month");
  if (!(await until(evaluate, `document.querySelectorAll("main .new").length > 5 && document.body.textContent.includes("Harbor Lights")`))) return false;
  await option(evaluate, send, ".switch", "New releases");
  if (!(await until(evaluate, `!document.querySelector("main .new")`))) return false;
  await evaluate("location.reload()");
  await until(evaluate, "!!document.querySelector('nav')");
  await click(evaluate, send, "nav button", "Calendar");
  const off = await until(evaluate, `!!document.querySelector("main table") && !document.querySelector("main .new") && document.querySelector(".tools .btn .count")?.textContent === "1"`);
  await option(evaluate, send, ".switch", "New releases");
  return off && until(evaluate, `document.querySelectorAll("main .new").length > 5`);
});

check(pages, "the volumes of a manga are counted, one gets a score and a review, and both are stored", async (evaluate, _dir, send) => {
  const { ok } = await call(evaluate, "create_work", fresh("manga", "Lantern Road"));
  await evaluate("location.reload()");
  await until(evaluate, "!!document.querySelector('nav')");
  await library(evaluate, send);
  await click(evaluate, send, "[data-work]", "Lantern Road");
  if (!(await until(evaluate, "!!document.querySelector('[aria-label=\"Episodes and other parts\"] form input')"))) return false;
  await click(evaluate, send, '[aria-label="Episodes and other parts"] form input');
  await type(send, "12");
  await enter(send);
  if (!(await until(evaluate, "document.querySelectorAll('.cell').length === 12"))) return false;
  // The chosen one is ready to be typed, and Enter goes back to the cells, where the arrows find the next one.
  await click(evaluate, send, ".cell[data-i='1']");
  if (!(await until(evaluate, "document.activeElement.matches('.editor .plate')"))) return false;
  await enter(send);
  if (!(await until(evaluate, "document.activeElement.dataset.i === '1'"))) return false;
  await press(send, "ArrowDown", 40);
  await enter(send);
  if (!(await until(evaluate, "document.activeElement.matches('.editor .plate') && document.querySelector('.side select').value === '2'"))) return false;
  await type(send, "8.7");
  await enter(send);
  if (!(await until(evaluate, "document.activeElement.dataset.i === '2'"))) return false;
  await click(evaluate, send, ".editor textarea");
  await type(send, "The best one.");
  await click(evaluate, send, ".cell[data-i='5']"); // before the text is saved by itself: it must go to the volume it was typed for
  if (!(await until(evaluate, "document.querySelector(\".cell[data-i='2']\").textContent.trim() === '8.7'"))) return false;
  await sleep(700);
  const { parts, score } = (await call(evaluate, "get_work", { id: ok.id })).ok;
  const told = parts.filter((p) => p.score !== null || p.review).map((p) => `${p.unit} ${p.number}: ${p.score} ${p.review}`).join();
  return told === "volume 3: 87 The best one." && score === null;
});

const drag = async (send, ...points) => {
  const [first, ...rest] = points;
  const mouse = (type, [x, y], button) => send("Input.dispatchMouseEvent", { type, x, y, button, buttons: button === "none" ? 0 : 1, clickCount: 1 });
  await mouse("mouseMoved", first, "none");
  await mouse("mousePressed", first, "left");
  for (const p of rest) await mouse("mouseMoved", p, "left");
  await mouse("mouseReleased", points.at(-1), "left");
};

check(pages, "a note is drawn and written on, gets a photo, and all of it is stored and shown again", async (evaluate, dir, send) => {
  await library(evaluate, send);
  await click(evaluate, send, "[data-work]", "Lantern Road");
  await until(evaluate, "!!document.querySelector('[data-notes]')");
  await click(evaluate, send, "[data-notes]");
  await until(evaluate, "!!document.querySelector('.new')");
  await click(evaluate, send, ".new");
  if (!(await until(evaluate, "!!document.querySelector('.sheet')"))) return false;
  await type(send, "Why it works");
  const tool = (name) => click(evaluate, send, `.tools [aria-label="${name}"]`);
  await tool("Pen");
  const [x, y] = await evaluate("(() => { const r = document.querySelector('.sheet').getBoundingClientRect(); return [r.x, r.y]; })()");
  await drag(send, [x + 40, y + 60], [x + 80, y + 90], [x + 120, y + 60], [x + 180, y + 100]);
  await tool("Post-it");
  await drag(send, [x + 260, y + 60]);
  await type(send, "The harbor chapter.");
  // A photo, as when it is pasted.
  await evaluate(`(() => {
    const bytes = Uint8Array.from(atob(${JSON.stringify(PNG.toString("base64"))}), (c) => c.charCodeAt(0));
    const data = new DataTransfer();
    data.items.add(new File([bytes], "a.png", { type: "image/png" }));
    document.activeElement.blur();
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  })()`);
  if (!(await until(evaluate, "document.querySelector('.photo img')?.naturalWidth === 1"))) return false;
  await sleep(900);
  const id = (await call(evaluate, "list_works")).ok.find((w) => w.title === "Lantern Road").id;
  const [note] = (await call(evaluate, "list_notes", { workId: id })).ok;
  const { items } = JSON.parse(note.body);
  const photo = items.find((i) => i.t === "photo")?.file;
  console.log(`     ${note.title}: ${items.map((i) => i.t).join()} ${photo}`);
  if (note.title !== "Why it works" || items.map((i) => i.t).join() !== "pen,sticky,photo" || items[1].text !== "The harbor chapter." || items[0].pts.length < 6) return false;
  if (!existsSync(join(dir, "covers", photo))) return false;
  await click(evaluate, send, "main .back");
  if (!(await until(evaluate, `${heading("Lantern Road")} && document.activeElement?.matches("[data-notes]")`))) return false;
  await click(evaluate, send, "[data-notes]");
  return until(evaluate, "document.querySelectorAll('.piece').length === 2 && !!document.querySelector('g.pen') && document.querySelector('.sticky textarea').value === 'The harbor chapter.'");
});

check(pages, "a canvas holds works tied by an arrow and a group that takes them along, zooms, opens a work and comes back to it, and has its card at the start", async (evaluate, _dir, send) => {
  const ids = [];
  for (const [type, title] of [["movie", "Canvas Harbor"], ["book", "Canvas Lantern"]]) ids.push((await call(evaluate, "create_work", fresh(type, title))).ok.id);
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav button')"))) return false;
  await click(evaluate, send, "nav button", "Canvas");
  if (!(await until(evaluate, "!!document.querySelector('main .new')"))) return false;
  await click(evaluate, send, "main .new");
  if (!(await until(evaluate, "document.activeElement?.matches('.pop .field')"))) return false;
  await type(send, "Harbors");
  await press(send, "Enter", 13);
  if (!(await until(evaluate, "document.activeElement?.matches('[data-name]')"))) return false;
  await click(evaluate, send, ".tools .named", "Work");
  for (const title of ["Canvas Harbor", "Canvas Lantern"]) {
    await type(send, title);
    if (!(await until(evaluate, `document.querySelectorAll(".pop li button").length === 1`))) return false;
    await press(send, "Enter", 13);
    await evaluate("document.querySelector('.pop input').select()");
  }
  await press(send, "Escape", 27);
  const mid = (id) => evaluate(`(() => { const r = document.querySelector('.piece[data-work="${id}"]').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.width]; })()`);
  const [a, b] = [await mid(ids[0]), await mid(ids[1])];
  // The pointer is held by the sheet, so only here is it known that the arrow finds the pieces.
  await click(evaluate, send, '.tools [aria-label^="Arrow"]');
  await drag(send, [a[0], a[1]], [(a[0] + b[0]) / 2, a[1] + 40], [b[0], b[1]]);
  if (!(await until(evaluate, "document.activeElement?.matches('g.arrow')"))) return false;
  await press(send, "Enter", 13);
  await type(send, "inspired");
  await press(send, "Escape", 27);
  await click(evaluate, send, '.tools [aria-label^="Group"]');
  await drag(send, [a[0] - 160, a[1] - 120], [a[0], a[1]], [b[0] + 160, b[1] + 110]);
  await type(send, "Harbor towns");
  await press(send, "Escape", 27);
  // By its background, near its edge: both works come along, and the arrow with them.
  await drag(send, [a[0] - 150, a[1] + 95], [a[0] - 130, a[1] + 105], [a[0] - 90, a[1] + 125]);
  const moved = await mid(ids[1]);
  if (Math.abs(moved[0] - b[0] - 60) > 2 || Math.abs(moved[1] - b[1] - 30) > 2) return false;
  await send("Input.dispatchMouseEvent", { type: "mouseWheel", x: moved[0], y: moved[1], deltaX: 0, deltaY: 200 });
  await sleep(200);
  let small = await mid(ids[1]);
  console.log(`     a work of ${Math.round(moved[2])} px is ${Math.round(small[2])} px after the wheel`);
  if (small[2] >= moved[2] || Math.abs(small[0] - moved[0]) > 1) return false;
  // A click and then a drag at once are two clicks for the browser, but not for the person.
  const mouse = (type, x, y, clickCount) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount });
  await mouse("mousePressed", small[0], small[1], 1);
  await mouse("mouseReleased", small[0], small[1], 1);
  await mouse("mousePressed", small[0], small[1], 2);
  await mouse("mouseMoved", small[0] + 20, small[1], 2);
  await mouse("mouseReleased", small[0] + 20, small[1], 2);
  await sleep(200);
  const swept = await mid(ids[1]).catch(() => null);
  if (!swept || Math.abs(swept[0] - small[0] - 20) > 1) return false;
  small = swept;
  await sleep(700);
  const [sheet] = (await call(evaluate, "list_canvases")).ok;
  const { items } = JSON.parse((await call(evaluate, "open_canvas", { id: sheet.id })).ok.body);
  console.log(`     ${items.map((i) => i.t).join()}`);
  const [one, two, line, group] = items;
  if (items.map((i) => i.t).join() !== "work,work,arrow,group" || line.from !== one.id || line.to !== two.id || line.text !== "inspired" || group.text !== "Harbor towns") return false;
  for (const clickCount of [1, 2]) for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: small[0], y: small[1], button: "left", clickCount });
  if (!(await until(evaluate, heading("Canvas Lantern")))) return false;
  await press(send, "ArrowLeft", 37, ALT);
  if (!(await until(evaluate, `document.activeElement?.matches('.piece[data-work="${ids[1]}"]')`))) return false;
  const back = await mid(ids[1]);
  if (Math.abs(back[0] - small[0]) > 1 || Math.abs(back[2] - small[2]) > 1) return false; // seen from where it was left
  await click(evaluate, send, "nav button", "Canvas");
  const card = "document.querySelector('main [data-canvas]')";
  if (!(await until(evaluate, `${card}?.title === "Harbors" && ${card}.textContent.includes("2 works") && ${card}.querySelectorAll(".art").length === 2`))) return false;
  await click(evaluate, send, "main [data-canvas]");
  if (!(await until(evaluate, "document.querySelectorAll('.piece[data-work]').length === 2"))) return false;
  await press(send, "ArrowLeft", 37, ALT);
  return until(evaluate, `!!${card} && document.activeElement === ${card}`);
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
    if (!(await until(evaluate, `${heading("Discover")} && document.querySelectorAll("main section").length === 5 && document.querySelectorAll("main .lack").length === 5 && document.querySelector("main").textContent.includes("Movies need a free TMDB key")`))) return false;
    await topic(evaluate, send, "Books", "A to Z");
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

check(pages, "a cover changes its status when it is let go over one, by its ribbon too, and goes into a folder that is there after a new start of the page", async (evaluate, _dir, send) => {
  const { id } = (await call(evaluate, "create_work", fresh("movie", "Held"))).ok;
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await page(evaluate, send, "Movies");
  const it = `document.querySelector('[data-work="${id}"]')`;
  if (!(await until(evaluate, `!!${it}`))) return false;
  const status = (want) => until(evaluate, `window.__TAURI_INTERNALS__.invoke("list_works").then((all) => all.find((w) => w.id === ${id}).status === ${JSON.stringify(want)})`);
  const middle = (js) => evaluate(`(() => { const r = ${js}.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  const mouse = (type, [x, y], buttons) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1 });
  const carry = async (to) => {
    const [x, y] = await middle(it);
    await mouse("mousePressed", [x, y], 1);
    for (const by of [4, 12, 24]) await mouse("mouseMoved", [x + by, y + by], 1);
    await sleep(500); // the tray comes in
    const place = await middle(`document.querySelector(${JSON.stringify(to)})`);
    await mouse("mouseMoved", place, 1);
    await mouse("mouseReleased", place, 0);
  };
  await carry(".tray [data-drop=dropped]");
  if (!(await status("dropped"))) return false;
  if (!(await until(evaluate, `getComputedStyle(${it}.querySelector(".ribbon svg")).color === "rgb(255, 255, 255)"`))) return false; // its sign, in every theme
  await sleep(600);
  await click(evaluate, send, `[data-work="${id}"] .ribbon`);
  if (!(await until(evaluate, "!!document.querySelector('.hang [role=menuitem]')"))) return false;
  await click(evaluate, send, ".hang [role=menuitem]", "Planned");
  if (!(await status("planned"))) return false;
  const folder = await call(evaluate, "save_folder", { id: null, mediaType: "movie", look: { name: "Drawer", icon: "star", color: "#1f8a8a" }, works: [] });
  await evaluate("location.reload()");
  if (!folder.ok || !(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await page(evaluate, send, "Movies");
  if (!(await until(evaluate, `!!document.querySelector("[data-folder]") && !!${it}`))) return false;
  await sleep(600);
  await carry("[data-folder]");
  if (!(await until(evaluate, `!${it} && document.querySelector("[data-folder]").textContent.includes("1 work")`))) return false;
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await page(evaluate, send, "Movies");
  await until(evaluate, "!!document.querySelector('[data-folder]')");
  await click(evaluate, send, "[data-folder]");
  const inside = await until(evaluate, `!!${it} && document.querySelector("main h2")?.textContent === "Drawer"`);
  // As it was, for the checks after this one.
  await call(evaluate, "delete_folder", { id: folder.ok });
  await call(evaluate, "delete_work", { id });
  await evaluate("location.reload()");
  return inside && until(evaluate, "!!document.querySelector('nav')");
});

check(pages, "a card of Continue opens its work from anywhere on it, its +1 counts one more, and the mouse drags the row", async (evaluate, _dir, send) => {
  for (const n of [1, 2, 3, 4, 5]) await call(evaluate, "create_work", fresh("manga", `In Hand ${n}`, { status: "in_progress" }));
  await evaluate("location.reload()");
  const row = "ul[aria-label=Continue]", card = `${row} .card[aria-label^="In Hand 5"]`;
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await page(evaluate, send, "Home");
  if (!(await until(evaluate, `!!document.querySelector('${card}')`))) return false;
  await click(evaluate, send, `${card} + .plus`);
  if (!(await until(evaluate, `document.querySelector('${card}').textContent.includes("1 chapter")`))) return false;
  const [x, y] = await evaluate(`(() => { const r = document.querySelector('${card}').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  const mouse = (type, by, buttons) => send("Input.dispatchMouseEvent", { type, x: x - by, y, button: "left", buttons, clickCount: 1 });
  await mouse("mousePressed", 0, 1);
  for (const by of [20, 60, 100]) await mouse("mouseMoved", by, 1);
  await mouse("mouseReleased", 100, 0);
  if (!(await until(evaluate, `document.querySelector('${row}').scrollLeft >= 100 && ${heading("Home")}`))) return false;
  await click(evaluate, send, card);
  return until(evaluate, heading("In Hand 5"));
});

// What Discover kept of today is shown without a call: the reasons and the order are made from the scores of the list.
check(suggesting, "Discover suggests from the scores, a hidden work leaves it, comes back with Undo, and can be put back from Settings", async (evaluate, _dir, send) => {
  for (const [i, title] of ["Salt Harbor", "Hollow Lantern", "The Quiet Glass"].entries()) {
    const { ok } = await call(evaluate, "create_work", fresh(i ? "book" : "movie", title, { topics: ["Horror"], status: "finished" }));
    await call(evaluate, "set_score", { id: ok.id, score: 95 - i * 5 });
  }
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await click(evaluate, send, "nav button", "Discover");
  const first = `document.querySelector("article.big")?.textContent`;
  if (!(await until(evaluate, `${first}?.includes("You gave Salt Harbor 9.5 and Hollow Lantern 9.0.")`))) return false;
  // Next passes one over without hiding it, and the queue is where it was after the window opens again.
  const title = `document.querySelector("article.big h2")?.textContent`;
  const passed = await evaluate(title);
  await click(evaluate, send, "article.big .solid");
  if (!(await until(evaluate, `${title} && ${title} !== ${JSON.stringify(passed)}`))) return false;
  const next = await evaluate(title);
  if ((await call(evaluate, "list_hidden")).ok.length || (await call(evaluate, "get_queue")).ok?.at !== 1) return false;
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')"))) return false;
  await click(evaluate, send, "nav button", "Discover");
  if (!(await until(evaluate, `${title} === ${JSON.stringify(next)}`))) return false;
  await click(evaluate, send, "main .seg button", "Suggestions");
  const cards = `[...document.querySelectorAll("article h2")].map((h) => h.textContent)`;
  if (!(await until(evaluate, `${cards}.length > 4`))) return false;
  const [hid] = await evaluate(cards);
  const gone = `!${cards}.includes(${JSON.stringify(hid)})`;
  await evaluate(`document.querySelector("article .quiet").focus()`);
  await enter(send);
  if (!(await until(evaluate, `${gone} && document.activeElement?.textContent === ${cards}[0]`))) return false;
  if ((await call(evaluate, "list_hidden")).ok?.[0]?.title !== hid) return false;
  await click(evaluate, send, ".toasts .btn", "Undo");
  if (!(await until(evaluate, `${cards}[0] === ${JSON.stringify(hid)}`)) || (await call(evaluate, "list_hidden")).ok.length) return false;
  await click(evaluate, send, "article .quiet");
  await until(evaluate, gone);
  if (!(await settings(evaluate, send, "Menu and pages"))) return false;
  if (!(await until(evaluate, `document.querySelectorAll('ul[aria-label="Not interested"] li').length === 1`))) return false;
  await click(evaluate, send, 'ul[aria-label="Not interested"] button', "Show again");
  return (await until(evaluate, `!document.querySelector('ul[aria-label="Not interested"]')`)) && !(await call(evaluate, "list_hidden")).ok.length;
});

check(suggesting, "New releases shows the lists that were kept, each work with its day", async (evaluate, _dir, send) => {
  await click(evaluate, send, "nav button", "Discover");
  if (!(await until(evaluate, `${heading("Discover")} && !!document.querySelector("main:not([inert]) .seg")`))) return false;
  await click(evaluate, send, "main .seg button", "New releases");
  const lists = `[...document.querySelectorAll("main section h2")].map((h) => h.textContent).join()`;
  return until(evaluate, `${lists} === "Movies in theaters,Movies coming soon,Series: premieres and new seasons,Books people are reading this week" && document.querySelector("main").textContent.includes("New season, ")`);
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

// An invented Audiobookshelf on this computer, the one address the program may ask while it is offline.
const ABS_KEY = "smoke-key";
const absAnswer = (file) => readFileSync(`src-tauri/tests/fixtures/net/import-abs-${file}-hand.json`);
async function plantServer() {
  const asked = [];
  const server = createServer((req, res) => {
    asked.push(`${req.method} ${req.url} ${req.headers.authorization === `Bearer ${ABS_KEY}`}`);
    const body = { "/api/me": "me", "/api/items/batch/get": "items" }[req.url];
    res.writeHead(body ? 200 : 404, { "content-type": "application/json" }).end(body ? absAnswer(body) : "{}");
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { asked, address: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

// Reads the server on the Import page, up to the review.
const readServer = async (evaluate, send, address) => {
  if (!(await until(evaluate, "!!document.querySelector('main summary')"))) return false;
  await click(evaluate, send, "summary", "Audiobookshelf");
  await click(evaluate, send, "details[open] input:not([type=password])");
  await evaluate("document.activeElement.select()"); // the address of the time before stays while the page is open
  await type(send, address);
  await click(evaluate, send, "details[open] input[type=password]");
  await type(send, ABS_KEY);
  await enter(send);
  return until(evaluate, "document.querySelectorAll('main [role=tab]').length === 3");
};
const tabs = "[...document.querySelectorAll('main [role=tab]')].map((e) => e.textContent).join()";

check(importing, "what a server tells is reviewed, then enters, and nothing recorded changes", async (evaluate, dir, send) => {
  await call(evaluate, "create_work", { new: { media_type: "audiobook", title: "The Tide Table", year: null, creator: "Ana Prado", synopsis: "", topics: [], status: "planned", finished_on: null, finished_now: false } });
  await evaluate("location.reload()");
  if (!(await until(evaluate, "!!document.querySelector('nav')")) || !(await settings(evaluate, send, "Data"))) return false;
  await click(evaluate, send, "main button", "Import from another service");
  if (!(await until(evaluate, heading("Import")))) return false;
  const server = await plantServer();
  try {
    if (!(await readServer(evaluate, send, server.address))) return false;
    if (!(await until(evaluate, `${tabs} === "Matched 2,In doubt 0,Not found 1"`))) return false;
    await click(evaluate, send, "main [role=tab]", "Not found");
    await click(evaluate, send, "main button", "Add all by hand");
    await click(evaluate, send, "main button", "Import 3 works");
    if (!(await until(evaluate, "document.querySelector('main h2')?.textContent === 'Import finished'"))) return false;
    const { ok } = await call(evaluate, "list_works");
    const mine = ok.find((w) => w.title === "The Tide Table");
    const copies = readdirSync(join(dir, "backups")).filter((f) => f.startsWith("before-import-"));
    console.log(`     asked: ${server.asked.join(", ")}`);
    return ok.length === 3 && mine.status === "planned" && copies.length === 1
      && server.asked.join() === "GET /api/me true,POST /api/items/batch/get true";
  } finally {
    server.close();
  }
});

check(importing, "the same import a second time adds nothing", async (evaluate, _dir, send) => {
  const before = await call(evaluate, "list_works");
  await click(evaluate, send, "main button", "Import more files");
  const server = await plantServer();
  try {
    if (!(await readServer(evaluate, send, server.address)) || !(await until(evaluate, `${tabs} === "Matched 3,In doubt 0,Not found 0"`))) return false;
    await click(evaluate, send, "main button", "Import 3 works");
    if (!(await until(evaluate, "document.querySelector('main .sums')?.textContent.includes('3 already the same')"))) return false;
    return JSON.stringify((await call(evaluate, "list_works")).ok) === JSON.stringify(before.ok);
  } finally {
    server.close();
  }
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
// An invented picture: `paint(x, y)` gives the red, green and blue of a point, from 0 to 1 across and down.
function picture(width, height, paint) {
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) rows.set(paint(x / width, y / height).map((v) => Math.max(0, Math.min(255, Math.round(v)))), y * (width * 3 + 1) + 1 + x * 3);
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  head.set([8, 2], 8);
  return Buffer.concat([PNG.subarray(0, 8), chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}
// A bright harbor at dusk with hard edges, so that the text over it is put to the test.
const HARBOR = (x, y) => {
  const hill = 0.55 + 0.12 * Math.sin(x * 9) + 0.05 * Math.sin(x * 31);
  const sun = Math.hypot((x - 0.72) * 1.9, y - 0.36) < 0.13;
  if (sun) return [255, 236, 190];
  if (y > hill) return Math.sin(x * 140) > 0.93 && y < hill + 0.12 ? [255, 214, 120] : [22 + 40 * x, 34 + 30 * x, 60 + 40 * y];
  return [250 - 90 * y, 130 + 90 * y, 110 + 130 * y];
};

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
const used = `main .chips [aria-label="Remove the filter: Horror"]`;
const big = [];

check(big, "the first card is painted within 2 s of starting the program", async (evaluate, _dir, _send, _child, started) => {
  await until(evaluate, "!!document.querySelector('[data-work]') && performance.getEntriesByType('paint').some((e) => e.name === 'first-contentful-paint')");
  const painted = await evaluate("performance.timeOrigin + performance.getEntriesByType('paint').find((e) => e.name === 'first-contentful-paint').startTime");
  console.log(`     ${Math.round(painted - started)} ms`);
  return painted - started <= 2000;
});

check(big, "a topic filter", async (evaluate, _dir, send) => {
  if (!(await library(evaluate, send))) return false;
  await click(evaluate, send, FUNNEL);
  await sleep(400);
  await click(evaluate, send, "dialog[open] label", "Horror");
  return (await timed(evaluate, "click", () => click(evaluate, send, "dialog[open] .btn.main"))) && until(evaluate, `!!document.querySelector('${used}')`);
});

check(big, "the same topic off, back to every work", async (evaluate, _dir, send) =>
  (await timed(evaluate, "click", () => click(evaluate, send, used))) && until(evaluate, `!document.querySelector('${used}')`));

check(big, "the first letter in the search, which every work matches", async (evaluate, _dir, send) => {
  await press(send, "k", 75, CTRL);
  return (await timed(evaluate, "keydown", () => letter(send, "a", 65))) && until(evaluate, `document.querySelector("h2 .n")?.textContent === "${BIG.toLocaleString("en")}"`);
});

check(big, "erasing it, back to every work", async (evaluate, _dir, send) =>
  (await timed(evaluate, "keydown", () => press(send, "Backspace", 8))) && until(evaluate, heading("Everything")));

check(big, "the table", async (evaluate, _dir, send) =>
  (await timed(evaluate, "click", () => click(evaluate, send, ".seg [aria-label=Table]"))) && until(evaluate, "!!document.querySelector('table')"));

check(big, "Back to a work of the second page, to the same place and card", async (evaluate, _dir, send) => {
  await click(evaluate, send, ".seg [aria-label=Covers]");
  // To the end of the first page (200 works, PAGE in state.svelte.ts), which brings the second.
  await evaluate("(() => { const main = document.querySelector('main'); main.scrollTop = main.scrollHeight; })()");
  if (!(await until(evaluate, "document.querySelectorAll('[data-work]').length > 250"))) return false;
  await sleep(700); // they have come to their places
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
  writeFileSync(join(dir, "covers", "own-900-1.png"), picture(300, 450, HARBOR));
  writeFileSync(join(dir, "covers", "own-900-2.png"), picture(1280, 720, HARBOR));
  db.prepare("UPDATE work SET cover = 'own-900-1.png', banner = 'own-900-2.png', synopsis = ? WHERE id = ?").run("A keeper of the last oil lamp of a harbor town takes in a boy who says that the light calls to him at night. When a storm wrecks the bridge, both must hold the tower together until morning.", movie);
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

// What Discover would have kept of today, as src-tauri/src/discover.rs writes it: invented suggestions and releases, so that both show offline.
function plantDiscover(dir) {
  const code = (title) => title.toLowerCase().replace(/\W+/g, "-");
  const found = (media_type, title, year, topics, more = {}) => ({ source: { book: "openlibrary", series: "tvmaze", anime: "kitsu", manga: "kitsu" }[media_type] ?? "tmdb", code: code(title), media_type, title, year, creator: "", thumb: null, adult: false, anime_like: false, topics, on: null, ...more });
  const maybe = (...args) => ({ ...found(...args), because: [] });
  const keep = (what, type, lists) => writeFileSync(join(dir, "discover", `${what}-${type}.json`), JSON.stringify({ asked_at: new Date().toLocaleString("sv").replace(" ", "T"), lists }));
  mkdirSync(join(dir, "discover"), { recursive: true });
  keep("suggested", "movie", [maybe("movie", "The Salt Room", 2021, ["Horror", "Grief"]), maybe("movie", "Lantern Tide", 2017, ["Horror"]), maybe("movie", "What the Harbor Keeps", 2023, ["Horror", "Mystery"]), maybe("movie", "Night Ferry", 2014, ["Horror", "Thriller"]), maybe("movie", "Bellwether", 2019, ["Horror"]), maybe("movie", "The Ninth Lamp", 2009, ["Horror"]), maybe("movie", "Cold Orchard", 2022, ["Horror"])]);
  keep("suggested", "series", [maybe("series", "Low Water", 2020, ["Horror", "Mystery"]), maybe("series", "The Tenants of Vesper Street", 2024, ["Horror"]), maybe("series", "Two Weddings and a Ghost", 2021, ["Romance", "Horror"])]);
  keep("suggested", "anime", [maybe("anime", "Paper Lantern Parade", 2022, ["Horror", "Folklore"]), maybe("anime", "Hours of Rain", 2018, ["Horror"])]);
  keep("suggested", "manga", [maybe("manga", "The Well at Kirigaya", 2016, ["Horror"])]);
  keep("suggested", "book", [maybe("book", "A Room Full of Moths", 2011, ["Horror"]), maybe("book", "Saltwater Hymns", 1998, ["Horror"])]);
  const list = (kind, source, ...works) => ({ kind, source, found: works });
  keep("releases", "movie", [
    list("new", "tmdb", found("movie", "Harbor Lights", 2026, ["Drama"], { on: daysAgo(4) }), found("movie", "The Long Tide", 2026, ["Drama"], { on: daysAgo(11) }), found("movie", "Glass Cities", 2026, ["Sci-fi"], { on: daysAgo(18) })),
    list("soon", "tmdb", found("movie", "Ash and Orbit", 2027, ["Sci-fi"], { on: daysAgo(-15) }), found("movie", "Iron Winter", 2027, ["War"], { on: daysAgo(-40) })),
  ]);
  keep("releases", "series", [list("soon", "tvmaze", found("series", "Second Watch", 2019, ["Crime"], { on: daysAgo(-3) }), found("series", "Open Water", 2027, ["Drama"], { on: daysAgo(-9) }))]);
  keep("releases", "book", [list("new", "openlibrary", found("book", "The Cartographer's Winter", 2023, []), found("book", "Small Rooms by the Sea", 2020, []))]);
}
// What comes out around today and in three seasons, as src-tauri/src/released.rs keeps it: all invented, so that the Calendar and Season show offline.
function plantReleased(dir) {
  mkdirSync(join(dir, "discover"), { recursive: true });
  const SOURCE = { movie: "tmdb", series: "tvmaze", anime: "kitsu", manga: "mangabaka", game: "steam", music: "musicbrainz" };
  const out = (media_type, title, on, more = {}) => ({ source: SOURCE[media_type], code: title.toLowerCase().replace(/\W+/g, "-"), media_type, title, year: null, creator: "", thumb: null, adult: false, anime_like: false, topics: [], on, kind: "work", ...more });
  const keep = (key, type, lists) => writeFileSync(join(dir, "discover", `${key}-${SOURCE[type]}${key.startsWith("month") ? "-BR" : ""}-${type}.json`), JSON.stringify({ asked_at: new Date().toLocaleString("sv").replace(" ", "T"), lists }));
  const all = {
    game: [out("game", "Ember Road", daysAgo(-1)), out("game", "Nine Lanterns", daysAgo(-3), { kind: "early" }), out("game", "The Glass Orchard", daysAgo(-8)), out("game", "Tidebreaker Online", daysAgo(5)), out("game", "Hollow Parade", daysAgo(-17))],
    movie: [out("movie", "Harbor Lights", daysAgo(-1)), out("movie", "Iron Winter", daysAgo(-9)), out("movie", "Ash and Orbit", daysAgo(-9), { kind: "abroad" }), out("movie", "The Long Tide", daysAgo(6))],
    music: [out("music", "Songs for a Drowned City", daysAgo(-2), { creator: "Marrow & Pine" }), out("music", "Slow Electricity", daysAgo(-9), { creator: "Kestrel Ave" })],
    series: [],
  };
  const today = new Date();
  for (const by of [-1, 0, 1, 2]) {
    const month = isoDay(new Date(today.getFullYear(), today.getMonth() + by, 15)).slice(0, 7);
    for (const [type, list] of Object.entries(all)) keep(`month-${month}`, type, list.filter((o) => o.on.startsWith(month)));
  }
  keep("ahead", "series", [out("series", "Second Watch", daysAgo(-1), { kind: "season", part: "4" }), out("series", "Open Water", daysAgo(-10)), out("series", "Vesper Street", daysAgo(-4), { kind: "season", part: "2" })]);
  keep("ahead", "manga", ["Paper Foxes", "The Well at Kirigaya", "Ink and Iron", "Moon Over Dorm 9", "A Quiet Forge", "Kite Season", "Salt Princess", "Two Left Hands", "Garden of Wires", "The Last Umbrella", "Ghost Post Office"].map((title, i) => out("manga", title, daysAgo(-6), { kind: "volume", part: String(3 + i * 4) })));
  const anime = (title, day, kind = "tv", more = {}) => out("anime", title, day, { kind, year: 2026, ...(kind === "tv" && day ? { airs: `${day}T23:30`, until: null } : {}), ...more });
  for (const by of [-3, 0, 3]) {
    const first = new Date(today.getFullYear(), Math.floor(today.getMonth() / 3) * 3 + by, 1);
    const season = ["winter", "spring", "summer", "fall"][first.getMonth() / 3];
    const [name, on] = [by < 0 ? "Before" : by ? "Next" : "Now", (n) => isoDay(new Date(first.getFullYear(), first.getMonth(), n))];
    keep(`season-${first.getFullYear()}-${season}`, "anime", [
      anime(`Lamplighter Garden ${name}`, on(3)), anime(`Hours of Rain ${name}`, on(5)), anime(`Paper Lantern Parade ${name}`, on(8)), anime(`Clockwork Shrine ${name}`, null), anime(`Seven Bridges to Kyo ${name}`, on(11)), anime(`Tin Whale ${name}`, on(14)), anime(`Bento Detective ${name}`, on(16)), anime(`Star Ferry ${name}`, on(20)),
      ...(by ? [] : [anime("Endless Harbor", "1999-10-20", "continuing", { year: 1999, airs: "1999-10-20T09:30" })]),
      anime(`The Moth Princess ${name}`, on(40), "movie"), anime(`Little Static ${name}`, on(9), "ona"), anime(`Hours of Rain: Extra ${name}`, null, "ova"),
    ]);
    keep(`season-${first.getFullYear()}-${season}`, "manga", [out("manga", `Crow Letters ${name}`, on(4), { kind: "manga" }), out("manga", `My Neighbor the Volcano ${name}`, on(12), { kind: "manga" }), out("manga", `Tower of Rust ${name}`, on(6), { kind: "manhwa" }), out("manga", `Jade Accountant ${name}`, on(15), { kind: "manhua" })]);
  }
}

// "New for you": a season of one work and the sequel of another.
function plantNews(dir, season, sequel) {
  const db = new DatabaseSync(join(dir, "mylarplist.db"));
  db.exec("PRAGMA busy_timeout = 5000"); // the program has the same file open
  const add = (title, said, key, found) => db.prepare("INSERT INTO news (work_id, said, found_on, key, found) SELECT id, ?, ?, ?, ? FROM work WHERE title = ?").run(said, daysAgo(1), key, found, title);
  // The seeded works have no topics, and the suggestions start from them.
  const topic = (name, ...titles) => {
    db.prepare("INSERT OR IGNORE INTO topic (name) VALUES (?)").run(name);
    for (const title of titles) db.prepare("INSERT OR IGNORE INTO work_topic (work_id, topic_id, position) SELECT w.id, t.id, 9 FROM work w, topic t WHERE w.title = ? AND t.name = ?").run(title, name);
  };
  topic("Horror", "Salt Harbor", "Winter Moth");
  topic("Romance", "Copper Ghost", "The Quiet Glass");
  add(season, "Season 3 is out", "season-3", null);
  add(sequel, "The sequel is out", "kitsu/anime/900000777", JSON.stringify({ source: "kitsu", code: "anime/900000777", media_type: "anime", title: `${sequel}: The Return`, year: 2026, creator: "", thumb: null, adult: false, anime_like: false, topics: [], on: daysAgo(6) }));
  db.close();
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

// What the Sources tell of dates, in works of the list: a season that comes out at once, the week of an anime and the day of a game.
function dated(dir) {
  const db = new DatabaseSync(join(dir, "mylarplist.db"));
  db.exec("PRAGMA busy_timeout = 5000"); // the program has the same file open
  const id = (title) => db.prepare("SELECT id FROM work WHERE title = ?").get(title).id;
  for (const number of [1, 2, 3, 4]) db.prepare("INSERT INTO part (work_id, unit, season, number, aired_on, source) VALUES (?, 'episode', 2, ?, ?, 'tvmaze')").run(id("Winter Moth"), number, daysAgo(-2));
  const facts = (title, ...pairs) => db.prepare("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?, 'facts', 'kitsu', ?, ?)").run(id(title), JSON.stringify(pairs.map(([key, value]) => ({ key, value }))), isoDay(new Date()));
  facts("Iron Garden", ["airs", `${daysAgo(20)}T00:30`], ["until", daysAgo(-60)]);
  db.prepare("UPDATE work SET release = 'running' WHERE title = 'Iron Garden'").run();
  facts("Moth Kingdom", ["start", daysAgo(-2)]);
  db.close();
}

/** Every Sunday at midnight in Tokyo, unless told otherwise. */
const schedule = (more) => ({ work_id: null, title: "", repeat: "weekly", weekdays: [0], every_days: null, time: "00:00", zone: "Asia/Tokyo", starts_on: daysAgo(30), ends_on: null, paused_on: null, paused_until: null, ...more });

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
  // A manga with volumes, some of them on the shelf, and a note with a piece of each kind.
  await call(evaluate, "set_part_count", { id: ids.river, unit: "volume", season: 1, count: 14 });
  for (const number of [1, 2, 3, 4, 7]) await call(evaluate, "set_owned", { id: ids.river, numbers: [number], owned: true });
  const look = { color: "ink", size: 1 };
  const wave = Array.from({ length: 60 }, (_, i) => [60 + i * 5, 470 + 26 * Math.sin(i / 4)]).flat();
  const items = [
    { t: "text", id: 1, x: 48, y: 36, w: 460, h: 60, text: "Why it got a 9", ...look, size: 3 },
    { t: "sticky", id: 2, x: 60, y: 150, w: 230, h: 180, text: "The quiet chapters say more than the fights.", color: "yellow", size: 1 },
    { t: "sticky", id: 3, x: 330, y: 170, w: 230, h: 180, text: "Did not like: the rushed end of volume 6.", color: "pink", size: 1 },
    { t: "photo", id: 4, x: 700, y: 110, w: 420, h: 236, file: "own-900-2.png" },
    { t: "arrow", id: 5, x: 570, y: 250, x2: 690, y2: 220, color: "red", size: 2 },
    { t: "oval", id: 6, x: 930, y: 140, w: 150, h: 110, color: "red", size: 2 },
    { t: "marker", id: 7, pts: [50, 80, 260, 82, 400, 78], color: "yellow", size: 1 },
    { t: "pen", id: 8, pts: wave, color: "blue", size: 2 },
    { t: "text", id: 9, x: 700, y: 380, w: 420, h: 60, text: "This page is the whole story in one drawing.", ...look },
    { t: "rect", id: 10, x: 690, y: 370, w: 440, h: 70, color: "green", size: 1 },
  ];
  const noted = await call(evaluate, "add_note", { workId: ids.river, title: "What stayed with me", body: JSON.stringify({ v: 1, items }) });
  if (noted.err) throw new Error(`seed a note: ${noted.err}`);
  await call(evaluate, "add_note", { workId: ids.river, title: "Volume 6", body: "" });
  await call(evaluate, "set_tag_color", { name: "favorite", color: "#e5484d" });
  await call(evaluate, "set_tag_color", { name: "slow burn", color: "#3e9b6a" });
  const rules = [
    { work_id: ids.river }, { work_id: ids.garden2, repeat: "once", starts_on: daysAgo(-2), time: null }, { title: "Harbor Radio", weekdays: [1, 3], time: "21:30", zone: "America/Sao_Paulo" },
    { work_id: ids.winter, repeat: "every", every_days: 10, paused_until: daysAgo(-40) },
  ];
  for (const rule of rules) {
    const { err } = await call(evaluate, "add_schedule", { rule: schedule(rule) });
    if (err) throw new Error(`seed a schedule: ${err}`);
  }
  const made = await call(evaluate, "create_collection", { name: "Midnight Marathon", description: "Things to watch and read with the lights off, in this order." });
  for (const id of [ids.shining, ids.moth, ids.ghost, ids.glass]) await call(evaluate, "add_to_collection", { id: made.ok, workId: id });
}

async function shots(evaluate, send, out, dir) {
  mkdirSync(out, { recursive: true });
  await seed(evaluate);
  dated(dir);
  plantDiscover(dir);
  plantReleased(dir);
  plantNews(dir, "The Last Orbit", "Winter Moth");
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
      const { id } = (await call(evaluate, "list_works")).ok.find((w) => w.title === title); // with a cover, a poster does not start with its title
      await click(evaluate, send, `[data-work="${id}"]`);
      if (!(await until(evaluate, `${heading(title)} && !!document.querySelector('section[aria-label="Score, ratings and review"] .tiles')`))) throw new Error(`the scores of ${title} did not show`);
      await sleep(300); // the cover and the banner
      await snap(name.replace("scores", "top"), label, narrow);
      await evaluate(`document.querySelector('section[aria-label="Score, ratings and review"]').scrollIntoView({ block: "center" })`);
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
    await press(send, ...S);
    await until(evaluate, "!document.querySelector('nav')");
    await snap("home-no-menu", label);
    await press(send, ...S);
    await until(evaluate, "!!document.querySelector('nav')");

    await open("Everything");
    await click(evaluate, send, "[data-work]", "Static River");
    if (!(await until(evaluate, heading("Static River")))) throw new Error("the work page did not open");
    await snap("work", label);
    await evaluate("document.querySelector('main').scrollTop = 1e6");
    await snap("work-more", label);
    // Nothing has a score here: the timeline must still let one be chosen.
    const parts = 'section[aria-label="Episodes and other parts"]';
    for (const view of ["Timeline", "Grid"]) {
      await click(evaluate, send, `${parts} .seg button`, view);
      await evaluate(`document.querySelector('${parts}').scrollIntoView({ block: "start" })`);
      await snap(`work-volumes-${view.toLowerCase()}`, label);
    }
    await click(evaluate, send, `${parts} .seg button`, "Chapters");
    await evaluate(`document.querySelector('${parts}').scrollIntoView({ block: "start" })`);
    await snap("work-chapters", label);
    await click(evaluate, send, "[data-notes]");
    await until(evaluate, "!!document.querySelector('[data-note]')");
    await click(evaluate, send, "[data-note]", "What stayed with me");
    if (!(await until(evaluate, "document.querySelectorAll('.piece').length === 5"))) throw new Error("the note did not show");
    await evaluate("document.querySelector('.board').scrollIntoView({ block: 'end' })");
    await snap("work-notes", label);
    await scores(label);

    await frame(1280, 2300);
    await open("Statistics");
    await snap("statistics", label);
    await evaluate("document.querySelector('main').scrollTop = 1e6");
    await snap("statistics-more", label);
    await frame(1280, 900);
    for (const [key, name] of [["daily", "Daily average"], ["completion", "Completion"], ["average", "Average score"], ["streak", "Current streak"]]) {
      await click(evaluate, send, ".tile", name);
      if (!(await until(evaluate, "!!document.querySelector('dialog[open] .big')"))) throw new Error(`the window of ${name} did not open`);
      if (key === "completion") await click(evaluate, send, "dialog .type");
      await snap(`statistics-${key}`, label);
      await press(send, "Escape", 27);
    }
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
    await topic(evaluate, send, "favorite");
    await until(evaluate, `${shown}.length === 4`);
    await snap("library-tag", label);

    // Typing alone asks no Source: the screen shows the hint. Enter is never sent to this field.
    await open("Everything");
    await press(send, "k", 75, CTRL);
    await type(send, "salt");
    if (!(await until(evaluate, `document.querySelector(".found")?.textContent.includes("Press Enter to search your Sources too.")`))) throw new Error("the hint did not show");
    await snap("search-hint", label);

    // The program is offline here (MYLARPLIST_OFFLINE), so Enter in the search field sends nothing out: that is the only reason it is pressed.
    // Without Wikipedia, the last resort of movies, no Source of movies is ready: TMDB has no key and there is no Catalog.
    await reopen({ sources_off: ["wikipedia"] });
    for (const [kind, name, done] of [["movie", "search-no-ready", "No Source for movies is ready."], ["series", "search-no-answer", "could not be searched"]]) {
      await evaluate(`(() => { const s = document.querySelector("header select"); s.value = ${JSON.stringify(kind)}; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);
      await press(send, "k", 75, CTRL);
      await type(send, "salt");
      await enter(send);
      if (!(await until(evaluate, `!document.querySelector(".found [aria-busy=true]") && document.querySelector(".found [role=status]")?.textContent.includes(${JSON.stringify(done)})`))) throw new Error(`${name} did not show`);
      await snap(name, label);
    }
    await reopen({ sources_off: [] });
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
      return mine.length === 1 && mine[0].querySelector("b").textContent === "Orbit of Ash" && mine[0].querySelector(".state").title === "Read"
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
    if (!(await until(evaluate, `document.querySelectorAll("main .lack").length === 5`))) throw new Error("Discover did not show");
    await snap("discover", label);
    await evaluate(`document.querySelector("#row-suggested, #row-new")?.scrollIntoView({ block: "start" })`);
    await snap("discover-rows", label);
    for (const [view, name] of [["Suggestions", "discover-suggestions"], ["New releases", "discover-new"]]) {
      await click(evaluate, send, "main .seg button", view);
      await snap(name, label);
      if (theme === "dark") {
        await frame(480, 900);
        await snap(name, label, "-480");
        await frame(1280, 800);
      }
    }
    await click(evaluate, send, "main .seg button", "Browse");
    if (theme === "dark") {
      await frame(480, 900);
      await snap("discover", label, "-480");
      await frame(1280, 800);
    }
    await click(evaluate, send, FUNNEL);
    await sleep(250);
    await snap("discover-filters", label);
    await press(send, "Escape", 27);
    await topic(evaluate, send, "Books", "A to Z");
    if (!(await until(evaluate, `document.querySelectorAll("main .grid li").length === ${INVENTED_BOOKS.length + 1}`))) throw new Error("the books from A to Z did not show");
    await snap("discover-az", label);
    rmSync(planted);
    await evaluate(`(() => { const s = document.querySelector("header select"); s.value = "all"; s.dispatchEvent(new Event("change", { bubbles: true })); })()`);

    for (const page of ["Progress", "Statistics", "Journal", "Collections", "Calendar"]) {
      await open(page);
      await snap(page.toLowerCase(), label);
    }
    await option(evaluate, send, ".seg button", "Season");
    await snap("season", label);
    await option(evaluate, send, ".seg button", "Month");
    if (!(await until(evaluate, "document.querySelectorAll('main [data-date]').length > 4"))) throw new Error("the Calendar did not show its dates");
    await snap("calendar", label);
    await click(evaluate, send, ".tools .btn", "Options");
    await snap("calendar-options", label);
    await press(send, "Escape", 27);
    await evaluate("document.querySelector('main').scrollTop = 1e6");
    await snap("calendar-more", label);
    await click(evaluate, send, "main button", "Edit");
    if (!(await until(evaluate, "!!document.querySelector('dialog[open] form')"))) throw new Error("the form of a schedule did not open");
    await snap("calendar-form", label);
    await press(send, "Escape", 27);
    await evaluate("document.querySelector('main').scrollTop = 0");
    await option(evaluate, send, ".seg button", "List");
    await snap("calendar-list", label);
    await option(evaluate, send, ".seg button", "Month");
    await open("Collections");
    await mark("main button", "Midnight Marathon");
    await click(evaluate, send, "[data-shot]");
    await until(evaluate, "document.querySelector('textarea')?.value.includes('Things to watch')");
    await snap("collection", label);

    for (const tab of SETTINGS_TABS) {
      if (!(await settings(evaluate, send, tab))) throw new Error(`the ${tab} tab did not open`);
      await snap(`settings-${tab.split(" ")[0].toLowerCase()}`, label);
      if (tab === "Menu and pages") {
        await evaluate(`[...document.querySelectorAll("main h2")].find((h) => h.textContent === "Discover").scrollIntoView({ block: "start" })`);
        await snap("settings-discover", label);
      }
    }

    // Up to 900 px the menu is an icon rail.
    await frame(700, 900);
    await reopen({});
    await snap("home", label, "-narrow");
    await open("Calendar");
    await snap("calendar-list", label, "-narrow");
    await option(evaluate, send, ".seg button", "Month");
    await snap("calendar", label, "-narrow");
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
          const number = document.querySelector(".stub input"), text = number.scrollWidth > number.clientWidth || number.offsetWidth > plate.width;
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

    const kept = folder();
    plantDiscover(kept);
    ok = (await run("what Discover kept of today", kept, suggesting)) && ok;

    ok = (await run("importing from a server on this computer", folder(), importing)) && ok;

    // A work from a Source, checked long ago: offline, the check at open does not run, so nothing about it changes and its Source is not asked. What Home asks for its popular row is of other types.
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
    const quiet = db.prepare("SELECT (SELECT count(*) FROM news) + (SELECT count(*) FROM source_status WHERE source = 'tvmaze') AS n").get().n === 0;
    db.close();
    console.log(`${left && quiet ? "ok  " : "FAIL"} offline, the check at open changed no checked_at, wrote no news and did not ask its Source`);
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
