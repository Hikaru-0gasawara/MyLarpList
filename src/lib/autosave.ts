/**
 * Saves a text a little after the last key, one save at a time.
 * `flush` saves at once what is missing. A text that could not be saved waits for the next `input` or `flush`.
 */
export function autosave(save: (text: string) => Promise<void>, ms = 500) {
  let waiting: string | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let line = Promise.resolve();

  function flush(): Promise<void> {
    clearTimeout(timer);
    return (line = line.then(async () => {
      if (waiting === undefined) return;
      const text = waiting;
      waiting = undefined;
      try {
        await save(text);
      } catch {
        waiting ??= text; // the person may have typed more since
      }
    }));
  }

  function input(text: string) {
    waiting = text;
    clearTimeout(timer);
    timer = setTimeout(flush, ms);
  }

  return { input, flush };
}
