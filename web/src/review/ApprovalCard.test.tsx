import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { getDiff } from "../api/client";
import type { Decision } from "../api/client";
import type { Accepted, Approval, TreeNode } from "../api/types";
import { ApprovalCard } from "./ApprovalCard";
import type { ApprovalCardProps } from "./ApprovalCard";
import { useDraft } from "./useDraft";

vi.mock("../api/client", () => ({ getDiff: vi.fn() }));

const file = (path: string): TreeNode => ({
  name: path.split("/").at(-1) ?? path,
  path,
  kind: "modified",
  added: 1,
  removed: 0,
  seen: null,
  lost: false,
  files: 1,
  folded: true,
  children: [],
});
const approval: Approval = {
  place: { folder: "~/shop", git: { branch: "main", refusal: "" } },
  tree: [file("a.py"), file("b.py")],
  count: 2,
  open: true,
  asks: true,
  brief: false,
  later: false,
  behind: "",
  lost: [],
  loss: "",
  unproved: false,
  analysis: "The discount and its tests.",
  message: "feat(cart): add a discount",
  auto_commit: false,
};
const done: Accepted = { applied: ["a.py"], conflicts: [], commit: "abc", commit_error: "", said: "Committed on main." };
const onAccept = vi.fn<(decision: Decision) => Promise<Accepted | undefined>>();
const onDiscard = vi.fn<() => void>();
const onRefresh = vi.fn<() => Promise<void>>();
const onAutoCommit = vi.fn<(on: boolean) => Promise<void>>();
/** The card with what the page keeps for it. */
function Kept(props: Omit<ApprovalCardProps, "draft">) {
  return <ApprovalCard {...props} draft={useDraft(true, props.approval.lost)} />;
}
const card = (changes: Partial<Approval> = {}) => (
  <Kept
    id="c_0a"
    approval={{ ...approval, ...changes }}
    version={1}
    onAccept={onAccept}
    onDiscard={onDiscard}
    onRefresh={onRefresh}
    onPropose={async () => undefined}
    onAutoCommit={onAutoCommit}
  />
);

test("a deletion nothing could give back is left out until it is ticked", async () => {
  const data = { ...file("data.json"), kind: "deleted", lost: true } as const;
  const changes = { tree: [file("a.py"), data], lost: ["data.json"], loss: "data.json would be deleted." };
  const { rerender } = render(card(changes));
  expect(screen.getByRole("alert").textContent).toBe("data.json would be deleted.");
  const tick = () => screen.getByRole<HTMLInputElement>("checkbox", { name: "data.json" });
  expect(tick().checked).toBe(false);
  fireEvent.click(tick());
  // Read again, the same list does not take it out a second time.
  rerender(card({ ...changes, lost: ["data.json"] }));
  expect(tick().checked).toBe(true);
});

const button = (name: RegExp) => screen.getByRole<HTMLButtonElement>("button", { name });
const message = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Commit message" });

beforeEach(() => {
  onAccept.mockResolvedValue(done);
  onAutoCommit.mockResolvedValue();
});

test("commits without asking are offered only when the backend offers them", () => {
  const { rerender } = render(card());
  expect(screen.getByRole("checkbox", { name: "Auto-approve commits" })).toBeTruthy();
  rerender(card({ auto_commit: null }));
  expect(screen.queryByRole("checkbox", { name: "Auto-approve commits" })).toBeNull();
});

test("files the user changed meanwhile can be brought up to date", async () => {
  onRefresh.mockResolvedValue();
  const { rerender } = render(card());
  expect(screen.queryByRole("button", { name: /Bring up to date/ })).toBeNull();
  rerender(card({ behind: "2 of these files changed in your folder meanwhile." }));
  expect(screen.getByRole("status").textContent).toContain("2 of these files changed");
  await act(async () => fireEvent.click(button(/Bring up to date/)));
  expect(onRefresh).toHaveBeenCalledOnce();
  rerender(card({ behind: "2 of these files changed in your folder meanwhile.", open: false }));
  expect(button(/Bring up to date/).disabled).toBe(true);
});

test("the next files can be told to go by themselves, when these ones could", async () => {
  const onAlways = vi.fn<() => Promise<void>>().mockResolvedValue();
  const { rerender } = render(card());
  expect(screen.queryByRole("button", { name: /Always/ })).toBeNull();
  rerender(
    <Kept id="c_0a" approval={approval} version={1} onAccept={onAccept} onAlways={onAlways} onDiscard={onDiscard} onRefresh={onRefresh} onPropose={async () => undefined} onAutoCommit={onAutoCommit} />,
  );
  await act(async () => fireEvent.click(button(/Always, in this session/)));
  expect(onAlways).toHaveBeenCalled();
});

test("only the selected files are committed, with the message as the user left it", async () => {
  render(card());
  expect(screen.getByText("2 selected of 2")).toBeTruthy();
  fireEvent.click(screen.getByRole("checkbox", { name: "b.py" }));
  fireEvent.change(message(), { target: { value: "feat: mine" } });
  await act(async () => fireEvent.click(button(/Confirm & commit/)));
  expect(onAccept).toHaveBeenCalledWith({ paths: ["a.py"], commit: { message: "feat: mine", branch: "main" } });
  expect(screen.getByRole("status").textContent).toBe("Committed on main.");
});

test("a refused commit says why and keeps the message for the next try", async () => {
  onAccept.mockResolvedValue({ ...done, applied: [], commit: null, commit_error: "lint failed", said: "Git refused the commit.\nlint failed" });
  const { rerender } = render(card());
  await act(async () => fireEvent.click(button(/Confirm & commit/)));
  expect(screen.getByRole("alert").textContent).toContain("lint failed");
  // The proposal is dropped when a check changed the files.
  rerender(card({ message: "" }));
  expect(message().value).toBe("feat(cart): add a discount");
  expect(button(/Confirm & commit/).disabled).toBe(false);
});

test("files can be put in place without a commit", async () => {
  render(card());
  await act(async () => fireEvent.click(button(/Put in my folder/)));
  expect(onAccept).toHaveBeenCalledWith({ paths: ["a.py", "b.py"] });
});

test("a message written by the user is not replaced by a new proposal", () => {
  const { rerender } = render(card({ message: "" }));
  expect(button(/Confirm & commit/).disabled).toBe(true);
  rerender(card({ message: "feat: proposed" }));
  expect(message().value).toBe("feat: proposed");
  fireEvent.change(message(), { target: { value: "feat: mine" } });
  rerender(card({ message: "feat: again" }));
  expect(message().value).toBe("feat: mine");
});

test("without a repository, or when it takes no commit, files are only accepted", () => {
  const { rerender } = render(card({ place: { folder: "~/shop", git: null } }));
  expect(button(/^Put in my folder$/)).toBeTruthy();
  expect(screen.queryByRole("textbox")).toBeNull();
  rerender(card({ place: { folder: "~/shop", git: { branch: "main", refusal: "a merge is not finished" } } }));
  expect(screen.getByText(/a merge is not finished/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /commit/ })).toBeNull();
});

test("nothing can be decided while the agent works, nor without a file", () => {
  const { rerender } = render(card({ open: false }));
  expect(button(/Confirm & commit/).disabled && button(/Discard/).disabled).toBe(true);
  rerender(card());
  fireEvent.click(screen.getByRole("checkbox", { name: "a.py" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "b.py" }));
  expect(button(/Confirm & commit/).disabled && button(/Put in my/).disabled).toBe(true);
});

test("before the end of a work there is only something to look at", () => {
  render(card({ open: false, later: true }));
  expect(screen.getByText("Changes so far")).toBeTruthy();
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(screen.queryByRole("button", { name: /ommit|Discard/ })).toBeNull();
  expect(screen.getByRole("checkbox", { name: "Auto-approve commits" })).toBeTruthy();
});

test("an unproved work says so on its buttons", () => {
  render(card({ unproved: true }));
  expect(button(/Confirm & commit anyway/).className).toContain("button--plain");
});

test("the user can have the next commits made by themselves", () => {
  render(card());
  fireEvent.click(screen.getByRole("checkbox", { name: "Auto-approve commits" }));
  expect(onAutoCommit).toHaveBeenCalledWith(true);
});

test("a file opens on what changed in it", async () => {
  vi.mocked(getDiff).mockResolvedValue({ diff: "--- a/a.py\n+++ b/a.py\n@@ -1 +1 @@\n-old\n+new\n", since: [] });
  const { container } = render(card());
  await act(async () => fireEvent.click(button(/^a.py$/)));
  expect(getDiff).toHaveBeenCalledWith("c_0a", "a.py", undefined);
  expect([...container.querySelectorAll(".diff__line")].map((line) => line.textContent)).toEqual([
    "@@ -1 +1 @@", "-old", "+new",
  ]);
});

test("what is said of the lines goes together, and no more once sent", async () => {
  vi.mocked(getDiff).mockResolvedValue({ diff: "@@ -1 +1,2 @@\n one\n+two", since: [] });
  const send = vi.fn<NonNullable<ApprovalCardProps["onRemarks"]>>().mockResolvedValue(true);
  const props = { id: "c_0a", version: 1, onAccept, onDiscard, onRefresh, onPropose: async () => undefined, onAutoCommit, onRemarks: send };
  const tree = [{ ...file("a.py"), folded: false }];
  await act(async () => void render(<Kept {...props} approval={{ ...approval, tree }} />));
  const press = (name: RegExp) => act(async () => fireEvent.click(button(name)));
  expect(screen.queryByRole("button", { name: /^Send/ })).toBeNull();
  await press(/^Comment on line 2/);
  fireEvent.change(screen.getByRole("textbox", { name: "Comment" }), { target: { value: "Why?" } });
  await press(/^Add/);
  await press(/Send 1 comment/);
  expect(send).toHaveBeenCalledWith([{ path: "a.py", line: 2, gone: false, code: "two", text: "Why?" }]);
  expect(screen.queryByRole("button", { name: /^Send/ })).toBeNull();
});
