import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import type { ModelStatus } from "../api/types";
import { Tokens } from "./Tokens";

const said = (model: Partial<ModelStatus> | null): string | null => {
  const status = model && { model: "m", served: [], context: null, tight: null, reachable: true, ...model };
  return render(<Tokens usage={{ input: 90_000, output: 500, context: 48_000 }} model={status} />).container.textContent;
};

test("the share of a memory nobody tells is not made up", () => {
  expect(said({ context: 100_000, tight: 80_000 })).toBe("ctx 48% · 90k in · 500 out");
  expect(said({})).toBe("ctx 48k · 90k in · 500 out");
  expect(said(null)).toBe("ctx 48k · 90k in · 500 out");
});
