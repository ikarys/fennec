import type { SpentTable } from "../api/types";
import "./SpentRows.css";

/** Props for {@link SpentRows}. */
export interface SpentRowsProps {
  table: SpentTable;
  /** Looks at one of them alone. */
  onOpen: (key: string) => void;
}

/** What was spent by each project, or by each model. */
export function SpentRows({ table: { name, opens, rows }, onOpen }: SpentRowsProps) {
  return (
    <table className="took">
      <thead>
        <tr>
          <th scope="col">{name}</th>
          <th scope="col">Agent time</th>
          <th scope="col">Read</th>
          <th scope="col">From cache</th>
          <th scope="col">Written</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.key}>
            <td title={row.with}>
              {opens ? (
                <button type="button" onClick={() => onOpen(row.key)}>
                  {row.name}
                </button>
              ) : (
                row.name
              )}
              <small>{row.with}</small>
            </td>
            <td>{row.time}</td>
            <td>{row.read}</td>
            <td>{row.cached}</td>
            <td>{row.written}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
