/** The one tooltip of the page. A mark shows it on hover and on focus, and hides it when the pointer or the focus leaves. */
export const tip = $state({ text: "", x: 0, y: 0 });

export function tipOf(text: string) {
  const show = (e: Event) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    Object.assign(tip, { text, x: r.left + r.width / 2, y: r.top });
  };
  const hide = () => (tip.text = "");
  return { onmouseenter: show, onfocus: show, onmouseleave: hide, onblur: hide };
}
