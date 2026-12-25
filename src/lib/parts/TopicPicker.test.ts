import { fireEvent, render, screen } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import { app } from "../state.svelte";
import { t } from "../strings";
import TopicPicker from "./TopicPicker.svelte";

vi.mock("../api");

const ALL = ["Body horror", "Comedy", "Drama", "Horror", "Sci-fi", "Slice of life", "War"];

// The parent keeps the topics, as the form does.
function setup(topics: string[] = [], all = ALL) {
  const onchange = vi.fn((next: string[]) => void view.rerender({ topics: next }));
  const view = render(TopicPicker, { topics, all, onchange });
  return { onchange, now: () => onchange.mock.lastCall?.[0] };
}
const field = () => screen.getByRole("combobox") as HTMLInputElement;
const type = (value: string) => fireEvent.input(field(), { target: { value } });
const key = (key: string, on: Element = field(), more = {}) => fireEvent.keyDown(on, { key, ...more });
const options = () => screen.queryAllByRole("option").map((o) => o.textContent?.trim());
const active = () => document.getElementById(field().getAttribute("aria-activedescendant") ?? "")?.textContent?.trim();
const button = (name: string) => screen.getByRole("button", { name });

test("typing suggests what matches, and Enter adds the first", async () => {
  const { now } = setup();
  await type("hor");
  expect(options()).toEqual(["Horror", "Body horror", t.topics.create("hor")]);
  expect(field().getAttribute("aria-expanded")).toBe("true");
  expect(active()).toBe("Horror");
  await key("Enter");
  expect(now()).toEqual(["Horror"]);
  expect(field().value).toBe("");
  expect(field().getAttribute("aria-expanded")).toBe("false");
});

test("the same topic never enters twice, whatever the case and the accents", async () => {
  const { onchange } = setup(["Horror", "Ação"]);
  for (const again of ["horror", "HORROR ", "acao"]) {
    await type(again);
    // "Body horror" also matches, but it is not what the person wrote.
    expect(options()).toEqual(again === "acao" ? [] : ["Body horror"]);
    expect(active()).toBeUndefined();
    await key("Enter");
    expect(field().value).toBe("");
  }
  expect(onchange).not.toHaveBeenCalled();
});

test("a new topic can be created, and one that exists keeps its spelling", async () => {
  const { now } = setup([], [...ALL, "Ficção"]);
  await type(" Moral  decay ");
  expect(options()).toEqual([t.topics.create("Moral decay")]);
  await key("Enter");
  expect(now()).toEqual(["Moral decay"]);
  await type("ficcao");
  expect(options()).toEqual(["Ficção"]);
  await key("Enter");
  expect(now()).toEqual(["Moral decay", "Ficção"]);
});

test("a new topic that is part of another is reached with the arrows", async () => {
  const { now } = setup();
  await type("body");
  expect(active()).toBe("Body horror");
  await key("ArrowDown");
  expect(active()).toBe(t.topics.create("body"));
  await key("ArrowDown");
  expect(active()).toBe("Body horror");
  await key("ArrowUp");
  await key("Enter");
  expect(now()).toEqual(["body"]);
});

test("the arrow opens every topic that is not chosen yet, with the first one marked", async () => {
  const { now } = setup(["Drama"]);
  expect(options()).toEqual([]);
  await key("ArrowDown");
  expect(options()).toEqual(ALL.filter((x) => x !== "Drama"));
  expect(active()).toBe("Body horror");
  await key("Enter");
  expect(now()).toEqual(["Drama", "Body horror"]);
});

test("a click opens the list, and a click on a suggestion adds it and keeps the focus in the field", async () => {
  const { now, onchange } = setup();
  field().focus();
  await fireEvent.click(field());
  expect(active()).toBeUndefined();
  await key("Enter");
  expect(onchange).not.toHaveBeenCalled();
  const war = screen.getByRole("option", { name: "War" });
  expect(await fireEvent.mouseDown(war)).toBe(false);
  await fireEvent.click(war);
  expect(now()).toEqual(["War"]);
});

test("Enter never leaves the field, even when it is empty", async () => {
  const { onchange } = setup(["Horror"]);
  expect(await key("Enter")).toBe(false);
  await type("war");
  expect(await key("Enter")).toBe(false);
  expect(onchange).toHaveBeenCalledTimes(1);
});

test("Esc closes the suggestions, then empties the field, then passes through", async () => {
  const { onchange } = setup();
  const outside = vi.fn();
  document.body.addEventListener("keydown", outside);
  await type("hor");
  expect(await key("Escape")).toBe(false);
  expect(options()).toEqual([]);
  expect(field().value).toBe("hor");
  expect(await key("Escape")).toBe(false);
  expect(field().value).toBe("");
  expect(outside).not.toHaveBeenCalled();
  expect(await key("Escape")).toBe(true);
  expect(outside).toHaveBeenCalledTimes(1);
  expect(onchange).not.toHaveBeenCalled();
  document.body.removeEventListener("keydown", outside);
});

test("with the suggestions closed, Enter adds exactly what was typed", async () => {
  const { now } = setup();
  await type("hor");
  await key("Escape");
  await key("Enter");
  expect(now()).toEqual(["hor"]);
});

test("Backspace in the empty field removes the last one, but not while it is held down", async () => {
  const { now, onchange } = setup(["Horror", "War"]);
  await type("a");
  await key("Backspace");
  expect(onchange).not.toHaveBeenCalled();
  await type("");
  await key("Backspace", field(), { repeat: true });
  expect(onchange).not.toHaveBeenCalled();
  await key("Backspace");
  expect(now()).toEqual(["Horror"]);
});

test("leaving the field adds nothing, not even the suggestion that is marked, and what was typed stays", async () => {
  const { onchange } = setup();
  const next = document.body.appendChild(document.createElement("button"));
  field().focus();
  await type("war");
  expect(options().length).toBeGreaterThan(0);
  await fireEvent.focusOut(field()); // another window: the field is still the active element
  expect(options().length).toBeGreaterThan(0);
  next.focus();
  await vi.waitFor(() => expect(options()).toEqual([]));
  expect(onchange).not.toHaveBeenCalled();
  expect(field().value).toBe("war");
  next.remove();
});

test("the order changes with the button and with the arrows, and the focus follows the topic", async () => {
  const { now } = setup(["Horror", "War", "Drama", "Comedy"]);
  expect(screen.queryByRole("button", { name: t.topics.earlier("Horror") })).toBeNull();
  await fireEvent.click(button(t.topics.earlier("Drama")));
  expect(now()).toEqual(["Horror", "Drama", "War", "Comedy"]);
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.topics.earlier("Drama"))));
  await key("ArrowLeft", button(t.topics.earlier("Drama")));
  expect(now()).toEqual(["Drama", "Horror", "War", "Comedy"]);
  // The first one has nowhere to go, so the focus stays on what is left of it.
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.topics.remove("Drama"))));
  await key("ArrowLeft", button(t.topics.remove("Drama")));
  await key("ArrowRight", button(t.topics.remove("Drama")));
  expect(now()).toEqual(["Horror", "Drama", "War", "Comedy"]);
  expect(app.said).toBe(t.topics.moved("Drama", 2, 4));
});

test("removing one leaves the focus in the field", async () => {
  const { now } = setup(["Horror", "War"]);
  await fireEvent.click(button(t.topics.remove("Horror")));
  expect(now()).toEqual(["War"]);
  expect(document.activeElement).toBe(field());
  expect(app.said).toBe(t.topics.removed("Horror"));
});

test("the hint about the card belongs to the field", () => {
  setup();
  expect(document.getElementById(field().getAttribute("aria-describedby")!)?.textContent).toContain("first three");
  expect(document.getElementById(field().getAttribute("aria-controls")!)).toBeTruthy();
});
