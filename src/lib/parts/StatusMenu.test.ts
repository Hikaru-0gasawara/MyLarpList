import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect, onTestFinished, test, vi } from "vitest";
import { statusName } from "../library";
import { t } from "../strings";
import StatusMenu from "./StatusMenu.svelte";

vi.mock("../api");

const items = () => screen.getAllByRole("menuitemradio");
const key = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
/** The button that opened the menu, with the focus, as a click leaves it. */
function opener() {
  const button = document.createElement("button");
  document.body.append(button);
  onTestFinished(() => button.remove());
  button.focus();
  return button;
}

test("the_menu_opens_on_the_checked_status_and_the_arrows_walk_it", async () => {
  const view = render(StatusMenu, { label: t.found.statusOf("Dune"), header: t.found.changeTip, type: "book", current: "finished", onpick: vi.fn(), onclose: vi.fn() });
  expect(screen.getByRole("menu", { name: "Status of Dune" })).toBeTruthy();
  expect(screen.getByText("Change status").getAttribute("aria-hidden")).toBe("true");
  expect(items().map((i) => i.textContent)).toEqual(["planned", "in_progress", "finished", "dropped"].map((s) => statusName(s as "planned", "book")));
  expect(items().map((i) => i.getAttribute("aria-checked"))).toEqual(["false", "false", "true", "false"]);
  expect(document.activeElement).toBe(items()[2]);
  await key("ArrowDown");
  expect(document.activeElement).toBe(items()[3]);
  await key("ArrowDown"); // round to the first
  expect(document.activeElement).toBe(items()[0]);
  await key("ArrowUp");
  expect(document.activeElement).toBe(items()[3]);
  await key("Home");
  expect(document.activeElement).toBe(items()[0]);
  await key("End");
  expect(document.activeElement).toBe(items()[3]);
  view.unmount();
  // Nothing checked yet: it opens on Planned.
  render(StatusMenu, { label: t.found.addAs("Dune"), header: t.found.addAsHead, type: "book", current: null, onpick: vi.fn(), onclose: vi.fn() });
  expect(screen.getByRole("menu", { name: "Add Dune as" })).toBeTruthy();
  expect(items().map((i) => i.getAttribute("aria-checked"))).toEqual(["false", "false", "false", "false"]);
  expect(document.activeElement).toBe(items()[0]);
});

test("escape_and_tab_close_it_and_return_focus", async () => {
  for (const name of ["Escape", "Tab"]) {
    const button = opener();
    const onclose = vi.fn();
    const view = render(StatusMenu, { label: t.found.addAs("Dune"), header: t.found.addAsHead, type: "book", current: null, onpick: vi.fn(), onclose });
    await key("ArrowDown");
    expect(await key(name)).toBe(false); // Tab does not go on to the next control: it goes back to the button
    expect(onclose).toHaveBeenCalled();
    expect(document.activeElement).toBe(button);
    view.unmount();
  }
});

test("a scroll closes it, as it would be left away from its button", async () => {
  const button = opener();
  const onclose = vi.fn();
  const view = render(StatusMenu, { label: t.found.addAs("Dune"), header: t.found.addAsHead, type: "book", current: null, onpick: vi.fn(), onclose });
  await fireEvent.scroll(document.body);
  expect(onclose).toHaveBeenCalled();
  expect(document.activeElement).toBe(button);
  view.unmount();
  onclose.mockClear();
  await fireEvent.scroll(document.body); // gone with the menu
  expect(onclose).not.toHaveBeenCalled();
});

test("it grows from its button, also over it and where the window ends", async () => {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(180);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(160);
  onTestFinished(() => void vi.restoreAllMocks());
  const from = async (left: number, top: number) => {
    opener().getBoundingClientRect = () => new DOMRect(left, top, 30, 30);
    const view = render(StatusMenu, { label: t.found.addAs("Dune"), header: t.found.addAsHead, type: "book", current: null, onpick: vi.fn(), onclose: vi.fn() });
    await tick();
    const { transformOrigin } = screen.getByRole("menu").style;
    view.unmount();
    return transformOrigin;
  };
  expect(await from(100, 100)).toBe("0px 0px");
  expect(await from(100, innerHeight - 40)).toBe("0px 100%");
  expect(await from(innerWidth - 40, 100)).toBe("148px 0px"); // the menu ends 8 before the window, and its button starts 40 before it
});

test("a window switch closes it with the focus on its button, not on the page", async () => {
  const button = opener();
  const onclose = vi.fn();
  render(StatusMenu, { label: t.found.addAs("Dune"), header: t.found.addAsHead, type: "book", current: null, onpick: vi.fn(), onclose });
  await fireEvent.focusOut(items()[0], { relatedTarget: null });
  expect(onclose).toHaveBeenCalled();
  expect(document.activeElement).toBe(button);
});
