/** Runs with the element at first and at each change of its size. The tests have no layout, and no ResizeObserver: so not `bind:clientWidth`. */
export const sized = (run: (el: HTMLElement) => void) => (el: HTMLElement) => {
  if (typeof ResizeObserver === "undefined") return;
  const see = new ResizeObserver(() => run(el));
  see.observe(el);
  return () => see.disconnect();
};
