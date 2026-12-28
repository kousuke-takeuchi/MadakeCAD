import { describe, expect, it } from "vitest";
import { defaultSplit, parsePoles, planSplit, polesToString, symbolPoles } from "./stripSplit";
import type { SymbolDef } from "../ipc";

const def = (numbers: string[]) =>
  ({ pins: numbers.map((number) => ({ number, name: "", at: { x: 0, y: 0 }, dir: "left" })) }) as unknown as SymbolDef;

describe("parsePoles", () => {
  // ja: 範囲とカンマ区切りを端子の番号にする
  it("reads ranges and lists", () => {
    expect(parsePoles("5-8")).toEqual([5, 6, 7, 8]);
    expect(parsePoles(" 1-4, 9 ")).toEqual([1, 2, 3, 4, 9]);
  });

  // ja: 読めない指定、逆順、重複、0はnullにする
  it("rejects unreadable, reversed, repeated and zero", () => {
    for (const spec of ["", "a", "5-", "8-5", "3,3", "0", "1,,2"]) expect(parsePoles(spec)).toBeNull();
  });
});

describe("polesToString", () => {
  // ja: 続く番号は範囲にまとめる
  it("joins consecutive numbers into ranges", () => {
    expect(polesToString([1, 2, 3, 4, 9])).toBe("1-4,9");
    expect(polesToString([7])).toBe("7");
  });
});

describe("symbolPoles", () => {
  // ja: strip_polesがあればその番号、無ければ1から順
  it("uses strip_poles when it matches the size, else counts from one", () => {
    expect(symbolPoles(def(["1", "2"]), { strip_poles: "5-6" })).toEqual([5, 6]);
    expect(symbolPoles(def(["1", "2"]), { strip_poles: "5-9" })).toEqual([1, 2]);
    expect(symbolPoles(def(["1a", "1b", "2a", "2b"]), {})).toEqual([1, 2]);
  });
});

describe("planSplit", () => {
  const drawn = [1, 2, 3, 4, 5, 6, 7, 8];

  // ja: 指定した端子を新しいシンボル、残りをいまのシンボルにする
  it("divides the drawn terminals into moved and kept", () => {
    expect(planSplit("7,3-4", drawn)).toEqual({ moved: [3, 4, 7], kept: [1, 2, 5, 6, 8] });
  });

  // ja: 空、すべて、無い端子、読めない指定はそれぞれの理由になる
  it("names the problem for empty, all, unknown and unreadable input", () => {
    expect(planSplit(" ", drawn)).toEqual({ code: "empty" });
    expect(planSplit("1-8", drawn)).toEqual({ code: "all" });
    expect(planSplit("9-12", drawn)).toEqual({ code: "unknown", unknown: [9, 10, 11, 12] });
    expect(planSplit("5-x", drawn)).toEqual({ code: "unreadable" });
  });

  // ja: はじめの指定は後ろ半分で、端子が1つなら空
  it("proposes the latter half, and nothing for one terminal", () => {
    expect(defaultSplit(drawn)).toBe("5-8");
    expect(defaultSplit([1, 2, 3])).toBe("3");
    expect(defaultSplit([1])).toBe("");
  });
});
