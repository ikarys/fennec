import type { Page, Screen } from "../api/types";
import type { IconName } from "../ui/Icon";

/** How each kind of thing the agent makes is drawn and called. */
export const KINDS: Record<Page["kind"], { icon: IconName; label: string }> = {
  app: { icon: "app", label: "Servers" },
  board: { icon: "columns", label: "Mock-ups" },
  page: { icon: "page", label: "Pages" },
  picture: { icon: "picture", label: "Pictures" },
  text: { icon: "file", label: "Documents" },
};

/** Its name for the user. */
export const nameOf = (page: Page): string => page.board?.name ?? (page.kind === "app" ? "The app" : page.path);

/** Whether this path shows it: its own, or the one of a screen of a mock-up. */
export const shows = (page: Page, path: string): boolean => page.path === path || screenOf(page, path) !== undefined;

/** The screen of a mock-up that has this path. */
export const screenOf = (page: Page | undefined, path: string): Screen | undefined => page?.board?.screens.find((screen) => screen.path === path);
