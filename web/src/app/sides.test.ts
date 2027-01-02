import { expect, test } from "vitest";
import { EMPTY, put, putBeside, readSides, seat, without, writeSides } from "./sides";

test("an address holds one conversation or two, and says which one the user is in", () => {
  for (const at of ["", "c_1", "c_1+c_2", "c_1+*c_2", "+*c_2", "c_1+"]) expect(writeSides(readSides(at))).toBe(at);
  expect(readSides("c_1+*c_2")).toEqual({ ids: ["c_1", "c_2"], on: 1 });
  // Anyone can write an address.
  expect(readSides("c_1+*c_1")).toEqual({ ids: ["c_1"], on: 0 });
  expect(readSides("c_1+c_2+c_3")).toEqual({ ids: ["c_1", "c_2"], on: 0 });
  expect(readSides("+")).toEqual({ ids: [""], on: 0 });
});

test("a conversation takes a side, and is never at both", () => {
  const two = readSides("c_1+*c_2");
  expect(writeSides(put(two, "c_3"))).toBe("c_1+*c_3");
  expect(writeSides(put(two, "c_1"))).toBe("c_1+c_2");
  expect(writeSides(putBeside(readSides("c_1"), "c_2"))).toBe("c_1+*c_2");
  expect(writeSides(putBeside(readSides("c_1"), "c_2", 0))).toBe("c_2+c_1");
  expect(writeSides(putBeside(readSides("c_1"), "c_1", 1))).toBe("c_1");
  expect(writeSides(putBeside(two, "c_3"))).toBe("c_3+c_2");
  expect(writeSides(putBeside(two, "c_3", 1))).toBe("c_1+*c_3");
});

test("what goes leaves its room, and the user where they are", () => {
  const two = readSides("c_1+*c_2");
  expect(writeSides(without(two, ["c_1"]))).toBe("c_2");
  expect(writeSides(without(two, ["c_2"]))).toBe("c_1");
  expect(writeSides(without(two, ["c_9"]))).toBe("c_1+*c_2");
  expect(writeSides(without(two, ["c_1", "c_2"]))).toBe("");
});

test("a conversation that stays keeps its place in the page", () => {
  let seats = EMPTY;
  const go = (at: string) => {
    seats = seat(seats, readSides(at));
    return [seats.held, seats.order];
  };
  expect(go("c_1")).toEqual([["c_1", null], [0]]);
  expect(go("c_2+c_1")).toEqual([["c_1", "c_2"], [1, 0]]);
  expect(go("c_3+c_1")).toEqual([["c_1", "c_3"], [1, 0]]);
  expect(go("c_3+*c_4")).toEqual([["c_4", "c_3"], [1, 0]]);
  expect(go("c_3")).toEqual([[null, "c_3"], [1]]);
  expect(go("")).toEqual([[null, ""], [1]]);
  expect(go("c_5+c_6")).toEqual([["c_6", "c_5"], [1, 0]]);
});
