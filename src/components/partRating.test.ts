// 型番を入力したときに部品DBの定格を図面に写す仕様。
import { describe, expect, it, vi } from "vitest";
import type { Part } from "../ipc";
import { partAttrs, ratingFromPartNumber } from "./partRating";

const part = (part_no: string, over: Partial<Part> = {}) => ({ part_no, rated_current_a: 0.5, contact_config: "2NO", ...over }) as Part;

describe("ratings from a typed part number", () => {
  // ja: 型番が部品DBの1件と一致すれば、定格電流と接点構成を図面の部品に写す (大文字小文字と前後の空白は区別しない)
  it("copies the rated current and contact configuration when exactly one part number matches", async () => {
    const search = vi.fn().mockResolvedValue([part("MY2N"), part("MY2N-D2")]);
    expect(await ratingFromPartNumber(" my2n ", "", search)).toEqual({ current_a: "0.5", contact_config: "2NO" });
    expect(search).toHaveBeenCalledWith("my2n");
  });

  // ja: 部品DBに値の無い項目は写さない
  it("copies only the values the part has", () => {
    expect(partAttrs(part("A", { rated_current_a: null, contact_config: "" }))).toEqual({});
    expect(partAttrs(part("A", { rated_current_a: 0, contact_config: undefined }))).toEqual({ current_a: "0" });
  });

  // ja: 一致する部品が無ければ、部品の属性は変えない
  it("changes nothing when no part number matches", async () => {
    expect(await ratingFromPartNumber("MY2", "", vi.fn().mockResolvedValue([part("MY2N")]))).toEqual({});
  });

  // ja: 同じ型番の部品が複数あれば、部品の属性は変えない
  it("changes nothing when the part number is ambiguous", async () => {
    expect(await ratingFromPartNumber("MY2N", "", vi.fn().mockResolvedValue([part("MY2N"), part("my2n")]))).toEqual({});
  });

  // ja: 型番を変えていないときと空にしたときは、部品DBを調べない
  it("does not look up an unchanged or empty value", async () => {
    const search = vi.fn();
    expect(await ratingFromPartNumber("MY2N", "MY2N", search)).toEqual({});
    expect(await ratingFromPartNumber("  ", "MY2N", search)).toEqual({});
    expect(search).not.toHaveBeenCalled();
  });

  // ja: 部品DBを調べられなくても、型番の変更はそのまま適用できる
  it("lets the value change go through when the lookup fails", async () => {
    await expect(ratingFromPartNumber("MY2N", "", vi.fn().mockRejectedValue(new Error("down")))).resolves.toEqual({});
  });
});
