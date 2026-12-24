import { describe, expect, it } from "vitest";

import type { Sheet } from "../ipc";
import { sheetTreeLabel, sheetTreeRows } from "./sheetLabel";

describe("project tree label", () => {
  // ja: プロジェクトツリーはシート名だけを表示し、拡張子を付けない。
  it("shows just the sheet name without a file extension", () => {
    expect(sheetTreeLabel({ name: "Sheet1" })).toBe("Sheet1");
  });
});

describe("project tree rows", () => {
  const sheet = (id: string, kind?: "panel") => ({ id, name: id, kind }) as unknown as Sheet;

  // ja: プロジェクトツリーのシートには、並び順に1からの番号を付ける
  it("numbers the sheets from one in their order", () => {
    expect(sheetTreeRows([sheet("a"), sheet("b")]).map((r) => r.no)).toEqual([1, 2]);
  });

  // ja: 盤レイアウトシートの行は、盤レイアウトのアイコンで区別する
  it("marks panel layout sheets so that they get their own icon", () => {
    expect(sheetTreeRows([sheet("a"), sheet("b", "panel")]).map((r) => r.panel)).toEqual([false, true]);
  });
});
