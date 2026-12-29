import "./Icon.css";

const PATHS = {
  file: "M6 3h8l4 4v14H6zM14 3v4h4",
  chevron: "M9 6l6 6-6 6",
  check: "M5 12.5l4.5 4.5L19 7.5",
  commit: "M12 8a4 4 0 1 0 0 8 4 4 0 1 0 0-8M3 12h5M16 12h5",
  question: "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M9.5 9.5a2.5 2.5 0 1 1 3.6 2.2c-.7.4-1.1.9-1.1 1.8M12 16.8v.1",
  send: "M5 12h14M13 6l6 6-6 6",
  reload: "M20 12a8 8 0 1 1-2.4-5.7L20 8.6M20 4v4.6h-4.6",
  full: "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5",
  close: "M6 6l12 12M18 6L6 18",
  dot: "M12 7a5 5 0 1 0 0 10 5 5 0 1 0 0-10",
  ring: "M12 5a7 7 0 1 0 0 14 7 7 0 1 0 0-14",
  minus: "M6 12h12",
} as const;

/** A drawing of the set. */
export type IconName = keyof typeof PATHS;

/** Props for {@link Icon}. */
export interface IconProps {
  name: IconName;
  /** What it says, when no text beside it does. */
  label?: string;
}

/** A small line drawing, the size and colour of the text around it. */
export function Icon({ name, label }: IconProps) {
  return (
    <svg className={`icon icon--${name}`} viewBox="0 0 24 24" role={label ? "img" : undefined} aria-label={label} aria-hidden={!label}>
      <path d={PATHS[name]} />
    </svg>
  );
}
