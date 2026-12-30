import { expect, test } from "vitest";
import { isBack, spendLogin, takeLogin } from "./login";

const at = (address: string): void => window.history.replaceState(null, "", address);

test("a login that ends is taken once, and leaves nothing in the address", () => {
  at("/?code=a&state=b");
  takeLogin();
  expect(window.location.search).toBe("");
  expect(isBack()).toBe(true);
  expect(spendLogin()).toMatch(/\?code=a&state=b$/);
  expect(isBack()).toBe(false);
  expect(spendLogin()).toBeNull();
});

test("any other address is left alone", () => {
  at("/?code=a#c_1");
  takeLogin();
  expect(isBack()).toBe(false);
  expect(window.location.href).toMatch(/\?code=a#c_1$/);
  at("/");
});
