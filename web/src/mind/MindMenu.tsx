import { useRef, useState } from "react";
import type { Brain, MindChange, Pick } from "../api/types";
import { Icon } from "../ui/Icon";
import { Menu } from "../ui/Menu";
import "./MindMenu.css";

/** Props for {@link MindMenu}. */
export interface MindMenuProps {
  brain: Brain;
  onChange: (change: MindChange) => Promise<unknown>;
}

/** What answers, in one button: pressed, it offers the agents, then the models of the chosen one, then its efforts. */
export function MindMenu({ brain, onChange }: MindMenuProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const { told, agents, models, efforts } = brain;
  return (
    <>
      <button ref={button} type="button" className="mindmenu" aria-haspopup="dialog" aria-label={`Answers with ${told}`} title={`Answers with ${told}`} onClick={() => setOpen(true)}>
        <span>{told}</span>
        <Icon name="chevron" />
      </button>
      {open && button.current !== null && (
        <Menu label="What answers" from={button.current} start onClose={() => setOpen(false)}>
          {agents.length > 0 && <Row name="Works with" picks={agents} onPick={(model) => onChange({ model })} />}
          <h4>Model</h4>
          {models.map((pick) => (
            <button
              key={pick.value}
              type="button"
              aria-current={pick.on || undefined}
              disabled={pick.off_limits}
              onClick={() => {
                setOpen(false);
                void onChange({ model: pick.value });
              }}
            >
              {pick.label}
            </button>
          ))}
          {efforts.length > 0 && <Row name="Effort: how long it thinks" picks={efforts} onPick={(effort) => onChange({ effort })} />}
        </Menu>
      )}
    </>
  );
}

/** A few short choices side by side. The menu stays: there may be more to choose. */
function Row({ name, picks, onPick }: { name: string; picks: Pick[]; onPick: (value: string) => Promise<unknown> }) {
  return (
    <>
      <h4>{name}</h4>
      <div className="mindmenu__row" role="group" aria-label={name}>
        {picks.map(({ value, label, on, off_limits: closed }) => (
          <button key={value} type="button" aria-pressed={on} disabled={closed} onClick={() => void onPick(value)}>
            {label}
          </button>
        ))}
      </div>
    </>
  );
}
