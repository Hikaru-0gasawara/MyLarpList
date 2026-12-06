# Stage A polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix the design problems the person chose from the stage A visual review before stage B starts.

**Architecture:** Four independent front-end changes on `feat/stage-a`. None of them changes the database or adds a Rust command. Every API call already exists.

**Tech Stack:** Svelte 5 runes, TypeScript, Vitest with Testing Library. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-05-mylarplist-v2-design.md`. The choices come from the critique of the stage A screens (saved locally under `.impeccable/critique/`, not in git) and the person's answers on 2026-12-06:
- "Up next" leaves out works already shown under In progress.
- Reorder buttons become icons.
- A Collection can be filled from its own page.
- The small fixes: dates in the chosen format, a tag colour swatch, aligned Journal rows, "In numbers" as 3×2, and a confirm before removing a work from a Collection.

## Global Constraints

- Everything stays on the computer. No network calls.
- UI copy is English and lives in `src/lib/strings.ts`. The person reads the UI in English.
- No new dependencies, and no copied code from Yamtrack, Floppy, Ryot, Watcharr or MediaTracker (AGPL/GPL).
- Tests never use real data. Screen tests mock `../lib/api`.
- Every change that writes goes through `inOrder` (`src/lib/state.svelte.ts`).
- Keyboard and screen reader: every new control has an accessible name, focus is placed on purpose after a change, and nothing depends on hover alone.
- Before any UI edit, read `.claude/skills/impeccable/reference/craft-floor.md`. Reuse the app's tokens (`--line`, `--panel`, `--raise`, `--dim`, `--accent`, `--r`, `--space`) and its parts (`Icon`, `Confirm`, `.btn`, `.field`).
- Run screen tests as `npx vitest run src`, never plain `npx vitest run`.

## Review Focus

1. A Home where every work in progress fits in the In progress row: "Up next" must disappear, not show an empty row.
2. Alt+↑/↓ on a row being reordered: focus must stay on the moved row's control, and Alt+Left (Back) must still work.
3. Adding to a Collection a work that is already in it, or a work of a type that is off: neither may be offered.
4. A date typed in the chosen order but impossible (31/02/2026), or after today, or before `FIRST_DAY`: it must be refused with the existing error text. Nothing is saved.
5. Cancelling the confirm when removing from a Collection: nothing changes, and focus goes back to the Remove button.

---

### Task 1: Up next without repeats, and four small fixes

**Files:**
- Modify: `src/lib/home.ts`, `src/lib/home.test.ts` (create the test file if there is none; the tests may live in the existing file that covers `homeRows`)
- Modify: `src/screens/stats/Numbers.svelte`
- Modify: `src/screens/Journal.svelte`
- Modify: `src/screens/Collection.svelte`, `src/screens/Collection.test.ts`
- Modify: `src/lib/parts/TagBar.svelte`, `src/lib/parts/TagBar.test.ts`
- Modify: `src/lib/strings.ts`

**Interfaces:**
- Consumes: `homeRows(works, settings)`, `Confirm.svelte` (as used for deleting a collection), and the `type="color"` swatch pattern in `ThemeEditor.svelte:125`.
- Produces: nothing for later tasks.

- [ ] **Step 1: Up next.** In `homeRows`, when the In progress row is on and shown, "Up next" leaves out the works that row shows (its first 20). If nothing is left, the row is dropped like any other empty row. Tests:
  - `up next leaves out the works the In progress row shows`: 3 works in progress, both rows on. There is no up_next row.
  - `up next keeps works the In progress row has no room for`: 22 works in progress. up_next holds only the 2 that are not in the first 20.
  - `with In progress off, up next shows them all`.
- [ ] **Step 2: In numbers as 3×2.** In `Numbers.svelte`, lay the 6 figures out as 3 columns × 2 rows at the normal width, so "Busiest weekday" is never alone on a row. Keep a single column at ≤720px. This is CSS only.
- [ ] **Step 3: Journal rows.**
  - The × sits at the right edge in both tickets and lines.
  - Thumbnails are one size (48px) in both.
  - A "line" row has no border and no panel background, so it reads as a plain row and the tickets lead.
  - Keep every accessible name and the focus-after-remove behaviour. Existing Journal tests must pass unchanged.
- [ ] **Step 4: Confirm before removing from a Collection.** "Remove" opens `Confirm` with a new string: `removeAsk(title)` reading "Remove {title} from this collection?", with the sentence "The work stays in your list." and a "Remove" button. Cancel returns focus to that Remove button. Yes removes it and keeps today's focus rule. Tests:
  - `removing a work from a collection asks first, and Cancel keeps it`: `removeFromCollection` is not called, and focus is on the Remove button.
  - `saying yes removes it`: the existing remove test, updated.
- [ ] **Step 5: Tag colour swatch.** In `TagBar.svelte`, put a `type="color"` swatch next to the hex field, the same pair as ThemeEditor. Picking a colour fills the hex field and saves it the way typing it does. An empty hex still means no colour; the swatch then shows the accent and saves nothing until it is used. Test: `picking a colour in the swatch saves it as lowercase hex`.
- [ ] **Step 6: Run** `npx vitest run src` and `npm run check`. Expected: all pass, 0 errors.
- [ ] **Step 7: Commit** with the message `feat: Up next without repeats, In numbers 3x2, aligned Journal rows, confirm before removing from a collection, tag colour swatch`.

### Task 2: Reorder controls as icons, with Alt+↑/↓

**Files:**
- Modify: `src/lib/parts/Icon.svelte` (add `up` and `down` chevrons, drawn like `earlier`)
- Modify: `src/lib/parts/SlotList.svelte`, `src/lib/parts/SlotList.test.ts`
- Modify: `src/screens/Collection.svelte`, `src/screens/Collection.test.ts`

**Interfaces:**
- Consumes: `t.collections.moveUp(name)` and `t.collections.moveDown(name)` (aria-labels, kept). It also follows TopicPicker's icon-button pattern (`TopicPicker.svelte:108-114`): an `aria-label` and a `title`.

- [ ] **Step 1:** Replace the "Move up"/"Move down" text buttons with icon buttons that keep the same aria-label and get a `title`. Keep `data-move` and the disabled rules. Make them small square ghost buttons, not bordered `.btn`s.
- [ ] **Step 2:** On a focused row, Alt+↑ and Alt+↓ move it by one, the same as the buttons. Focus stays on the same control of the moved row. The live announcement is the same as for the buttons. Alt+Left and Alt+Right are not handled here (Back owns Alt+Left). In a Collection, a "row" is the `li` of a work. Any focused control inside it counts.
- [ ] **Step 3:** The two move buttons show on `li:hover` and `li:focus-within`. They are always shown when the density is compact (find how density is exposed, e.g. a `data-` attribute or `--space`) and on touch-free keyboard use, which `:focus-within` covers. A Collection's "Remove" stays a visible text button.
- [ ] **Step 4: Tests:**
  - `Alt+Down on a menu row moves it down and keeps focus on it`
  - `Alt+Up on the first row does nothing`
  - `Alt+Down on a collection work moves it, through moveInCollection`
  - The existing move tests keep passing. They find buttons by aria-label.
- [ ] **Step 5: Run** `npx vitest run src` and `npm run check`, then commit with `feat: reorder with icon buttons and Alt+Up/Down`.

### Task 3: Add a work from the Collection page

**Files:**
- Modify: `src/screens/Collection.svelte`, `src/screens/Collection.test.ts`
- Modify: `src/lib/strings.ts`

**Interfaces:**
- Consumes: `api.addToCollection(id, workId)` (the same call the work page uses), `shownWorks()` (only works of types that are on), and the listbox pattern of `TopicPicker.svelte`: a combobox field, an `aria-activedescendant` list, arrows and Enter.

- [ ] **Step 1:** Under the "Works, in order" heading, add a field labelled "Add a work" (new string `t.collections.addWork`) with suggestions.
  - The suggestions are `shownWorks()` minus the works already in the collection. They match the typed text case-insensitively and diacritic-insensitively, as Search matches, and at most 8 show.
  - Enter or a click adds the work through `inOrder(() => api.addToCollection(id, workId))`. Then the collection is read again, the field is emptied, focus stays in the field, and the add is announced (new string `t.collections.added(title)`).
  - A refusal shows the Rust sentence the way other errors on this page do.
- [ ] **Step 2:** The empty state "Open a work and add it to this collection" becomes "Add a work with the field above." (update the string).
- [ ] **Step 3: Tests:**
  - `the field offers only works not in the collection, of types that are on`
  - `Enter adds the chosen work and keeps focus in the field`
  - `a refused add shows the sentence and keeps the text`
- [ ] **Step 4: Run** `npx vitest run src` and `npm run check`, then commit with `feat: add works from the collection page`.

### Task 4: Date fields in the chosen order

**Files:**
- Create: `src/lib/parts/DateInput.svelte`, `src/lib/parts/DateInput.test.ts`
- Modify: `src/lib/dates.ts`, `src/lib/dates.test.ts`
- Modify: `src/lib/parts/PassDates.svelte`, `src/lib/parts/WorkForm.svelte` and their tests where they type into the date fields

**Interfaces:**
- Produces: `dateOrder(s: Settings): "dmy" | "mdy" | "ymd"`. long and day_first give "dmy"; long_month_first and month_first give "mdy"; iso gives "ymd".
- Produces: `parseTyped(text: string, order): string | null`. It returns `YYYY-MM-DD`, or null when the text is not a real day in that order. It accepts `/`, `-`, `.` or a space as separators, and a 1- or 2-digit day and month.
- Produces: `showTyped(day: string, order): string`, the numeric form of a stored day in that order, with `/` (`-` for ymd).

- [ ] **Step 1:** Unit tests in `dates.test.ts`:
  - `parseTyped("6/12/2026","dmy") === "2026-12-06"`
  - `parseTyped("12/6/2026","mdy") === "2026-12-06"`
  - `parseTyped("2026-12-06","ymd") === "2026-12-06"`
  - `parseTyped("31/02/2026","dmy") === null`
  - `parseTyped("2026","dmy") === null`
  - `showTyped("2026-12-06","dmy") === "06/12/2026"`
  - `dateOrder` for each of the 5 formats
- [ ] **Step 2: `DateInput.svelte`.**
  - A text `.field` with `inputmode="numeric"` and a placeholder in the chosen order ("dd/mm/yyyy", "mm/dd/yyyy", "yyyy-mm-dd").
  - Beside it, an icon button "Choose from calendar" (new string) that opens a hidden `type="date"` input with `showPicker()`. The hidden input keeps `min` and `max`. Picking a day fills the field and fires the same save as Enter.
  - The part exposes the value as `YYYY-MM-DD` or "". It reports an unreadable text so the parent can show its existing error.
- [ ] **Step 3:** Use `DateInput` in `PassDates.svelte` and `WorkForm.svelte`.
  - Keep PassDates' rules: save on Enter and on leaving; Escape puts the stored value back; `min={FIRST_DAY}` and `max=today()` are checked; the error is announced with the same texts. The comment about typing "2019" no longer applies, so delete it.
  - Keep the focus ring rule from stage 1: the ring stays on the field while its calendar button has focus.
- [ ] **Step 4:** Update the PassDates and WorkForm tests that type ISO text into the date fields so they type in the default order. The test settings use "long", which gives dmy. Add:
  - `a date typed in the chosen order is saved as YYYY-MM-DD`
  - `an impossible date is refused with the error and nothing is saved`
  - `Escape puts the stored date back`
- [ ] **Step 5: Run** `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` and `node scripts/smoke.mjs`. If the smoke types into date fields, update it to the new order. Commit with `feat: date fields follow the chosen date order`.
