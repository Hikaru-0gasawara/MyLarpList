import { render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../api";
import Thumb from "./Thumb.svelte";

vi.mock("../api");

/** By the box of each picture: tells it that it reached the screen, or left it. */
let see: ((on: boolean) => void)[];
let come: ((name: string | null) => void)[];
const settle = () => new Promise((r) => setTimeout(r));

beforeEach(() => {
  vi.resetAllMocks();
  [see, come] = [[], []];
  vi.stubGlobal("IntersectionObserver", class {
    on = true;
    constructor(tell: (entries: { isIntersecting: boolean }[]) => void) {
      see.push((isIntersecting) => this.on && tell([{ isIntersecting }]));
    }
    observe() {}
    disconnect() {
      this.on = false;
    }
  });
  vi.mocked(api.catalogThumb).mockImplementation(() => new Promise((r) => come.push(r)));
});
afterEach(() => vi.unstubAllGlobals());

const cover = (code: string) => render(Thumb, { source: "openlibrary", url: null, type: "book", code, children: createRawSnippet(() => ({ render: () => "<i></i>" })) });
const asked = () => vi.mocked(api.catalogThumb).mock.calls.map(([, , code]) => code);

test("three pictures at most are asked for at once by code, and one that left the screen before its turn is not", async () => {
  const covers = ["a", "b", "c", "d", "e", "f", "g"].map(cover);
  see.slice(0, 6).forEach((tell) => tell(true));
  expect(asked()).toEqual(["a", "b", "c"]);
  see[3](false); // scrolled past
  covers[4].unmount(); // its page was left
  come[0](null);
  await settle();
  expect(asked()).toEqual(["a", "b", "c", "f"]);
  see[3](true); // and back
  come[1](null);
  await settle();
  expect(asked()).toEqual(["a", "b", "c", "f", "d"]);
  come.forEach((r) => r(null)); // the line is shared: the next test finds it empty
  await settle();
});

test("a picture on its way is not asked for again, and shows even if its cover left the screen meanwhile", async () => {
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://${name}`);
  const { container } = cover("a");
  see[0](true);
  see[0](false);
  see[0](true);
  come[0]("a.jpg");
  await settle();
  expect([asked(), container.querySelector("img")?.getAttribute("src")]).toEqual([["a"], "asset://a.jpg"]);
});
