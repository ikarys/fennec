import { expect, test } from "vitest";
import { spendLogin, takeLogin } from "./login";

const at = (address: string): void => window.history.replaceState(null, "", address);

test("a login that ends is taken once, and leaves only where it goes on in the address", () => {
  at("/?code=a&state=b");
  takeLogin();
  expect([window.location.search, window.location.hash]).toEqual(["", "#settings/mcp"]);
  expect(spendLogin()).toMatch(/\?code=a&state=b$/);
  expect(spendLogin()).toBeNull();
});

test("any other address is left alone", () => {
  at("/?code=a#c_1");
  takeLogin();
  expect(spendLogin()).toBeNull();
  expect(window.location.href).toMatch(/\?code=a#c_1$/);
  at("/");
});
