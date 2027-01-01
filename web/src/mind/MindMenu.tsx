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

/** What answers, in one button. Pressed, it offers the providers, the models of the chosen one, and the efforts of that model. */
export function MindMenu({ brain, onChange }: MindMenuProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const { told, agents, models, efforts } = brain;
  const model = (value: string) => onChange({ model: value });
  return (
    <>
      <button ref={button} type="button" className="mindmenu" aria-haspopup="dialog" aria-label={`Answers with ${told}`} title={`Answers with ${told}`} onClick={() => setOpen(true)}>
        <span>{told}</span>
        <Icon name="chevron" />
      </button>
      {open && button.current !== null && (
        <Menu label="What answers" from={button.current} start onClose={() => setOpen(false)}>
          <div className="mindmenu__parts">
            <Part name="Provider" picks={agents} onPick={model} />
            <Part name="Model" picks={models} onPick={model} />
            <Part name="Effort" about="How long it thinks" picks={efforts} onPick={(effort) => onChange({ effort })} />
          </div>
        </Menu>
      )}
    </>
  );
}

/** One thing to choose. The menu stays: what is picked here changes what the next part offers. */
function Part({ name, about, picks, onPick }: { name: string; about?: string; picks: Pick[]; onPick: (value: string) => Promise<unknown> }) {
  if (picks.length === 0) return null;
  return (
    <section className="mindmenu__part" role="group" aria-label={name}>
      <h4 title={about}>{name}</h4>
      <div>
        {picks.map(({ value, label, on, off_limits: closed }) => (
          <button key={value} type="button" aria-pressed={on} disabled={closed} title={label} onClick={() => void onPick(value)}>
            <span>{label}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
