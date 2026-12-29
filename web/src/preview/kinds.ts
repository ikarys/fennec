import type { Page } from "../api/types";
import type { IconName } from "../ui/Icon";

/** How each kind of thing the agent makes is drawn and called. */
export const KINDS: Record<Page["kind"], { icon: IconName; label: string }> = {
  app: { icon: "app", label: "Servers" },
  page: { icon: "page", label: "Pages" },
  picture: { icon: "picture", label: "Pictures" },
  text: { icon: "file", label: "Documents" },
};

/** Its name for the user. */
export const nameOf = (page: Page): string => (page.kind === "app" ? "The app" : page.path);
