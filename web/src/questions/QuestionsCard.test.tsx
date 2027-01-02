import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Question } from "../api/types";
import { FilesContext } from "../ui/Markdown";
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
  render(
    <FilesContext value={{ url: "http://0a.localhost/", version: 7, show: () => undefined, pictures: true }}>
      <QuestionsCard questions={questions} onSubmit={onSubmit} />
    </FilesContext>,
  );
  return onSubmit;
};
const submit = () => screen.getByRole<HTMLButtonElement>("button", { name: /Submit/ });

test("a question shows its picture, its reasons and the advised answer first", () => {
  ask([plate]);
  expect(screen.getByRole("img").getAttribute("src")).toBe("http://0a.localhost/.fennec/plates.png?v=7");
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

test("the advised answers are picked for the questions that are left, and sent by the user", async () => {
  const onSubmit = ask([plate, { ...plate, q: "Which frame?" }, open]);
  fireEvent.click(screen.getAllByRole("radio", { name: /Ember/ })[0] as Element);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: /Pick the advised/ })));
  expect(screen.queryByRole("button", { name: /Pick the advised/ })).toBeNull();
  expect(document.activeElement).toBe(screen.getAllByRole("radio")[0]);
  expect(submit().disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: "Which name?" }), { target: { value: "Fennec" } });
  expect(onSubmit).not.toHaveBeenCalled();
  fireEvent.click(submit());
  expect(onSubmit).toHaveBeenCalledWith(["Ember", "Dark red", "Fennec"]);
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

const sketch: Question = {
  tag: "",
  q: "Which sketch?",
  why: "",
  options: [
    { label: "Red plate", why: "", picture: ".fennec/red.png" },
    { label: "Ember plate", why: "", picture: ".fennec/ember.png" },
  ],
  picture: "",
};

test("options with pictures show a sketch each, and clicking one picks it", () => {
  const onSubmit = ask([sketch]);
  const images = [...document.querySelectorAll("img.option__sketch")];
  expect(images).toHaveLength(2);
  expect(images[0]?.getAttribute("src")).toBe("http://0a.localhost/.fennec/red.png?v=7");
  expect(images[1]?.getAttribute("src")).toBe("http://0a.localhost/.fennec/ember.png?v=7");
  fireEvent.click(images[1] as Element);
  expect(submit().disabled).toBe(false);
  fireEvent.click(submit());
  expect(onSubmit).toHaveBeenCalledWith(["Ember plate"]);
});

test("a sketch that cannot be read says so, and its answer can still be picked", () => {
  const onSubmit = ask([sketch]);
  fireEvent.error(document.querySelector("img.option__sketch") as Element);
  expect(screen.queryByRole("button", { name: "Enlarge Red plate" })).toBeNull();
  fireEvent.click(screen.getByText("This picture cannot be shown"));
  fireEvent.click(submit());
  expect(onSubmit).toHaveBeenCalledWith(["Red plate"]);
});

test("Enlarge opens the sketch and does not pick the answer", () => {
  ask([sketch]);
  fireEvent.click(screen.getByRole("button", { name: "Enlarge Red plate" }));
  expect(screen.getByRole("dialog")).toBeTruthy();
  expect(submit().disabled).toBe(true);
});
