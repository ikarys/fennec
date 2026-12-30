import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Handed } from "../api/types";
import { HandedFiles } from "./HandedFiles";

/** A picture handed with a message. */
const picture: Handed = {
  path: "photo.png",
  name: "photo.png",
  kind: "picture",
};

/** A file that is not a picture. */
const file: Handed = {
  path: "notes.txt",
  name: "notes.txt",
  kind: "file",
};

/** Address of the files of the conversation. */
const url = "/files/";

test("a picture shows as a thumbnail and opens large on click", () => {
  const { container } = render(<HandedFiles files={[picture]} url={url} />);
  const img = container.querySelector("img");
  expect(img).toBeTruthy();
  expect(img?.getAttribute("src")).toBe(url + picture.path);
  fireEvent.click(
    screen.getByRole("button", { name: `Enlarge ${picture.name}` }),
  );
  expect(screen.getByRole("dialog")).toBeTruthy();
});

test("another file shows its name and no img", () => {
  const { container } = render(<HandedFiles files={[file]} url={url} />);
  expect(screen.getByText(file.name)).toBeTruthy();
  expect(container.querySelector("img")).toBeNull();
});

test("a picture that cannot be read shows its name", () => {
  const { container } = render(<HandedFiles files={[picture]} url={url} />);
  const img = container.querySelector("img");
  expect(img).toBeTruthy();
  if (img) {
    fireEvent.error(img);
  }
  expect(screen.getByText(picture.name)).toBeTruthy();
  expect(container.querySelector("img")).toBeNull();
});

test("remove calls onRemove with the path", () => {
  const onRemove = vi.fn();
  render(<HandedFiles files={[file]} url={url} onRemove={onRemove} />);
  fireEvent.click(screen.getByRole("button", { name: `Remove ${file.name}` }));
  expect(onRemove).toHaveBeenCalledWith(file.path);
});

test("no remove button without onRemove", () => {
  render(<HandedFiles files={[file]} url={url} />);
  expect(
    screen.queryByRole("button", { name: `Remove ${file.name}` }),
  ).toBeNull();
});

test("nothing for no file", () => {
  const { container } = render(<HandedFiles files={[]} url={url} />);
  expect(container.firstChild).toBeNull();
});
