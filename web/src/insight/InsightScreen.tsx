import { useEffect, useState } from "react";
import { getInsight } from "../api/client";
import type { Insight, InsightLook } from "../api/types";
import { Choice } from "../ui/Choice";
import { SpentChart } from "./SpentChart";
import { SpentRows } from "./SpentRows";
import "./InsightScreen.css";

/** What all the projects took: by day, by project and by model. */
export function InsightScreen() {
  const [look, setLook] = useState<InsightLook>({});
  const [insight, setInsight] = useState<Insight | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let here = true;
    getInsight(look).then(
      (next) => {
        if (!here) return;
        setInsight(next);
        setError("");
      },
      (why: Error) => here && setError(why.message),
    );
    return () => {
      here = false;
    };
  }, [look]);
  const only = (project: string): void => setLook({ ...look, project });
  return (
    <main className="insight">
      <header className="insight__head">
        <h2>
          Insight <small>time and tokens</small>
        </h2>
        {insight !== null && (
          <>
            <Choice label="Project" picks={insight.projects} onPick={async (project) => only(project)} />
            <div role="group" aria-label="Period">
              {insight.periods.map(({ value, label, on }) => (
                <button key={value} type="button" aria-pressed={on} onClick={() => setLook({ ...look, period: value })}>
                  {label}
                </button>
              ))}
            </div>
          </>
        )}
      </header>
      {error !== "" && <p role="alert">{error}</p>}
      {insight !== null && (
        <>
          {insight.empty !== "" && <p>{insight.empty}</p>}
          {insight.charts.map((chart) => (
            <SpentChart key={chart.name} {...chart} />
          ))}
          {insight.tables.map((table) => (
            <SpentRows key={table.name} table={table} onOpen={only} />
          ))}
        </>
      )}
    </main>
  );
}
