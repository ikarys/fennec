import { useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { close, openBeside, turnTo } from "../app/useAddress";
import type { Conversation } from "../app/useConversation";
import type { SideOf } from "../app/useFennec";
import { ShellPane } from "../session/ShellPane";
import type { Shell } from "../session/useShell";
import { Cut, rememberedCut } from "./Cut";
import { useLanding } from "./useLanding";
import "./Panes.css";

/** Props for {@link Panes}. */
export interface PanesProps {
  sides: SideOf[];
  shell: Shell;
  /** Draws one side. `onClose` gives its room to the other one: there is none when it is alone. */
  draw: (talk: Conversation, onClose?: () => void) => ReactNode;
}

/**
 * One session, or two side by side. The keys act on the side the user is in, which a click changes. What stands beside a
 * session takes the room of the other side, and gives it back.
 */
export function Panes({ sides, shell, draw }: PanesProps) {
  const [share, setShare] = useState(rememberedCut);
  const two = sides.length === 2;
  const { landing, zone } = useLanding(two ? share : 50, openBeside);
  const at = sides.findIndex(({ on }) => on);
  const front = sides[at]?.talk;
  const id = front?.id ?? null;
  const beside = front !== undefined && id !== null && shell.isFor(id, front.item);
  const name = ["panes", two && "panes--two", beside && "panes--beside"].filter(Boolean).join(" ");
  return (
    <div className={name} data-on={at} style={{ "--cut": `${share}%` } as CSSProperties} {...zone}>
      {two && (
        <nav className="panes__turns" aria-label="Sides">
          {sides.map(({ place, talk, on }) => (
            <button key={place} type="button" aria-current={on || undefined} onClick={() => turnTo(talk.id ?? "")}>
              {talk.id === null ? "New request" : talk.item?.title || "Untitled"}
            </button>
          ))}
        </nav>
      )}
      {sides.map(({ place, talk, on }, side) => {
        const turn = (): void => turnTo(talk.id ?? "");
        return (
          <section
            key={place}
            className="app__work"
            data-side={side}
            data-off={on ? undefined : ""}
            hidden={beside && !on}
            // Not when the button goes down: what is pressed would move from under the pointer.
            onClickCapture={turn}
            onKeyUpCapture={turn}
          >
            {draw(talk, two ? () => close(talk.id ?? "") : undefined)}
          </section>
        );
      })}
      {beside && <ShellPane id={id} talk={front} shell={shell} />}
      {two && <Cut share={share} onShare={setShare} />}
      {landing !== null && <div className="panes__land" data-side={landing} />}
    </div>
  );
}
