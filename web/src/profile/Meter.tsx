import "./profile.css";

/** Props for Meter. */
export interface MeterProps {
  /** Short name shown beside the value. */
  label: string;
  /** Current reading, already formatted. */
  value: string;
  /** History, oldest first, drawn as a sparkline. */
  values: number[];
  /** Upper end of the sparkline scale. */
  max: number;
}

/** Maps readings to sparkline points in a 100 by 20 box, clamped to max. */
export function points(values: number[], max: number): string {
  if (values.length === 0) {
    return "";
  }
  const scale = max > 0 ? max : 1;
  return values
    .map((reading, index) => {
      const x = values.length === 1 ? 0 : (index / (values.length - 1)) * 100;
      const clamped = Math.min(Math.max(reading, 0), scale);
      const y = 20 - (clamped / scale) * 20;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** A labelled reading with a sparkline of its history. */
export function Meter({ label, value, values, max }: MeterProps) {
  return (
    <div className="meter">
      <div className="meter-head">
        <span className="meter-label">{label}</span>
        <span className="meter-value">{value}</span>
      </div>
      {values.length >= 2 && (
        <svg
          className="meter-spark"
          viewBox="0 0 100 20"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <polyline
            points={points(values, max)}
            fill="none"
            stroke="var(--amber)"
            strokeWidth={1.5}
            vectorEffect="non-scaling-stroke"
          />
        </svg>
      )}
    </div>
  );
}
