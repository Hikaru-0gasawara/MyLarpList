import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { app } from "../state.svelte";
import { t } from "../strings";
import { DEFAULTS } from "../test-settings";
import DateInput from "./DateInput.svelte";

beforeEach(() => void (app.settings = DEFAULTS));

const setup = (props: Record<string, unknown> = {}) => {
  const oninput = vi.fn(), oncommit = vi.fn(), oncancel = vi.fn();
  render(DateInput, { id: "d", label: "Day", value: "2026-11-20", oninput, oncommit, oncancel, ...props });
  const field = screen.getByLabelText("Day") as HTMLInputElement;
  const hidden = document.querySelector<HTMLInputElement>("input[type=date]")!;
  return { field, hidden, oninput, oncommit, oncancel };
};

test("it shows the day in the chosen order, with a placeholder in that order", () => {
  const { field } = setup();
  expect(field.value).toBe("20/11/2026");
  expect(field.placeholder).toBe(t.datePlaceholder.dmy);
  expect(field.getAttribute("inputmode")).toBe("numeric");
});

test("a day after today can be chosen only where it makes sense", async () => {
  const { hidden } = setup();
  expect(hidden.max).not.toBe("");
  cleanup();
  const later = setup({ future: true });
  await fireEvent.click(screen.getByRole("button"));
  expect(later.hidden.max).toBe("");
});

test("the order follows the settings", () => {
  app.settings = { ...DEFAULTS, date_format: "iso" };
  const { field } = setup();
  expect(field.value).toBe("2026-11-20");
  expect(field.placeholder).toBe(t.datePlaceholder.ymd);
});

test("what is typed is reported as a day, or as null when it cannot be read", async () => {
  const { field, oninput } = setup();
  await fireEvent.input(field, { target: { value: "5/1/2025" } });
  await fireEvent.input(field, { target: { value: "31/02/2025" } });
  await fireEvent.input(field, { target: { value: "" } });
  expect(oninput.mock.calls.map(([d]) => d)).toEqual(["2025-01-05", null, ""]);
});

test("Enter and leaving commit only what was changed, once", async () => {
  const { field, oncommit } = setup();
  await fireEvent.blur(field);
  expect(oncommit).not.toHaveBeenCalled();
  await fireEvent.input(field, { target: { value: "5/1/2025" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await fireEvent.blur(field);
  expect(oncommit.mock.calls).toEqual([["2025-01-05"]]);
});

test("Escape puts the shown day back", async () => {
  const { field, oncancel, oncommit } = setup();
  await fireEvent.input(field, { target: { value: "5/1/2025" } });
  await fireEvent.keyDown(field, { key: "Escape" });
  expect(field.value).toBe("20/11/2026");
  expect(oncancel).toHaveBeenCalled();
  await fireEvent.blur(field);
  expect(oncommit).not.toHaveBeenCalled();
});

test("the calendar button opens the hidden date, and a day picked there fills the field and commits", async () => {
  const { field, hidden, oncommit } = setup();
  const showPicker = (hidden.showPicker = vi.fn());
  let seen = "";
  oncommit.mockImplementation(() => void (seen = field.value)); // the parent decides after that what the field shows
  const button = screen.getByRole("button", { name: t.chooseDate("Day") });
  expect(hidden.getAttribute("aria-hidden")).toBe("true");
  expect(hidden.tabIndex).toBe(-1);
  expect(hidden.min).toBe("1900-01-01");
  await fireEvent.click(button);
  expect(showPicker).toHaveBeenCalled();
  hidden.value = "2026-11-23";
  await fireEvent.change(hidden);
  expect(seen).toBe("23/11/2026");
  expect(oncommit.mock.calls).toEqual([["2026-11-23"]]);
});
