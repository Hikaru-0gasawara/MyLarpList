/** jsdom has no modal dialogs. These open and close, and give the focus back as a browser does. */
export function modals() {
  const from = new WeakMap<HTMLDialogElement, Element | null>();
  HTMLDialogElement.prototype.showModal = function () {
    from.set(this, document.activeElement);
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    (from.get(this) as HTMLElement | null)?.focus();
    this.dispatchEvent(new Event("close"));
  };
}
