import { describe, expect, it } from "vitest";

import { sheetTreeLabel } from "./sheetLabel";

describe("project tree label", () => {
  // ja: プロジェクトツリーはシート名だけを表示し、拡張子を付けない。
  it("shows just the sheet name without a file extension", () => {
    expect(sheetTreeLabel({ name: "Sheet1" })).toBe("Sheet1");
  });
});
