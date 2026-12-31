import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// What jsdom does not do: windows, scrolling, CSS names, the size of the screen and of what is on it.
HTMLDialogElement.prototype.showModal = function open(): void {
  this.setAttribute("open", "");
};
HTMLDialogElement.prototype.close = function close(): void {
  this.removeAttribute("open");
};
HTMLElement.prototype.showPopover = function show(): void {
  this.style.display = "block";
};
Element.prototype.scrollTo = vi.fn<() => void>();
Element.prototype.scrollIntoView = vi.fn<() => void>();
globalThis.CSS ??= { escape: (text: string) => text } as typeof CSS;
globalThis.ResizeObserver ??= class {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
};
window.matchMedia = (media) => ({ matches: true, media }) as MediaQueryList;

afterEach(() => {
  cleanup();
  localStorage.clear();
  window.location.hash = "";
});
