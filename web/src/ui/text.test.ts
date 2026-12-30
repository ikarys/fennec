import { expect, test, vi } from "vitest";
import { age, ago, kilo, plural, took, spent } from "./text";

test("counts agree with their word", () => {
  expect([plural(1, "file"), plural(0, "file"), plural(2, "process")]).toEqual(["1 file", "0 files", "2 processes"]);
});

test("times are said in short words", () => {
  vi.useFakeTimers({ now: 1_000_000_000 });
  const now = 1_000_000;
  expect([ago(0), ago(now - 5), ago(now - 120), ago(now - 7200), ago(now - 86_400)]).toEqual([
    "", "just now", "2 min ago", "2 h ago", "1 day ago",
  ]);
  expect([age(now), age(now - 120), age(now - 7200), age(now - 172_800)]).toEqual(["now", "2m", "2h", "2d"]);
  vi.useRealTimers();
});

test("durations round to what matters", () => {
  expect([took(0, 5), took(1, 2), took(1, 121), took(1, 3661), took(1, 3601), took(1, 7199)]).toEqual([
    "", "1 second", "2 minutes", "1 hour 1 minute", "1 hour", "1 hour 59 minutes",
  ]);
});

test("tokens are short", () => {
  expect([kilo(999), kilo(1234), kilo(45_600), kilo(2_340_000)]).toEqual(["999", "1.2k", "46k", "2.3M"]);
});

test("how long something has been running is short", () => {
  const now = Date.now() / 1000;
  expect([spent(now - 12), spent(now - 184), spent(now + 3)]).toEqual(["12 s", "3 min 4 s", "0 s"]);
});
