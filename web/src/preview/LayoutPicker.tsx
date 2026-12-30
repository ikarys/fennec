import { Icon } from "../ui/Icon";
import { LAYOUTS } from "./layouts";
import type { Layout } from "./layouts";
import "./LayoutPicker.css";

/** Props for {@link LayoutPicker}. */
export interface LayoutPickerProps {
  layout: Layout;
  onPick: (layout: Layout) => void;
}

/** As a list, or as icons of two sizes. */
export function LayoutPicker({ layout, onPick }: LayoutPickerProps) {
  return (
    <div className="layouts" role="group" aria-label="Show the files as">
      {(Object.keys(LAYOUTS) as Layout[]).map((one) => (
        <button key={one} type="button" aria-pressed={one === layout} title={LAYOUTS[one].label} aria-label={LAYOUTS[one].label} onClick={() => onPick(one)}>
          <Icon name={LAYOUTS[one].icon} />
        </button>
      ))}
    </div>
  );
}
