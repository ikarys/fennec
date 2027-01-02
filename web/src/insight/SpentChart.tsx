import { useState } from "react";
import type { Chart } from "../api/types";
import { Icon } from "../ui/Icon";
import { SpentParts } from "./SpentParts";
import "./SpentChart.css";

/** A count, and a bar for each day or month. The one under the pointer says what it holds. */
export function SpentChart({ name, icon, total, parts, scale, bars }: Chart) {
  const [seen, see] = useState<string | null>(null);
  return (
    <section className="chart" aria-label={name}>
      <header>
        <h3>
          <Icon name={icon} />
          {name}
          <b>{total}</b>
        </h3>
        <SpentParts parts={parts} />
      </header>
      <p className="chart__seen" aria-hidden>
        {seen ?? scale}
      </p>
      <ol className="chart__bars" onPointerLeave={() => see(null)}>
        {bars.map(({ label, title, cut, parts }) => (
          <li key={title} aria-label={title} onPointerEnter={() => see(title)}>
            <div className={cut ? "is-cut" : undefined}>
              {parts.map(({ kind, height }) => (
                <i key={kind} className="kind" data-kind={kind} style={{ height: `${height}%` }} />
              ))}
            </div>
            <span aria-hidden>{label}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
