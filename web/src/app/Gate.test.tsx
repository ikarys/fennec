import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { getBrain } from "../api/client";
import { key, takeKey } from "../api/key";
import { Gate } from "./Gate";

/** A server that only knows one key. */
const serve = (good: string): void => {
  vi.stubGlobal("fetch", async (_: string, options: RequestInit) => {
    const known = new Headers(options.headers).get("x-fennec-key") === good;
    return Response.json(known ? {} : { error: "Paste the key of `~/key`" }, { status: known ? 200 : 401 });
  });
};

test("the key of the address is kept, and leaves the address", () => {
  window.location.hash = "#key=abc123";
  takeKey();
  expect(key()).toBe("abc123");
  expect(window.location.hash).toBe("");
  window.location.hash = "#c_0a1b2c3d";
  takeKey();
  expect(key()).toBe("abc123");
  expect(window.location.hash).toBe("#c_0a1b2c3d");
});

test("a refused browser is asked for the key, until it is the good one", async () => {
  serve("good");
  render(<Gate>the page</Gate>);
  expect(screen.getByText("the page")).toBeDefined();
  await expect(getBrain()).rejects.toThrow("Paste the key of");
  const give = async (given: string): Promise<void> => {
    const field = await screen.findByRole("textbox", { name: "Key" });
    fireEvent.change(field, { target: { value: given } });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Open" })));
  };
  await give("bad");
  expect((await screen.findByRole("alert")).textContent).toBe("Paste the key of ~/key");
  await give(" good ");
  expect(await screen.findByText("the page")).toBeDefined();
});
