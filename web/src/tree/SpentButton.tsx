import { useRef, useState } from "react";
import type { Spent } from "../api/types";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import "./SpentButton.css";

/** Opens what a project took: time and tokens, each with its parts. */
export function SpentButton({ project, spent }: { project: string; spent: Spent }) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const label = `Time and tokens of ${project}`;
  return (
    <>
      <button
        ref={button}
        type="button"
        className="act spent__open"
        title="Time and tokens"
        aria-label={label}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Icon name="info" />
      </button>
      {open && button.current !== null && (
        <Menu label={label} from={button.current} start onClose={() => setOpen(false)}>
          <div className="spent">
            {spent.counts.map(({ name, icon, total, parts }) => (
              <section key={name}>
                <h4>
                  <Icon name={icon} />
                  {name}
                  <b>{total}</b>
                </h4>
                <div className="spent__bar" aria-hidden>
                  {parts.map(({ kind, width }) => (
                    <i key={kind} data-kind={kind} style={{ flexGrow: width }} />
                  ))}
                </div>
                <dl>
                  {parts.map((part) => (
                    <div key={part.kind}>
                      <dt data-kind={part.kind}>{part.name}</dt>
                      <dd>{part.amount}</dd>
                    </div>
                  ))}
                </dl>
              </section>
            ))}
            <p>{spent.foot}</p>
          </div>
        </Menu>
      )}
    </>
  );
}
