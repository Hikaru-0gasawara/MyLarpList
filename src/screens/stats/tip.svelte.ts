/** The one tooltip of the page. A mark shows it on hover and on focus, and hides it when the pointer or the focus leaves. */
export const tip = $state({ text: "", x: 0, y: 0 });

export function tipOf(text: string) {
  let here = false;
  const show = (e: Event) => {
    const mark = e.currentTarget as HTMLElement;
    here = true;
    const place = () => {
      if (!here || !mark.isConnected) return;
      const r = mark.getBoundingClientRect();
      Object.assign(tip, { text, x: r.left + r.width / 2, y: r.top });
    };
    // In a window that is still opening the mark has not come to its place yet.
    const opening = mark.closest("dialog")?.getAnimations() ?? [];
    if (opening.length) void Promise.allSettled(opening.map((a) => a.finished)).then(place);
    else place();
  };
  const hide = () => {
    here = false;
    tip.text = "";
  };
  return { onmouseenter: show, onfocus: show, onmouseleave: hide, onblur: hide };
}
