import { expect, test } from "vitest";

const SHEETS = import.meta.glob<string>("../**/*.css", { query: "?raw", import: "default", eager: true });

/** Keys and counts, notes, the page, what is read at length, titles. */
const SIZES = ["11px", "12.5px", "13.5px", "14.5px", "16px"];

test("the page has five sizes of text", () => {
  const sheets = Object.entries(SHEETS);
  expect(sheets.length).toBeGreaterThan(50);
  const others = sheets.flatMap(([sheet, text]) =>
    [...text.matchAll(/font(?:-size)?:[^;]*?\s([\d.]+px)/g)].filter(([, size = ""]) => !SIZES.includes(size)).map(([said]) => `${sheet}: ${said}`),
  );
  expect(others).toEqual([]);
});
