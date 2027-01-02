import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { getInsight } from "../api/client";
import type { Insight } from "../api/types";
import { InsightScreen } from "./InsightScreen";

vi.mock("../api/client", () => ({ getInsight: vi.fn() }));

const pick = (value: string, label: string, on = false) => ({ value, label, on, off_limits: false });
const row = (key: string, name: string) => ({ key, name, with: key, time: "4 min", read: "2.0k", cached: "90%", written: "200" });
const insight: Insight = {
  periods: [pick("7", "7 days"), pick("30", "30 days", true)],
  projects: [pick("", "All projects", true), pick("/h/shop", "shop")],
  charts: [
    {
      name: "Time",
      icon: "clock",
      total: "4 min",
      scale: "Highest 3 min",
      parts: [{ kind: "sessions", name: "Sessions", amount: "4 min", width: 100 }],
      bars: [{ label: "1 Jan", title: "1 Jan: 3 min (Sessions 3 min)", cut: false, parts: [{ kind: "sessions", height: 100 }] }],
    },
  ],
  tables: [
    { name: "Project", opens: true, rows: [row("/h/shop", "shop")] },
    { name: "Model", opens: false, rows: [row("Fennec:glimmer", "glimmer")] },
  ],
  empty: "",
};

test("a bar says what it holds, and a project or a period is looked at alone", async () => {
  vi.mocked(getInsight).mockResolvedValue(insight);
  await act(async () => void render(<InsightScreen />));
  expect(getInsight).toHaveBeenLastCalledWith({});
  expect(screen.getByText("Highest 3 min")).toBeTruthy();
  fireEvent.pointerEnter(screen.getByLabelText("1 Jan: 3 min (Sessions 3 min)"));
  expect(screen.getByText("1 Jan: 3 min (Sessions 3 min)")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "glimmer" })).toBeNull();

  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "shop" })));
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "7 days" })));
  expect(getInsight).toHaveBeenLastCalledWith({ project: "/h/shop", period: "7" });
});

test("a refusal is told, and what was there stays", async () => {
  vi.mocked(getInsight).mockResolvedValueOnce(insight).mockRejectedValue(new Error("no link"));
  await act(async () => void render(<InsightScreen />));
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "7 days" })));
  expect(screen.getByRole("alert").textContent).toBe("no link");
  expect(screen.getByText("Highest 3 min")).toBeTruthy();
});
