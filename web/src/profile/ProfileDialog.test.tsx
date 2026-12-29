import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { getProfile } from "../api/client";
import type { Profile, Sample, Timing } from "../api/types";
import { Meter, points } from "./Meter";
import { ProfileDialog } from "./ProfileDialog";

vi.mock("../api/client", () => ({ getProfile: vi.fn() }));

function makeSample(overrides: Partial<Sample> = {}): Sample {
  return {
    at: 0,
    fennec: { cpu_percent: 42, memory_mb: 512, processes: 1 },
    engine: { cpu_percent: 55, memory_mb: 1536, processes: 3 },
    memory_used_mb: 2048,
    memory_total_mb: 8192,
    gpus: [{ name: "Apple M1", percent: 33, memory_mb: 512, memory_total_mb: 1024 }],
    ...overrides,
  };
}

function makeProfile(samples: Sample[], timings: Timing[] = []): Profile {
  return { samples, timings };
}

const timings: Timing[] = [
  { name: "Run agent", count: 3, total_ms: 1200, mean_ms: 400, max_ms: 900 },
];

test("points maps values into a 100 by 20 box", () => {
  expect(points([0, 50, 100], 100)).toBe("0.0,20.0 50.0,10.0 100.0,0.0");
});

test("points clamps values to max", () => {
  expect(points([150, -10], 100)).toBe("0.0,0.0 100.0,20.0");
});

test("points returns an empty string for no values", () => {
  expect(points([], 100)).toBe("");
});

test("Meter shows label and value and draws a sparkline", () => {
  const { container } = render(
    <Meter label="CPU" value="42%" values={[0, 50, 100]} max={100} />,
  );
  expect(screen.getByText("CPU")).toBeTruthy();
  expect(screen.getByText("42%")).toBeTruthy();
  const line = container.querySelector("polyline");
  expect(line?.getAttribute("points")).toBe("0.0,20.0 50.0,10.0 100.0,0.0");
  expect(container.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
});

test("Meter draws no line under two values", () => {
  const { container } = render(<Meter label="CPU" value="42%" values={[42]} max={100} />);
  expect(container.querySelector("polyline")).toBeNull();
});

test("ProfileDialog shows the last sample", async () => {
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile).mockResolvedValue(
    makeProfile([
      makeSample({ fennec: { cpu_percent: 10, memory_mb: 128, processes: 1 } }),
      makeSample(),
    ]),
  );
  render(<ProfileDialog onClose={() => {}} />);
  expect(await screen.findByText("42%")).toBeTruthy();
  expect(screen.getByText("Fennec")).toBeTruthy();
  expect(screen.getByText("55%")).toBeTruthy();
  expect(screen.getByText("1.5 GB")).toBeTruthy();
  expect(screen.getByText("3 processes")).toBeTruthy();
  expect(screen.getByText("Agent and its programs")).toBeTruthy();
  expect(screen.getByText("Machine memory")).toBeTruthy();
  expect(screen.getByText("2.0 GB of 8.0 GB")).toBeTruthy();
  expect(screen.getByText("Apple M1")).toBeTruthy();
  expect(screen.getByText("33% · 512 MB of 1.0 GB")).toBeTruthy();
  expect(screen.getByText("100% is one core")).toBeTruthy();
  expect(screen.queryByText("10%")).toBeNull();
});

test("ProfileDialog shows timings", async () => {
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile).mockResolvedValue(makeProfile([makeSample()], timings));
  render(<ProfileDialog onClose={() => {}} />);
  expect(await screen.findByText("Time spent")).toBeTruthy();
  expect(screen.getByText("Run agent")).toBeTruthy();
  expect(screen.getByText("3 times")).toBeTruthy();
  expect(screen.getByText("400 ms")).toBeTruthy();
  expect(screen.getByText("900 ms")).toBeTruthy();
  expect(screen.getByText("1.2 s")).toBeTruthy();
  expect(screen.getByText("Name")).toBeTruthy();
  expect(screen.getByText("Times")).toBeTruthy();
  expect(screen.getByText("Mean")).toBeTruthy();
  expect(screen.getByText("Longest")).toBeTruthy();
  expect(screen.getByText("Total")).toBeTruthy();
});

test("ProfileDialog shows reading while samples are empty", async () => {
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile).mockResolvedValue(makeProfile([]));
  render(<ProfileDialog onClose={() => {}} />);
  expect(await screen.findByText("Reading the figures…")).toBeTruthy();
});

test("ProfileDialog shows an error and tries again", async () => {
  vi.useFakeTimers();
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile)
    .mockRejectedValueOnce(new Error("boom"))
    .mockResolvedValueOnce(makeProfile([makeSample()]));
  const { unmount } = render(<ProfileDialog onClose={() => {}} />);
  await act(() => vi.advanceTimersByTimeAsync(0));
  expect(screen.getByText("The figures cannot be read")).toBeTruthy();
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(screen.getByText("42%")).toBeTruthy();
  expect(screen.queryByText("The figures cannot be read")).toBeNull();
  unmount();
  vi.useRealTimers();
});

test("ProfileDialog reads again every two seconds", async () => {
  vi.useFakeTimers();
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile)
    .mockResolvedValueOnce(makeProfile([makeSample()]))
    .mockResolvedValueOnce(
      makeProfile([makeSample({ fennec: { cpu_percent: 77, memory_mb: 512, processes: 1 } })]),
    );
  const { unmount } = render(<ProfileDialog onClose={() => {}} />);
  await act(() => vi.advanceTimersByTimeAsync(0));
  expect(screen.getByText("42%")).toBeTruthy();
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(screen.getByText("77%")).toBeTruthy();
  expect(vi.mocked(getProfile)).toHaveBeenCalledTimes(2);
  unmount();
  vi.useRealTimers();
});

test("ProfileDialog ignores answers after unmount", async () => {
  vi.mocked(getProfile).mockReset();
  let resolveProfile: (profile: Profile) => void = () => {};
  vi.mocked(getProfile).mockImplementation(
    () =>
      new Promise<Profile>((resolve) => {
        resolveProfile = resolve;
      }),
  );
  const { unmount } = render(<ProfileDialog onClose={() => {}} />);
  unmount();
  resolveProfile(makeProfile([makeSample()]));
  await Promise.resolve();
  expect(vi.mocked(getProfile)).toHaveBeenCalledTimes(1);
});

test("ProfileDialog closes", async () => {
  vi.mocked(getProfile).mockReset();
  vi.mocked(getProfile).mockResolvedValue(makeProfile([makeSample()]));
  const onClose = vi.fn();
  render(<ProfileDialog onClose={onClose} />);
  expect(await screen.findByText("42%")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(onClose).toHaveBeenCalledTimes(1);
});
