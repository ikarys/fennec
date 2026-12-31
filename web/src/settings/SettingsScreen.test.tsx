import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { keptLooks, wear } from "./looks";
import { SettingsScreen } from "./SettingsScreen";

const { style, dataset } = document.documentElement;

beforeEach(() => {
  wear(keptLooks());
  // A computer whose only font of its own is Consolas.
  HTMLCanvasElement.prototype.getContext = function pen() {
    return {
      font: "",
      measureText() {
        return { width: (this as { font: string }).font.includes("Consolas") ? 1 : (this as { font: string }).font.includes("serif") ? 2 : 3 };
      },
    };
  } as never;
});

const show = () => render(<SettingsScreen pictures onPictures={vi.fn<() => void>()} onChange={vi.fn<() => void>()} onOpen={vi.fn<() => void>()} onRemoved={vi.fn<() => void>()} />);
const type = (label: string, text: string): void => {
  const field = screen.getByRole("combobox", { name: label });
  fireEvent.change(field, { target: { value: text } });
  fireEvent.blur(field);
};

test("the theme, day or night and the size dress the page at once, and at the next visit", () => {
  show();
  expect(style.colorScheme).toBe("dark");
  fireEvent.change(screen.getByRole("combobox", { name: "Day or night" }), { target: { value: "light dark" } });
  expect(dataset.look).toBe("role");
  fireEvent.change(screen.getByRole("combobox", { name: "Theme" }), { target: { value: "desert" } });
  expect(dataset.look).toBe("desert");
  fireEvent.change(screen.getByRole("combobox", { name: "Size" }), { target: { value: "1.25" } });
  expect(style.colorScheme).toBe("light dark");
  expect(style.getPropertyValue("--zoom")).toBe("1.25");
  expect(keptLooks()).toMatchObject({ look: "desert", theme: "light dark", size: 1.25, text: "" });
});

test("a font is used, one that is missing is said, and an empty one is the usual one", async () => {
  show();
  type("Font of the code", "Consolas");
  expect(style.getPropertyValue("--code-font")).toBe('"Consolas"');
  expect(screen.queryByText(/Not found/)).toBeNull();
  type("Font of the code", "Consolsa");
  expect(await screen.findByText(/Not found/)).toBeTruthy();
  type("Font of the code", " ");
  expect(style.getPropertyValue("--code-font")).toBe("");
});

test("what was kept and cannot be read is forgotten", () => {
  localStorage.setItem("looks", "{");
  expect(keptLooks().theme).toBe("dark");
});
