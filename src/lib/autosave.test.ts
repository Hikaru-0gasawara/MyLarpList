import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { autosave } from "./autosave";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const texts = (save: ReturnType<typeof vi.fn>) => save.mock.calls.map(([text]) => text);

test("three keys in a row are one save, with the last text, 500 ms after the last key", async () => {
  const save = vi.fn().mockResolvedValue(undefined);
  const { input } = autosave(save);
  input("a");
  await vi.advanceTimersByTimeAsync(300);
  input("ab");
  await vi.advanceTimersByTimeAsync(300);
  input("abc");
  await vi.advanceTimersByTimeAsync(499);
  expect(save).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(texts(save)).toEqual(["abc"]);
});

test("flush saves at once what is missing, and it is not saved again later", async () => {
  const save = vi.fn().mockResolvedValue(undefined);
  const { input, flush } = autosave(save);
  input("abc");
  await flush();
  expect(texts(save)).toEqual(["abc"]);
  await vi.advanceTimersByTimeAsync(5000);
  await flush();
  expect(texts(save)).toEqual(["abc"]);
});

test("with nothing to save, flush saves nothing", async () => {
  const save = vi.fn();
  await autosave(save).flush();
  expect(save).not.toHaveBeenCalled();
});

test("erasing everything is a text to save too", async () => {
  const save = vi.fn().mockResolvedValue(undefined);
  const { input, flush } = autosave(save);
  input("");
  await flush();
  expect(texts(save)).toEqual([""]);
});

test("after a save that failed, the next key tries again", async () => {
  const save = vi.fn().mockRejectedValueOnce("refused").mockResolvedValue(undefined);
  const { input } = autosave(save);
  input("a");
  await vi.advanceTimersByTimeAsync(500);
  input("ab");
  await vi.advanceTimersByTimeAsync(500);
  expect(texts(save)).toEqual(["a", "ab"]);
});

test("after a save that failed, flush tries the same text again, and never fails itself", async () => {
  const save = vi.fn().mockRejectedValueOnce("refused").mockRejectedValueOnce("refused").mockResolvedValue(undefined);
  const { input, flush } = autosave(save);
  input("a");
  await vi.advanceTimersByTimeAsync(500);
  await flush();
  await flush();
  await flush();
  expect(texts(save)).toEqual(["a", "a", "a"]);
});

test("one save at a time: what was typed meanwhile waits for the one that is running", async () => {
  let end!: () => void;
  const save = vi.fn().mockReturnValueOnce(new Promise<void>((r) => (end = r))).mockResolvedValue(undefined);
  const { input, flush } = autosave(save);
  input("a");
  await vi.advanceTimersByTimeAsync(500);
  input("ab");
  const flushed = vi.fn();
  void flush().then(flushed);
  await vi.advanceTimersByTimeAsync(5000);
  expect(texts(save)).toEqual(["a"]);
  expect(flushed).not.toHaveBeenCalled();
  end();
  await vi.advanceTimersByTimeAsync(0);
  expect(texts(save)).toEqual(["a", "ab"]);
  expect(flushed).toHaveBeenCalled();
});

test("flush waits for a save that is already running, so that nobody leaves before it ends", async () => {
  let end!: () => void;
  const { input, flush } = autosave(vi.fn(() => new Promise<void>((r) => (end = r))));
  input("a");
  await vi.advanceTimersByTimeAsync(500);
  const flushed = vi.fn();
  void flush().then(flushed);
  await vi.advanceTimersByTimeAsync(5000);
  expect(flushed).not.toHaveBeenCalled();
  end();
  await vi.advanceTimersByTimeAsync(0);
  expect(flushed).toHaveBeenCalled();
});

test("a failed save does not put an older text over what was typed meanwhile", async () => {
  let fail!: (e: unknown) => void;
  const save = vi.fn().mockReturnValueOnce(new Promise<void>((_, r) => (fail = r))).mockResolvedValue(undefined);
  const { input, flush } = autosave(save);
  input("a");
  await vi.advanceTimersByTimeAsync(500);
  input("ab");
  fail("refused");
  await flush();
  await flush();
  expect(texts(save)).toEqual(["a", "ab"]);
});
