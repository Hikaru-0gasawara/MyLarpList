/** One tab stop for a group of marks (a chart, a row of covers), and the arrows between them. The marks carry `data-i`, their place in reading order. */
export type Move = (key: string, from: number, count: number) => number | null;

/** The place after a key, or null when the key does nothing. A step of 0 turns that axis off. */
export const byStep =
  (across: number, down: number): Move =>
  (key, i, n) => {
    const to = {
      ArrowLeft: across ? i - across : undefined,
      ArrowRight: across ? i + across : undefined,
      ArrowUp: down ? i - down : undefined,
      ArrowDown: down ? i + down : undefined,
      Home: 0,
      End: n - 1,
    }[key as "Home"];
    return to === undefined || to < 0 || to >= n || to === i ? null : to;
  };

type Options = { move: Move; set: (i: number) => void };

/** Svelte action for the box that holds the marks. `set` keeps the one mark with `tabindex=0`. */
export function rove(node: HTMLElement, options: Options) {
  let o = options;
  const marks = () => [...node.querySelectorAll<HTMLElement>("[data-i]")];
  const place = (target: EventTarget | null) => marks().indexOf((target as HTMLElement | null)?.closest<HTMLElement>("[data-i]") as HTMLElement);
  const keydown = (e: KeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return; // Alt+Left goes back, and the others belong to the program
    const list = marks();
    const from = place(e.target);
    const to = from < 0 ? null : o.move(e.key, from, list.length);
    if (to === null) return;
    e.preventDefault();
    o.set(to);
    list[to].focus();
  };
  const focusin = (e: FocusEvent) => {
    const i = place(e.target);
    if (i >= 0) o.set(i);
  };
  node.addEventListener("keydown", keydown);
  node.addEventListener("focusin", focusin);
  return {
    update: (next: Options) => (o = next),
    destroy() {
      node.removeEventListener("keydown", keydown);
      node.removeEventListener("focusin", focusin);
    },
  };
}
