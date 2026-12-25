import { fireEvent, render, screen } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import { t } from "../strings";
import { DEFAULTS } from "../test-settings";
import type { ScoreFormat } from "../types";
import ScoreInput from "./ScoreInput.svelte";

const never = () => new Promise<void>(() => {});

function setup(score: number | null, format: ScoreFormat = "ten", onsave = vi.fn()) {
  const onlive = vi.fn();
  const view = render(ScoreInput, { score, settings: { ...DEFAULTS, score_format: format }, onlive, onsave });
  return { onsave, onlive, view };
}
const field = () => screen.getByLabelText(t.score.typeLabel) as HTMLInputElement;
const bar = () => screen.getByLabelText(t.score.label) as HTMLInputElement;
const big = () => screen.getByLabelText(t.score.mine) as HTMLInputElement;

test("a wrong number is refused with a sentence, and the saved value comes back on leaving", async () => {
  const { onsave } = setup(90);
  await fireEvent.input(field(), { target: { value: "11" } });
  expect(field().getAttribute("aria-invalid")).toBe("true");
  expect(screen.getByRole("status").textContent).toBe(t.score.invalidTen);
  expect(field().getAttribute("aria-describedby")).toBe(screen.getByRole("status").id);
  await fireEvent.blur(field());
  expect(onsave).not.toHaveBeenCalled();
  expect(field().value).toBe("9.0");
  expect(field().getAttribute("aria-invalid")).toBeNull();
  expect(screen.getByRole("status").textContent).toBe("");
});

test("Enter saves once, and leaving the field afterwards does not save again", async () => {
  const { onsave, onlive } = setup(90);
  await fireEvent.input(field(), { target: { value: "8,7" } });
  expect(onlive).toHaveBeenCalledWith(87);
  expect(onsave).not.toHaveBeenCalled();
  await fireEvent.keyDown(field(), { key: "Enter" });
  await fireEvent.blur(field());
  expect(onsave.mock.calls).toEqual([[87]]);
});

test("leaving a typed value saves it, and an unchanged value saves nothing", async () => {
  const { onsave } = setup(90);
  await fireEvent.input(field(), { target: { value: "9" } });
  await fireEvent.blur(field());
  expect(onsave).not.toHaveBeenCalled();
  await fireEvent.input(field(), { target: { value: "7" } });
  await fireEvent.blur(field());
  expect(onsave.mock.calls).toEqual([[70]]);
});

test("an emptied field is not a removal", async () => {
  const { onsave } = setup(90);
  await fireEvent.input(field(), { target: { value: "" } });
  await fireEvent.blur(field());
  expect(onsave).not.toHaveBeenCalled();
  expect(field().value).toBe("9.0");
});

test("Esc returns to the saved value", async () => {
  const { onsave, onlive } = setup(90);
  await fireEvent.input(field(), { target: { value: "5" } });
  await fireEvent.keyDown(field(), { key: "Escape" });
  expect(field().value).toBe("9.0");
  expect(onlive).toHaveBeenLastCalledWith(90);
  await fireEvent.blur(field());
  expect(onsave).not.toHaveBeenCalled();
});

test("the bar shows the tier live and saves when released", async () => {
  const { onsave, onlive } = setup(90);
  await fireEvent.input(bar(), { target: { value: "6.7" } });
  expect(onlive).toHaveBeenCalledWith(67);
  expect(screen.getByText("Six Seven")).toBeTruthy();
  expect(bar().getAttribute("aria-valuetext")).toBe("6.7, Six Seven");
  expect(onsave).not.toHaveBeenCalled();
  await fireEvent.change(bar(), { target: { value: "6.7" } });
  expect(onsave.mock.calls).toEqual([[67]]);
});

test("without a score the bar rests in the middle and nothing is saved", () => {
  const { onsave } = setup(null);
  expect([big().value, big().placeholder]).toEqual(["", "–"]);
  expect(screen.getByText(t.score.none)).toBeTruthy();
  expect(screen.queryByRole("button", { name: t.score.remove })).toBeNull();
  expect(bar().value).toBe("5");
  expect(field().value).toBe("");
  expect(onsave).not.toHaveBeenCalled();
});

test("Remove score sends null", async () => {
  const { onsave } = setup(90);
  await fireEvent.click(screen.getByRole("button", { name: t.score.remove }));
  expect(onsave.mock.calls).toEqual([[null]]);
});

test("the input follows a score changed from outside", async () => {
  const { view } = setup(90);
  await view.rerender({ score: 55 });
  expect(field().value).toBe("5.5");
  expect(bar().value).toBe("5.5");
});

test("letters save the value of the letter", async () => {
  const { onsave } = setup(90, "letters", vi.fn(never));
  await fireEvent.click(screen.getByRole("button", { name: "B+" }));
  expect(onsave.mock.calls).toEqual([[88]]);
  expect(screen.getByRole("button", { name: "B+" }).getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("button", { name: "A-" }).getAttribute("aria-pressed")).toBe("false");
  // Each letter says the scores it covers.
  expect(["S", "A+", "A", "F", "F-"].map((name) => screen.getByRole("button", { name }).title)).toEqual(["100", "97 to 99", "93 to 96", "1 to 39", "0"]);
});

const filled = () => [...document.querySelectorAll<HTMLElement>(".stars i")].map((i) => i.style.getPropertyValue("--f"));

test("stars are given in quarters: shown while the bar moves, and saved when it is let go", async () => {
  const { onsave, onlive } = setup(90, "stars", vi.fn(never));
  expect(filled()).toEqual(["100%", "100%", "100%", "100%", "50%"]);
  await fireEvent.input(bar(), { target: { value: "9" } });
  expect(onlive).toHaveBeenLastCalledWith(45);
  expect(filled()).toEqual(["100%", "100%", "25%", "0%", "0%"]);
  expect(bar().getAttribute("aria-valuetext")).toBe("2.25 stars, Bad");
  expect(onsave).not.toHaveBeenCalled();
  await fireEvent.change(bar(), { target: { value: "9" } });
  await fireEvent.click(screen.getByRole("button", { name: "0 stars" }));
  expect(onsave.mock.calls).toEqual([[45], [0]]);
  expect(screen.getByRole("button", { name: "0 stars" }).getAttribute("aria-pressed")).toBe("true");
});

test("a score given in another format reads as its quarter, and to look at it saves nothing", async () => {
  const { onsave } = setup(98, "stars");
  expect(bar().value).toBe("19");
  expect([big().value, big().classList.contains("long")]).toEqual(["4.75★", true]); // five characters in the room of four
  await fireEvent.focus(bar());
  await fireEvent.blur(bar());
  expect(onsave).not.toHaveBeenCalled();
});

test("a bar let go where it was pressed leaves nothing on screen that is not stored", async () => {
  const let_go = async () => (await fireEvent.pointerUp(bar()), await new Promise((done) => setTimeout(done)));
  // No score, dragged and let go at the left end: the browser sends no `change`, and 0 is what is on screen.
  const none = setup(null, "stars");
  await fireEvent.input(bar(), { target: { value: "8" } });
  await fireEvent.input(bar(), { target: { value: "0" } });
  await let_go();
  expect(none.onsave.mock.calls).toEqual([[0]]);
  none.view.unmount();
  // Back on the quarter of a score given in another format: that score stays.
  const { onsave, onlive } = setup(98, "stars");
  await fireEvent.input(bar(), { target: { value: "12" } });
  await fireEvent.input(bar(), { target: { value: "19" } });
  expect(onlive).toHaveBeenLastCalledWith(95);
  await let_go();
  expect(onlive).toHaveBeenLastCalledWith(98);
  expect(onsave).not.toHaveBeenCalled();
  // A bar that did move saves once, by its `change`.
  await fireEvent.input(bar(), { target: { value: "12" } });
  await fireEvent.pointerUp(bar());
  await fireEvent.change(bar(), { target: { value: "12" } });
  await let_go();
  expect(onsave.mock.calls).toEqual([[60]]);
});

test("the focus stays with the control when Remove score goes away", async () => {
  for (const format of ["ten", "letters", "stars"] as const) {
    const { onsave, view } = setup(90, format);
    screen.getByRole("button", { name: t.score.remove }).focus();
    await fireEvent.click(screen.getByRole("button", { name: t.score.remove }));
    expect(onsave.mock.calls).toEqual([[null]]);
    expect(document.activeElement).toBe(view.container.querySelector(".si"));
    view.unmount();
  }
});

test("without a score the stars are empty and say so", () => {
  setup(null, "stars");
  expect(filled()).toEqual(Array(5).fill("0%"));
  expect([bar().value, bar().getAttribute("aria-valuetext")]).toEqual(["0", t.score.none]);
  expect(screen.getByRole("button", { name: "0 stars" }).getAttribute("aria-pressed")).toBe("false");
});

test("a percentage field shows the sign and accepts whole numbers", async () => {
  const { onsave } = setup(94, "percent");
  expect(field().value).toBe("94");
  expect(screen.getByText(t.score.percentSign)).toBeTruthy();
  await fireEvent.input(field(), { target: { value: "9.4" } });
  expect(screen.getByRole("status").textContent).toBe(t.score.invalidHundred);
  await fireEvent.input(field(), { target: { value: "80%" } });
  await fireEvent.keyDown(field(), { key: "Enter" });
  expect(onsave.mock.calls).toEqual([[80]]);
});

const deferred = () => {
  let resolve!: () => void;
  const promise = new Promise<void>((r) => (resolve = r));
  return { promise, resolve };
};

test("a refused save shows the stored score again and can be tried again", async () => {
  const onsave = vi.fn().mockRejectedValue(new Error("refused"));
  setup(90, "ten", onsave);
  await fireEvent.input(field(), { target: { value: "6.7" } });
  await fireEvent.keyDown(field(), { key: "Enter" });
  await vi.waitFor(() => expect(field().value).toBe("9.0"));
  await fireEvent.input(field(), { target: { value: "6.7" } });
  await fireEvent.keyDown(field(), { key: "Enter" });
  expect(onsave.mock.calls).toEqual([[67], [67]]);
});

test("the new value stays on screen while the save is pending, and a late first save does not clear a second", async () => {
  const first = deferred();
  const second = deferred();
  const onsave = vi.fn().mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  setup(90, "ten", onsave);
  await fireEvent.change(bar(), { target: { value: "6.7" } });
  expect(field().value).toBe("6.7");
  expect(screen.getByText("Six Seven")).toBeTruthy();
  await fireEvent.change(bar(), { target: { value: "5" } });
  first.resolve();
  await first.promise;
  expect(field().value).toBe("5.0");
  second.resolve();
  await vi.waitFor(() => expect(field().value).toBe("9.0"));
});

test("a score that goes 90, 67, 90 from outside shows 9.0 at the end", async () => {
  const { view } = setup(90);
  await fireEvent.input(field(), { target: { value: "6.7" } });
  await fireEvent.keyDown(field(), { key: "Enter" });
  await view.rerender({ score: 67 });
  await view.rerender({ score: 90 });
  expect(field().value).toBe("9.0");
  expect(screen.getByText("Awesome")).toBeTruthy();
});

test("a bar dragged away and back still follows a change from outside", async () => {
  const { view } = setup(90);
  await fireEvent.input(bar(), { target: { value: "5" } });
  await fireEvent.input(bar(), { target: { value: "9" } });
  await view.rerender({ score: 55 });
  expect(field().value).toBe("5.5");
  expect(bar().value).toBe("5.5");
});

test("a change from outside that ends a trial tells the new score", async () => {
  const { view, onlive } = setup(90);
  await fireEvent.input(bar(), { target: { value: "5" } });
  await view.rerender({ score: 55 });
  expect(onlive).toHaveBeenLastCalledWith(55);
});

test("leaving the bar ends the trial", async () => {
  const { onlive } = setup(90);
  await fireEvent.input(bar(), { target: { value: "5" } });
  await fireEvent.blur(bar());
  expect(field().value).toBe("9.0");
  expect(onlive).toHaveBeenLastCalledWith(90);
});

test("a change from outside in the middle of typing keeps the typed text until Enter", async () => {
  const { view, onsave } = setup(90);
  await fireEvent.input(field(), { target: { value: "8" } });
  await view.rerender({ score: 55 });
  expect(field().value).toBe("8");
  await fireEvent.keyDown(field(), { key: "Enter" });
  expect(onsave.mock.calls).toEqual([[80]]);
});

test("with no score, moving the bar previews and saves", async () => {
  const { onsave, onlive } = setup(null);
  await fireEvent.input(bar(), { target: { value: "3" } });
  expect(onlive).toHaveBeenCalledWith(30);
  expect(field().value).toBe("3.0");
  await fireEvent.change(bar(), { target: { value: "3" } });
  expect(onsave.mock.calls).toEqual([[30]]);
});

test("the number field follows the bar and typed text is dropped by it", async () => {
  setup(90);
  await fireEvent.input(field(), { target: { value: "8" } });
  await fireEvent.input(bar(), { target: { value: "6.2" } });
  expect(field().value).toBe("6.2");
  expect(screen.getByRole("status").textContent).toBe("");
});

test("typing something invalid sends the stored score to onlive and keeps the text", async () => {
  const { onlive } = setup(90);
  await fireEvent.input(field(), { target: { value: "1" } });
  expect(onlive).toHaveBeenLastCalledWith(10);
  await fireEvent.input(field(), { target: { value: "11" } });
  expect(onlive).toHaveBeenLastCalledWith(90);
  expect(field().value).toBe("11");
  expect(screen.getByRole("status").textContent).toBe(t.score.invalidTen);
  await fireEvent.input(field(), { target: { value: "" } });
  expect(field().value).toBe("");
  expect(screen.getByRole("status").textContent).toBe("");
});

test("Esc stops here when it undoes something and passes through when it does not", async () => {
  setup(90);
  expect(await fireEvent.keyDown(field(), { key: "Escape" })).toBe(true);
  await fireEvent.input(field(), { target: { value: "5" } });
  expect(await fireEvent.keyDown(field(), { key: "Escape" })).toBe(false);
  await fireEvent.input(bar(), { target: { value: "5" } });
  expect(await fireEvent.keyDown(bar(), { key: "Escape" })).toBe(false);
  expect(field().value).toBe("9.0");
});

const last = (onlive: ReturnType<typeof vi.fn>) => onlive.mock.lastCall?.[0];
const enter = async (text: string) => {
  await fireEvent.input(field(), { target: { value: text } });
  await fireEvent.keyDown(field(), { key: "Enter" });
};

test("a refused save gives the stored score back to the preview outside", async () => {
  const save = deferred();
  const { onlive } = setup(90, "ten", vi.fn(() => save.promise.then(() => Promise.reject("refused"))));
  await enter("6.7");
  expect(last(onlive)).toBe(67);
  save.resolve();
  await vi.waitFor(() => expect(last(onlive)).toBe(90));
});

test("leaving the field while the save is pending keeps the new score in the preview", async () => {
  const { onlive } = setup(90, "ten", vi.fn(never));
  await enter("6.7");
  await fireEvent.blur(field());
  expect(last(onlive)).toBe(67);
  await fireEvent.input(bar(), { target: { value: "5" } });
  await fireEvent.blur(bar());
  expect(last(onlive)).toBe(67);
  expect(field().value).toBe("6.7");
});

test("the answer to an older save does not clear the newer value that is still pending", async () => {
  const first = deferred();
  const { view, onlive } = setup(90, "ten", vi.fn().mockReturnValueOnce(first.promise).mockReturnValue(never()));
  await enter("6.7");
  await enter("5");
  await view.rerender({ score: 67 });
  first.resolve();
  await first.promise;
  expect(field().value).toBe("5.0");
  expect(last(onlive)).toBe(50);
});

test("a save that ends while the person is trying another value does not disturb it", async () => {
  const save = deferred();
  const { view, onlive } = setup(90, "ten", vi.fn(() => save.promise));
  await fireEvent.change(bar(), { target: { value: "6.7" } });
  await fireEvent.input(bar(), { target: { value: "3" } });
  await view.rerender({ score: 67 });
  save.resolve();
  await new Promise((r) => setTimeout(r));
  expect(field().value).toBe("3.0");
  expect(last(onlive)).toBe(30);
  await fireEvent.blur(bar());
  expect(field().value).toBe("6.7");
  expect(last(onlive)).toBe(67);
});

test("another score format drops what was being tried", async () => {
  const { view, onlive, onsave } = setup(90);
  await fireEvent.input(field(), { target: { value: "5" } });
  await view.rerender({ settings: { ...DEFAULTS, score_format: "percent" } });
  expect(field().value).toBe("90");
  expect(last(onlive)).toBe(90);
  await fireEvent.blur(field());
  expect(onsave).not.toHaveBeenCalled();
});

test("a press on the big score selects it, and what is typed there moves the bar and is saved once", async () => {
  const { onsave, onlive } = setup(90, "ten", vi.fn(never));
  for (let i = 0; i < 2; i++) { // a second press selects it again, in place of putting the caret between two digits
    expect(await fireEvent.mouseDown(big())).toBe(false);
    expect([document.activeElement, big().selectionStart, big().selectionEnd]).toEqual([big(), 0, 3]);
    big().setSelectionRange(1, 1);
  }
  await fireEvent.input(big(), { target: { value: "6.7" } });
  expect(last(onlive)).toBe(67);
  expect([bar().value, field().value]).toEqual(["6.7", "6.7"]);
  expect(screen.getByText("Six Seven")).toBeTruthy();
  expect(onsave).not.toHaveBeenCalled();
  expect(await fireEvent.mouseDown(big())).toBe(true); // in the middle of typing, a press only moves the caret
  await fireEvent.keyDown(big(), { key: "Enter" });
  await fireEvent.blur(big());
  expect(onsave.mock.calls).toEqual([[67]]);
});

test("leaving the big score saves it, and to look at it saves nothing", async () => {
  const { onsave } = setup(98, "stars", vi.fn(never)); // read as 4.75, which is 95
  await fireEvent.focus(big());
  await fireEvent.keyDown(big(), { key: "Enter" });
  await fireEvent.blur(big());
  await fireEvent.input(big(), { target: { value: "" } }); // emptied is not removed
  await fireEvent.blur(big());
  expect([onsave.mock.calls, big().value]).toEqual([[], "4.75★"]);
  for (const same of ["4.75★", "4,75"]) { // another one, and back to what was there
    for (const value of ["3", same]) await fireEvent.input(big(), { target: { value } });
    expect(big().getAttribute("aria-invalid")).toBeNull();
    await fireEvent.blur(big());
  }
  expect([onsave.mock.calls, big().value]).toEqual([[], "4.75★"]);
  await fireEvent.input(big(), { target: { value: "4,5" } });
  await fireEvent.blur(big());
  expect([onsave.mock.calls, big().value]).toEqual([[[90]], "4.5★"]);
});

test("what is no score is refused under the big one, and stays there to be corrected", async () => {
  for (const [format, message] of [["ten", t.score.invalidTen], ["hundred", t.score.invalidHundred], ["percent", t.score.invalidHundred], ["letters", t.score.invalidLetters], ["stars", t.score.invalidStars]] as const) {
    const { onsave, onlive, view } = setup(90, format);
    const was = big().value;
    await fireEvent.input(big(), { target: { value: "x" } });
    await fireEvent.keyDown(big(), { key: "Enter" });
    expect([big().value, big().getAttribute("aria-invalid"), screen.getByRole("alert").textContent]).toEqual(["x", "true", message]);
    expect(big().getAttribute("aria-describedby")).toBe(screen.getByRole("alert").id);
    expect(await fireEvent.keyDown(big(), { key: "Escape" })).toBe(false); // it undid something, and stops here
    expect([big().value, big().getAttribute("aria-invalid"), screen.queryByRole("alert")]).toEqual([was, null, null]);
    expect(await fireEvent.keyDown(big(), { key: "Escape" })).toBe(true);
    expect(onsave).not.toHaveBeenCalled();
    expect([undefined, 90]).toContain(last(onlive));
    view.unmount();
  }
});

test("a decimal is not refused halfway, key by key", async () => {
  const { onlive } = setup(90);
  for (const value of ["8", "8.", "8.7"]) {
    await fireEvent.input(big(), { target: { value } });
    expect(screen.queryByRole("alert")).toBeNull();
  }
  expect(onlive.mock.calls).toEqual([[80], [80], [87]]);
});

test("a refused save gives the big score back, all of it ready for another one", async () => {
  const save = deferred();
  setup(90, "ten", vi.fn(() => save.promise.then(() => Promise.reject("refused"))));
  big().focus();
  await fireEvent.input(big(), { target: { value: "5" } });
  await fireEvent.keyDown(big(), { key: "Enter" });
  expect(big().value).toBe("5.0");
  save.resolve();
  await vi.waitFor(() => expect(big().value).toBe("9.0"));
  expect([big().selectionStart, big().selectionEnd]).toEqual([0, 3]);
});

test("on the page of a work the score and the tier are only in the stub", () => {
  render(ScoreInput, { score: 90, settings: DEFAULTS, onsave: vi.fn(), solo: true });
  expect(screen.queryByText("Awesome")).toBeNull();
  expect(bar().getAttribute("aria-valuetext")).toBe("9.0, Awesome");
});
