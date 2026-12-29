import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Question } from "../api/types";
import { QuestionsCard } from "./QuestionsCard";

const plate: Question = {
  tag: "Plate",
  q: "Which plate?",
  why: "The text is lost in the lava",
  options: [
    { label: "Dark red", why: "The easiest to read" },
    { label: "Ember", why: "" },
  ],
  picture: ".fennec/plates.png",
};
const open: Question = { tag: "", q: "Which name?", why: "", options: [], picture: "" };
const ask = (questions: Question[]) => {
  const onSubmit = vi.fn<(answers: string[]) => Promise<void>>().mockResolvedValue();
  render(<QuestionsCard questions={questions} filesUrl="http://0a.localhost/" onSubmit={onSubmit} />);
  return onSubmit;
};
const submit = () => screen.getByRole<HTMLButtonElement>("button", { name: /Submit/ });

test("a question shows its picture, its reasons and the advised answer first", () => {
  ask([plate]);
  expect(screen.getByRole("img").getAttribute("src")).toBe("http://0a.localhost/.fennec/plates.png");
  expect(screen.getByText("The easiest to read")).toBeTruthy();
  expect(screen.getAllByRole("radio")).toHaveLength(3);
  expect(screen.getByText("(advised)").parentElement?.textContent).toContain("Dark red");
});

test("every question needs an answer before they are sent, in their order", () => {
  const onSubmit = ask([plate, open]);
  fireEvent.click(screen.getByRole("radio", { name: /Ember/ }));
  expect(submit().disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Which name?" }), { target: { value: " Fennec " } });
  fireEvent.click(submit());
  expect(onSubmit).toHaveBeenCalledWith(["Ember", "Fennec"]);
});

test("another answer is written in one's own words", () => {
  const onSubmit = ask([plate]);
  fireEvent.click(screen.getByRole("radio", { name: /Dark red/ }));
  fireEvent.click(screen.getByRole("radio", { name: /Other/ }));
  expect(submit().disabled).toBe(true);
  const own = screen.getByRole("textbox", { name: "Your own answer" });
  fireEvent.change(own, { target: { value: "Both" } });
  fireEvent.submit(own);
  expect(onSubmit).toHaveBeenCalledWith(["Both"]);
});
