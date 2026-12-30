import type { Pick } from "../api/types";

/** Props for {@link Choice}. */
export interface ChoiceProps {
  label: string;
  picks: Pick[];
  onPick: (value: string) => Promise<unknown>;
}

/** One of several. */
export function Choice({ label, picks, onPick }: ChoiceProps) {
  return (
    <select aria-label={label} title={label} value={picks.find((pick) => pick.on)?.value} onChange={(event) => void onPick(event.target.value)}>
      {picks.map(({ value, label: name, off_limits: closed }) => (
        <option key={value} value={value} disabled={closed}>
          {name}
        </option>
      ))}
    </select>
  );
}
