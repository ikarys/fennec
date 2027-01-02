import type { Looks } from "./looks";
import { hasFont, useLooks } from "./looks";
import { Choice } from "../ui/Choice";
import { Field } from "../ui/Field";
import { Setting } from "./Setting";

const LOOKS: [Looks["look"], string][] = [
  ["role", "By role"],
  ["ember", "Ember"],
  ["desert", "Desert"],
  ["plain", "Plain"],
];

const ABOUT: Record<Looks["look"], string> = {
  role: "Orange is you, blue is the agent. Each tab and each kind of step has its colour.",
  ember: "Orange for what is on, what is yours and what can be pressed.",
  desert: "A dusk on the left, tinted grounds, and each project lends its colour to its sessions.",
  plain: "Greys, and orange for what is yours and what is open.",
};

const THEMES: [Looks["theme"], string][] = [
  ["dark", "Night"],
  ["light", "Day"],
  ["light dark", "Same as the computer"],
];

const SIZES: [number, string][] = [
  [0.9, "Small"],
  [1, "Usual"],
  [1.1, "Large"],
  [1.25, "Larger"],
];

/** Fonts that are often there. Any other name can be typed. */
const TEXT_FONTS = ["system-ui", "Segoe UI", "Helvetica Neue", "Verdana", "Georgia"];
const CODE_FONTS = ["Cascadia Code", "Consolas", "JetBrains Mono", "Fira Code", "Menlo"];

/** Something to see the font of code on: the letters that look alike. */
const SAMPLE = 'fn main() {\n    println!("{}", 0xO1l != 10); // => |>\n}';

const picks = <Value extends string | number>(all: [Value, string][], now: Value) =>
  all.map(([value, label]) => ({ value: String(value), label, on: value === now, off_limits: false }));

/** What is said under a font: nothing while it is one that can be used. */
const missing = (font: string): string | undefined =>
  font === "" || font === "system-ui" || hasFont(font) ? undefined : "Not found on this computer: the usual one is used.";

/** Props for {@link LooksSection}. */
export interface LooksSectionProps {
  /** Pictures are shown in the conversation. */
  pictures: boolean;
  onPictures: () => void;
}

/** How Fennec looks on this browser. */
export function LooksSection({ pictures, onPictures }: LooksSectionProps) {
  const [looks, change] = useLooks();
  return (
    <section aria-label="Looks">
      <p>Kept on this browser only.</p>
      <Setting label="Theme" note={ABOUT[looks.look]}>
        <Choice label="Theme" picks={picks(LOOKS, looks.look)} onPick={async (look) => change({ look: look as Looks["look"] })} />
      </Setting>
      <Setting label="Day or night">
        <Choice label="Day or night" picks={picks(THEMES, looks.theme)} onPick={async (theme) => change({ theme: theme as Looks["theme"] })} />
      </Setting>
      <Setting label="Size">
        <Choice label="Size" picks={picks(SIZES, looks.size)} onPick={async (size) => change({ size: Number(size) })} />
      </Setting>
      <Setting label="Font of the text" note={missing(looks.text) ?? "Any font of this computer. Empty for the usual one."}>
        <Field label="Font of the text" value={looks.text} placeholder="Figtree" among={TEXT_FONTS} onSave={async (text) => change({ text: text.trim() })} />
      </Setting>
      <Setting label="Font of the code" note={missing(looks.code)}>
        <Field label="Font of the code" value={looks.code} placeholder="Geist Mono" among={CODE_FONTS} onSave={async (code) => change({ code: code.trim() })} />
        <pre>{SAMPLE}</pre>
      </Setting>
      <Setting label="Pictures" note="Otherwise each one is a link that opens it in Preview.">
        <label>
          <input type="checkbox" checked={pictures} onChange={onPictures} />
          Show pictures in the conversation
        </label>
      </Setting>
    </section>
  );
}
