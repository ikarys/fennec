import { open } from "./useAddress";

/** Mark in the title of the tab while the user looks elsewhere. */
const MARK = "(!) ";

/** Calls a user who left: in the title of the tab, and by the browser when they allowed it. */
export function call(id: string, { title, body }: { title: string; body: string }): void {
  if (!document.hasFocus()) {
    const before = document.title;
    document.title = MARK + title;
    window.addEventListener("focus", () => (document.title = before), { once: true });
  }
  if ("Notification" in window && Notification.permission === "granted") {
    const notice = new Notification(title, { body });
    notice.onclick = () => {
      window.focus();
      open(id);
      notice.close();
    };
  }
}
