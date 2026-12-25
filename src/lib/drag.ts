/** Svelte action: the mouse drags a box that scrolls sideways, and a quick release lets it go on a little. A finger scrolls it by itself. */
export function drag(node: HTMLElement) {
  let from: { x: number; left: number } | null = null; // where the press began, while the button is down
  let last = { x: 0, at: 0, speed: 0 }; // px for each ms
  let dragged = false;

  const down = (e: PointerEvent) => {
    dragged = false;
    from = e.pointerType === "mouse" && e.button === 0 && node.scrollWidth > node.clientWidth ? { x: e.clientX, left: node.scrollLeft } : null;
    last = { x: e.clientX, at: e.timeStamp, speed: 0 };
  };
  const move = (e: PointerEvent) => {
    if (!from) return;
    if (!(e.buttons & 1)) return up(e); // let go where it was not heard
    const by = e.clientX - from.x;
    if (!dragged) {
      if (Math.abs(by) < 6) return; // a hand that shakes still clicks
      dragged = true;
      node.setPointerCapture(e.pointerId);
      node.style.cursor = "grabbing";
    }
    last = { x: e.clientX, at: e.timeStamp, speed: (e.clientX - last.x) / Math.max(1, e.timeStamp - last.at) };
    node.scrollLeft = from.left - by;
  };
  const up = (e: PointerEvent) => {
    if (!from) return;
    from = null;
    node.style.cursor = "";
    const flick = dragged && e.type === "pointerup" && e.timeStamp - last.at < 60 && Math.abs(last.speed) > 0.3;
    if (flick && !matchMedia("(prefers-reduced-motion: reduce)").matches) node.scrollBy({ left: -last.speed * 220, behavior: "smooth" });
  };
  // What a drag ends over was not clicked. A key clicks too, with no detail.
  const click = (e: MouseEvent) => {
    if (!dragged || !e.detail) return;
    e.preventDefault();
    e.stopPropagation();
  };
  const still = (e: Event) => e.preventDefault(); // a cover is a picture, which the browser would carry away

  const off = new AbortController();
  const { signal } = off;
  node.addEventListener("pointerdown", down, { signal });
  node.addEventListener("pointermove", move, { signal });
  window.addEventListener("pointerup", up, { signal }); // also outside the row, before it was a drag
  node.addEventListener("pointercancel", up, { signal });
  node.addEventListener("dragstart", still, { signal });
  node.addEventListener("click", click, { signal, capture: true });
  return { destroy: () => off.abort() };
}
