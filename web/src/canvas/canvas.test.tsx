import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { FlowEdit } from "../api/factory-types";
import { makeFlow, makeStep } from "../testing-items";
import { CanvasEditor } from "./CanvasEditor";
import { draw } from "./draw";
import { LiveCanvas } from "./LiveCanvas";

const start = (flow = makeFlow(), error = "") => {
  const onEdit = vi.fn(async (edit: FlowEdit) => (edit.do === "add" ? "s3" : ""));
  const page = render(<CanvasEditor flow={flow} error={error} onEdit={onEdit} />);
  const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));
  const pick = (selector: string) => act(async () => void fireEvent.click(page.container.querySelector(selector) as Element));
  return { onEdit, press, pick, page };
};
const [STEP, LINK, REFUSAL] = ['.react-flow__node[data-id="s2"]', '.react-flow__edge[data-id="s1>s2"]', '.react-flow__edge[data-id="s2<s1"]'];

test("who is pressed goes at the end, after the step or into the link that is selected", async () => {
  const { onEdit, press, pick } = start();
  await press("Add Sam");
  await pick(STEP);
  await press("Add Sam");
  await pick(LINK);
  await press("Add Ada");
  await press("Tidy up");
  expect(onEdit.mock.calls.map(([edit]) => edit)).toEqual([
    { do: "add", who: "a1", spot: { at: "last" } },
    { do: "add", who: "a1", spot: { at: "after", id: "s2" } },
    { do: "add", who: "a2", spot: { at: "link", from: "s1", to: "s2" } },
    { do: "tidy" },
  ]);
});

test("a step is changed under the canvas, and only offers what the server allows", async () => {
  const { onEdit, press, pick } = start();
  await pick(STEP);
  const refused = screen.getByLabelText<HTMLSelectElement>("If refused");
  expect([...refused.options].map((one) => one.text)).toEqual(["It never refuses", "Back to Sam: Writes it"]);
  expect(refused.value).toBe("s1");
  await act(async () => void fireEvent.change(refused, { target: { value: "" } }));
  await act(async () => void fireEvent.change(screen.getByLabelText("Who"), { target: { value: "a1" } }));
  const does = screen.getByLabelText("What it does");
  fireEvent.change(does, { target: { value: "Tries to break it" } });
  await act(async () => void fireEvent.blur(does));
  await press("Remove step");
  expect(onEdit.mock.calls.map(([edit]) => edit)).toEqual([
    { do: "refuse", from: "s2", to: "" },
    { do: "set", id: "s2", who: "a1", does: "Tests it" },
    { do: "set", id: "s2", who: "a2", does: "Tries to break it" },
    { do: "remove", steps: ["s2"], links: [] },
  ]);
});

test("a link says what it carries, and can be removed", async () => {
  const { onEdit, press, pick } = start();
  await pick(REFUSAL);
  expect(screen.getByText("What Ada refuses goes back to Sam")).toBeTruthy();
  await press("Remove link");
  expect(onEdit).toHaveBeenCalledWith({ do: "remove", steps: [], links: [{ from: "s2", to: "s1", back: true }] });
});

test("a teammate who is dropped goes where they are let go, anything else is ignored", async () => {
  const { onEdit, page } = start();
  const pane = page.container.querySelector(".react-flow") as Element;
  const drop = (target: Element, said: string) =>
    act(async () => void fireEvent.drop(target, { clientX: 77, clientY: 47, dataTransfer: { getData: () => said } }));
  await drop(pane, "some text");
  expect(onEdit).not.toHaveBeenCalled();
  await drop(page.container.querySelector(LINK) as Element, "a1");
  await drop(pane, "a1");
  expect(onEdit.mock.calls.map(([edit]) => edit.do === "add" && edit.spot.at)).toEqual(["link", "free"]);
});

test("a work shows who is done, who works, and what was sent back", () => {
  const { canvas } = makeFlow();
  const [first, last, sam, ada] = canvas.steps;
  const steps = [first, last, { ...sam, mark: "done" }, { ...ada, mark: "now" }] as typeof canvas.steps;
  render(<LiveCanvas canvas={{ part: "part", steps, links: canvas.links.map((link) => ({ ...link, taken: link.back ? 2 : 0 })) }} />);
  expect(screen.getByRole("img", { name: "Done" })).toBeTruthy();
  expect(screen.getByRole("img", { name: "Working" })).toBeTruthy();
  expect(screen.getByText("Sent back 2×")).toBeTruthy();
});

test("what is done for each part stands in a frame that says it, with how many are done", () => {
  const { canvas } = makeFlow();
  const steps = canvas.steps.map((step) => (step.face ? { ...step, each: true, count: "4/6" } : step));
  render(<LiveCanvas canvas={{ ...canvas, steps, part: "picture" }} />);
  expect(screen.getByText("For each picture")).toBeTruthy();
  expect(screen.getAllByText("4/6")).toHaveLength(2);
  const [frame] = draw({ ...canvas, steps }).nodes;
  // Around both steps, behind them, and out of the way of the hand.
  expect(frame).toMatchObject({ id: "loop", position: { x: 149, y: -14 }, width: 396, zIndex: -1, selectable: false });
  expect(draw(canvas).nodes.some((node) => node.type === "loop")).toBe(false);
});

test("what a part is, what to settle and what is done for each one are set there, and a refusal is said there", async () => {
  const { onEdit, pick } = start(makeFlow({ part: "picture", settle: "The style" }), "It would stand between two steps");
  expect(screen.getByRole("alert").textContent).toBe("It would stand between two steps");
  const write = async (name: string, value: string) => {
    fireEvent.change(screen.getByLabelText(name), { target: { value } });
    await act(async () => void fireEvent.blur(screen.getByLabelText(name)));
  };
  await write("What one part is", "chapter");
  await write("What to settle before the plan", "The tone");
  await pick(STEP);
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /For each/ })));
  expect(onEdit.mock.calls.map(([edit]) => edit)).toEqual([
    { do: "frame", part: "chapter", settle: "The style" },
    { do: "frame", part: "picture", settle: "The tone" },
    { do: "each", id: "s2", each: true },
  ]);
});

test("two refusals never share a line, and one that goes down passes above", () => {
  const face = { id: "a", name: "A", role: "", face: "fox", hue: 0 };
  const step = (id: string, x: number, y = 0) => makeStep(id, { x, y, face });
  const back = (from: string, to: string) => ({ from, to, back: true, taken: 0 });
  const steps = [step("a", 0), step("b", 200), step("c", 400), step("low", 200, 300)];
  const { nodes, edges } = draw({ part: "part", steps, links: [back("c", "a"), back("b", "a"), back("a", "low")] });
  const heights = edges.map((edge) => edge.data?.spot[1]);
  expect(heights).toEqual([131, 114, -20]);
  expect(nodes.map((node) => node.type === "step" && node.data.up)).toEqual([true, false, false, false]);
});
