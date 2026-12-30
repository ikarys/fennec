/** The address a login page sent the browser back to, until the server is told of it. */
let back: string | null = null;

/** Takes a login that ends from the address of the page, and leaves nothing of it there. */
export function takeLogin(): void {
  const asked = new URLSearchParams(window.location.search);
  if (!asked.has("state") || !(asked.has("code") || asked.has("error"))) return;
  back = window.location.href;
  window.history.replaceState(null, "", window.location.pathname);
}

/** Whether a login waits to be ended. */
export const isBack = (): boolean => back !== null;

/** Gives the address of the login that ends, once: it serves only once. */
export function spendLogin(): string | null {
  const address = back;
  back = null;
  return address;
}

/** Leaves for a login page. It sends the browser back here. */
export const leaveFor = (page: string): void => window.location.assign(page);
