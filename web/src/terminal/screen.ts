import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { terminalAddress } from "../api/client";

/** A terminal that is shown in the page. */
export interface Screen {
  /** Takes the keys. */
  focus: () => void;
  /** Leaves it: its shell goes on. */
  leave: () => void;
}

/** Shows the terminal of a session in a box, and links them. `onEnd` hears the end of its shell. */
export function showTerminal(box: HTMLElement, session: string, onEnd: () => void): Screen {
  // Read from the box: only the browser knows which side of light-dark() holds.
  const { backgroundColor: background, color: foreground, fontFamily } = getComputedStyle(box);
  const terminal = new Terminal({ fontFamily, fontSize: 12.5, scrollback: 5_000, minimumContrastRatio: 4.5, theme: { background, foreground, cursor: foreground } });
  const fit = new FitAddon();
  terminal.loadAddon(fit);
  terminal.open(box);
  // As in any page: Ctrl+C copies what is selected, else it is for the program; Ctrl+V pastes.
  terminal.attachCustomKeyEventHandler((event) => {
    const key = event.ctrlKey && !event.altKey && !event.shiftKey ? event.key : "";
    return !(key === "v" || (key === "c" && terminal.hasSelection()));
  });

  const socket = new WebSocket(terminalAddress(session));
  socket.binaryType = "arraybuffer";
  const send = (what: string | Uint8Array<ArrayBuffer>): void => {
    if (socket.readyState === WebSocket.OPEN) socket.send(what);
  };
  const size = (): void => send(JSON.stringify({ cols: terminal.cols, rows: terminal.rows }));
  /** What it showed before is there: a terminal answers some of what is written in it, and that was answered then. */
  let caughtUp = false;
  let left = false;
  const type = new TextEncoder();
  terminal.onData((keys) => caughtUp && send(type.encode(keys)));
  terminal.onResize(size);
  socket.onopen = size;
  socket.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => terminal.write(new Uint8Array(data), () => (caughtUp = true));
  socket.onclose = ({ wasClean }) => {
    if (left) return;
    if (wasClean) onEnd();
    else terminal.write("\r\n[Fennec does not answer. Close the terminal and open it again.]");
  };
  const watch = new ResizeObserver(() => fit.fit());
  watch.observe(box);
  return {
    focus: () => terminal.focus(),
    leave: () => {
      left = true;
      watch.disconnect();
      socket.close();
      terminal.dispose();
    },
  };
}
