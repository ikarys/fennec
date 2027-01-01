import { fireEvent, render, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { RunContext } from "./CodeBlock";
import { FilesContext, Markdown } from "./Markdown";

const show = vi.fn<(path: string) => void>();
const view = (text: string, pictures = true) =>
  render(
    <FilesContext value={{ url: "http://0a.localhost:4780/", version: 0, show, pictures }}>
      <Markdown text={text} />
    </FilesContext>,
  );

test("a page of the conversation is shown beside it, the web opens in a new tab", () => {
  view("[it](/work/site/a%20b.html), [web](https://example.org) and [code](src/main.rs)");
  fireEvent.click(screen.getByRole("button", { name: "it" }));
  expect(show).toHaveBeenCalledWith("site/a b.html");
  expect(screen.getByRole("link", { name: "web" }).getAttribute("target")).toBe("_blank");
  expect(screen.queryByRole("link", { name: "code" })).toBeNull();
});

test("a mock-up is shown from the name of its folder, no other folder is", () => {
  view("[the screens](/work/.fennec/mockups/shop/) and [the code](src/)");
  fireEvent.click(screen.getByRole("button", { name: "the screens" }));
  expect(show).toHaveBeenLastCalledWith(".fennec/mockups/shop");
  expect(screen.queryByRole("button", { name: "the code" })).toBeNull();
});

test("a picture of the conversation is framed with its caption", () => {
  view("![Two plates](.fennec/plates.png)");
  expect(screen.getByRole("img").getAttribute("src")).toBe("http://0a.localhost:4780/.fennec/plates.png");
  fireEvent.error(screen.getByRole("img"));
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.getByText("Two plates")).toBeTruthy();
  expect(screen.getByText(/cannot be shown/)).toBeTruthy();
});

test("a picture can be a link that shows it beside the conversation", () => {
  view("![Two plates](.fennec/two%20plates.png)", false);
  expect(screen.queryByRole("img")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Two plates" }));
  expect(show).toHaveBeenCalledWith(".fennec/two plates.png");
});

test("a picture of the web is never loaded, and a script address leads nowhere", () => {
  const { container } = view("![pixel](https://evil.example/?q=secret) [run](javascript:alert(1)) <img src=x>");
  expect(container.querySelector("img")).toBeNull();
  expect(container.innerHTML).not.toContain("javascript:");
});

test("a picture is enlarged in the page, and its link still opens a tab", () => {
  view("![Two plates](plates.png)");
  const link = screen.getByRole("link");
  expect(fireEvent.click(link, { ctrlKey: true })).toBe(true);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(fireEvent.click(link)).toBe(false);
  const large = within(screen.getByRole("dialog", { name: "Two plates" }));
  fireEvent.click(large.getByRole("img"));
  expect(large.getByRole("button", { name: "Fit to the window" })).toBeTruthy();
  fireEvent.click(large.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a block of commands is run whole, and only where there is a terminal", () => {
  const text = "```sh\nls\npwd\n```\n```\nnot a command\n```\n`ls`";
  view(text);
  expect(screen.queryByRole("button")).toBeNull();
  const run = vi.fn<(text: string) => Promise<unknown>>().mockResolvedValue(true);
  render(<RunContext value={run}><Markdown text={text} /></RunContext>);
  fireEvent.click(screen.getByRole("button", { name: "Run in the terminal" }));
  expect(run).toHaveBeenCalledWith("ls\npwd\n");
});
