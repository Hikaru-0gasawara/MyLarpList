import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { afterClose, arrive, burst, glide, leave, leavePage, roll, still, when } from "./motion";

// jsdom animates nothing: what is asked of the browser is kept here.
const asked: { el: Element; frames: unknown }[] = [];
const root = document.documentElement;
let el: HTMLElement;
beforeEach(() => {
  asked.length = 0;
  Element.prototype.animate = function (this: Element, frames: unknown) {
    asked.push({ el: this, frames });
    return { cancel() {} } as Animation;
  } as typeof Element.prototype.animate;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(10, 10, 40, 20));
  document.body.innerHTML = `<p id="one" data-i="0">Dune</p>`;
  el = document.getElementById("one")!;
});
afterEach(() => {
  delete root.dataset.motion;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
  delete (Element.prototype as Partial<Element>).animate;
});

test("nothing moves, and nothing is drawn, until the root says on", () => {
  for (const motion of [undefined, "off"]) {
    if (motion) root.dataset.motion = motion;
    expect(still()).toBe(true);
    expect([leave(el), arrive(el)]).toEqual([{ duration: 0 }, { duration: 0 }]);
    burst(el, { word: "+1" });
  }
  expect(asked).toEqual([]);
  expect(document.body.children).toHaveLength(1);
});

test("what goes away is gone at once, and its picture cannot be read, found or pressed", async () => {
  root.dataset.motion = "on";
  expect(leave(el)).toEqual({ duration: 0 }); // Svelte takes it out now
  await Promise.resolve(); // the pictures of all that goes with one press are put in together
  const picture = el.nextElementSibling as HTMLElement;
  expect(picture.textContent).toBe("Dune");
  expect(picture.inert || picture.hasAttribute("inert")).toBe(true);
  expect(picture.getAttribute("aria-hidden")).toBe("true");
  expect([picture.id, picture.dataset.i]).toEqual(["", undefined]);
});

test("the picture of a page leaves out what is far below the window", async () => {
  root.dataset.motion = "on";
  document.body.innerHTML = `<main><div class="posters"><p>Dune</p><p>Solaris</p></div></main>`;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return new DOMRect(10, this.textContent === "Solaris" ? innerHeight + 401 : 10, 40, 20);
  });
  leavePage(document.querySelector("main")!, false);
  await Promise.resolve();
  expect([...document.querySelectorAll("main")].map((x) => x.textContent)).toEqual(["DuneSolaris", "Dune"]);
});

test("the ones that stay are all measured before the first one moves", async () => {
  root.dataset.motion = "on";
  document.body.innerHTML = "<p>Dune</p><p>Solaris</p>";
  const did: string[] = [];
  const animate = Element.prototype.animate;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(() => (did.push("measured"), new DOMRect(10, 10, 40, 20)));
  Element.prototype.animate = function (...x) {
    did.push("moved");
    return animate.apply(this, x);
  };
  for (const p of document.querySelectorAll("p")) expect(glide(p, { from: new DOMRect(110, 40, 40, 20) })).toEqual({ duration: 0 });
  await Promise.resolve();
  expect(did).toEqual(["measured", "measured", "moved", "moved"]);
  expect(asked[0].frames).toEqual([{ translate: "100px 30px", scale: "1 1", offset: 0 }]);
  glide(document.body.firstElementChild!, { from: new DOMRect(10, 10, 40, 20) }); // still where it was
  await Promise.resolve();
  expect(asked).toHaveLength(2);
});

test("a number rolls when it changes, up or down, and not when it comes with its page", () => {
  root.dataset.motion = "on";
  when(9, roll)(el);
  when(9, roll)(el);
  expect(asked).toHaveLength(0);
  when(10, roll)(el);
  when(8, roll)(el);
  expect(asked.map((x) => (x.frames as { translate: string[] }).translate[0])).toEqual(["0 0.8em", "0 -0.8em"]);
});

test("a window that closes keeps what it shows until it is out of sight, unless it opened again", () => {
  vi.useFakeTimers();
  const dialog = document.createElement("dialog");
  const done = vi.fn();
  const close = () => afterClose({ currentTarget: dialog } as unknown as Event, done);
  close();
  expect(done).toHaveBeenCalledTimes(1); // nothing moves: at once
  root.dataset.motion = "on";
  close();
  expect(done).toHaveBeenCalledTimes(1);
  dialog.open = true;
  vi.advanceTimersByTime(300);
  expect(done).toHaveBeenCalledTimes(1);
  dialog.open = false;
  close();
  vi.advanceTimersByTime(300);
  expect(done).toHaveBeenCalledTimes(2);
  vi.useRealTimers();
});
