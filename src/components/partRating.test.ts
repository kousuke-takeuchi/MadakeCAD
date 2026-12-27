// 型番を入力したときに部品DBの定格を図面に写す仕様。
import { describe, expect, it, vi } from "vitest";
import type { Part, SymbolDef } from "../ipc";
import { attrsForPartChange, lookupPart, partAttrs, ratingTarget } from "./partRating";

const part = (part_no: string, over: Partial<Part> = {}) => ({ part_no, rated_current_a: 0.5, contact_config: "2NO", ...over }) as Part;
const def = (id: string, role?: string) => ({ id, category: "x", pins: [], sim: role ? { role } : undefined }) as unknown as SymbolDef;

describe("ratings written from a part", () => {
  // ja: 部品の端子に接続できる本数と線径は、値があるときだけ属性に書く
  it("copies the terminal capacity of a part only when it has one", () => {
    const attrs = partAttrs(part("A", { terminal_max_wires: 2, terminal_max_sq: 2 }), "other");
    expect(attrs.terminal_max_wires).toBe("2");
    expect(attrs.terminal_max_sq).toBe("2");
    expect("terminal_max_wires" in partAttrs(part("B", { terminal_max_wires: null }), "other")).toBe(false);
  });

  // ja: ヒューズ以外のシンボルには、部品の定格電流を属性 current_a に、接点構成を contact_config に書く
  it("writes the rated current to current_a and the contact configuration for a symbol that is not a fuse", () => {
    expect(partAttrs(part("A"), "other")).toEqual({ current_a: "0.5", contact_config: "2NO" });
  });

  // ja: 部品の端子の定義は、属性 function_template に写す
  it("copies the terminal definition of the part to function_template", () => {
    const functions = '[{"kind":"coil","terminals":["A1","A2"]}]';
    expect(partAttrs(part("A", { functions, contact_config: "" }), "other")).toEqual({ current_a: "0.5", function_template: functions });
  });

  // ja: ヒューズのシンボルには、部品の定格電流をヒューズの定格 (rating_a) に書き、current_a には書かない
  it("writes the rated current to rating_a instead of current_a for a fuse", () => {
    expect(partAttrs(part("F", { rated_current_a: 5, contact_config: "" }), "fuse")).toEqual({ rating_a: "5" });
  });

  // ja: 部品DBに値の無い項目は写さない (定格電流 0 は値として写す)
  it("copies only the values the part has", () => {
    expect(partAttrs(part("A", { rated_current_a: null, contact_config: "" }), "other")).toEqual({});
    expect(partAttrs(part("A", { rated_current_a: 0, contact_config: undefined }), "other")).toEqual({ current_a: "0" });
  });

  // ja: 役割がヒューズのシンボルと、役割の指定が無い同梱のヒューズをヒューズとして扱う
  it("treats a symbol with the fuse role and the bundled fuse without a role as a fuse", () => {
    expect(ratingTarget(def("my_fuse", "fuse"))).toBe("fuse");
    expect(ratingTarget(def("fuse"))).toBe("fuse");
  });

  // ja: ほかの役割のシンボルと定義の無いシンボルは、ヒューズとして扱わない
  it("does not treat other roles or a missing definition as a fuse", () => {
    expect(ratingTarget(def("fuse", "load"))).toBe("other");
    expect(ratingTarget(def("lamp"))).toBe("other");
    expect(ratingTarget(undefined)).toBe("other");
  });
});

describe("finding the part for a typed value", () => {
  // ja: 型番が1件と一致すればその部品を返す (大文字小文字と前後の空白は区別しない)
  it("finds the part when exactly one part number matches, ignoring case and surrounding spaces", async () => {
    const search = vi.fn().mockResolvedValue([part("MY2N"), part("MY2N-D2")]);
    expect((await lookupPart(" my2n ", search))?.part_no).toBe("MY2N");
    expect(search).toHaveBeenCalledWith("my2n");
  });

  // ja: 一致する型番が無ければ、部品なしとして扱う
  it("finds nothing when no part number matches", async () => {
    expect(await lookupPart("MY2", vi.fn().mockResolvedValue([part("MY2N")]))).toBeNull();
  });

  // ja: 同じ型番の部品が複数あれば、部品なしとして扱う
  it("finds nothing when the part number is ambiguous", async () => {
    expect(await lookupPart("MY2N", vi.fn().mockResolvedValue([part("MY2N"), part("my2n")]))).toBeNull();
  });

  // ja: 値が空のときは部品DBを調べない
  it("does not search for an empty value", async () => {
    const search = vi.fn();
    expect(await lookupPart("  ", search)).toBeNull();
    expect(search).not.toHaveBeenCalled();
  });

  // ja: 部品DBを調べられないときは、部品なしとして扱う
  it("finds nothing when the search fails", async () => {
    await expect(lookupPart("MY2N", vi.fn().mockRejectedValue(new Error("down")))).resolves.toBeNull();
  });
});

describe("attributes after the part number changes", () => {
  const relay = part("K-OLD");

  // ja: 型番を部品DBに無い値へ変えると、前の部品から入った定格電流と接点構成を削除し、ほかの属性は残す
  it("removes the ratings that came from the old part and keeps the other attributes", () => {
    const current = { current_a: "0.5", contact_config: "2NO", function: "run" };
    expect(attrsForPartChange(current, relay, null, "other")).toEqual({ function: "run" });
  });

  // ja: ヒューズでは、前の部品から入ったヒューズの定格 (rating_a) を削除する
  it("removes the fuse rating that came from the old part", () => {
    expect(attrsForPartChange({ rating_a: "0.5" }, part("F", { contact_config: "" }), null, "fuse")).toEqual({});
  });

  // ja: 前の部品の値と異なる属性は別の方法で入れたものなので、部品DBに無い値へ変えても残す
  it("leaves attributes that differ from the old part's values", () => {
    const current = { current_a: "0.7", contact_config: "2NO" };
    expect(attrsForPartChange(current, relay, null, "other")).toEqual({ current_a: "0.7" });
  });

  // ja: 前の値が部品DBの型番でなければ、属性を変えない
  it("changes nothing when neither the old nor the new value is a part", () => {
    expect(attrsForPartChange({ current_a: "0.5" }, null, null, "other")).toEqual({ current_a: "0.5" });
  });

  // ja: 前の型番が部品DBから無くなっていても、型番を変えたら前の部品の定格を残さない
  it("drops the old part's ratings even when the old part is no longer in the database", () => {
    expect(attrsForPartChange({ part_ratings: "{}", current_a: "0.5" }, null, null, "other", true)).toEqual({ current_a: "0.5" });
  });

  // ja: 新しい型番が部品DBにあれば、別の方法で入れた属性も新しい部品の定格に置き換える
  it("overwrites attributes entered another way with the new part's ratings", () => {
    expect(attrsForPartChange({ current_a: "0.7" }, null, part("B", { rated_current_a: 2 }), "other")).toEqual({
      current_a: "2",
      contact_config: "2NO",
    });
  });

  // ja: 新しい部品に無い項目は、前の部品から入った値を残さない
  it("does not keep an old part's value for an item the new part lacks", () => {
    const next = part("B", { rated_current_a: 2, contact_config: "" });
    expect(attrsForPartChange({ current_a: "0.5", contact_config: "2NO" }, relay, next, "other")).toEqual({ current_a: "2" });
  });

  // ja: 計算に使った元の属性は書き換えない
  it("does not modify the attributes it was given", () => {
    const current = { current_a: "0.5" };
    attrsForPartChange(current, relay, null, "other");
    expect(current).toEqual({ current_a: "0.5" });
  });
});
