// プロパティの「電気特性」の表示内容と、送るコマンドの仕様。
import { describe, expect, it } from "vitest";
import type { ElectricalField, ElectricalView, Part } from "../ipc";
import { badgeOf, changedValues, deviceCommands, errorText, fieldHints, keptInputs, sectionHints } from "./electrical";
import { attrsForPartChange, partAttrs } from "./partRating";

const t = (key: string, values?: Record<string, unknown>) => (values ? `${key} ${JSON.stringify(values)}` : key);
const field = (name: string, over: Partial<ElectricalField> = {}): ElectricalField => ({
  field: name,
  control: "number",
  text: "",
  source: "unset",
  detail: false,
  mixed: false,
  ...over,
});
const view = (role: ElectricalView["role"], fields: ElectricalField[], devices = ["d1"]): ElectricalView => ({
  role,
  devices,
  fields,
});

describe("electrical ratings section", () => {
  // ja: 値の出所を「部品DB」「入力」「未設定」「既定」の印で示し、複数の部品を選んだときは示さない
  it("marks where each value comes from, but not for several parts", () => {
    expect(badgeOf(field("rated_a", { source: "part" }), 1)).toEqual({ key: "electrical.source.part", tone: "info" });
    expect(badgeOf(field("rated_a"), 1)?.tone).toBe("warn");
    expect(badgeOf(field("rated_a", { source: "input" }), 2)).toBeNull();
  });

  // ja: 読み取れない入力は、単位と入力例を示して理由を表示し、保護機器の定格電流では極数の欄も案内する
  it("explains a format or unit error with an example", () => {
    const rated = field("rated_a", { error: "format" });
    expect(errorText(view("protective", [rated]), rated, t)).toContain('"example":"20 A"');
    expect(errorText(view("protective", [rated]), rated, t)).toContain("electrical.error.poles");
    const coil = field("coil_v", { error: "unit" });
    expect(errorText(view("coil", [coil]), coil, t)).toContain('"quantity":"electrical.quantity.voltage","unit":"V"');
  });

  // ja: 部品DBと違う値には部品DBの値と戻す操作を、読み取れなかった以前の値には元の文字を表示する
  it("shows the part value with a way back, and the old unreadable text", () => {
    const changed = field("contact_a", { text: "3 A", source: "input", part_text: "5 A" });
    expect(fieldHints(view("coil", [changed]), changed, t)[0]).toMatchObject({ revert: true });
    const old = field("rated_a", { old_text: "2.5-4A" });
    expect(fieldHints(view("protective", [old]), old, t)[0].text).toContain("2.5-4A");
  });

  // ja: 定格電流も消費電力もない負荷には入力の案内を、複数の部品を選んだときは表示の条件を示す
  it("asks for the current or power of a load, and explains a multiple selection", () => {
    const fields = [field("rated_a"), field("rated_w")];
    expect(sectionHints(view("load", fields), false, t)[0].text).toBe("electrical.loadUnset");
    expect(sectionHints(view("load", fields, ["a", "b"]), false, t)[0].text).toBe("electrical.multiHint");
  });

  // ja: 変えた欄だけを適用し、読めない入力は適用せず、空にした入力欄は取り消しにする
  it("applies only changed readable fields and clears an emptied entry", () => {
    const fields = [
      field("rated_a", { text: "5 A", source: "input" }),
      field("poles", { text: "3", source: "part" }),
      field("breaking_ka", { error: "format" }),
      field("curve", { text: "B", source: "input" }),
    ];
    const drafts = { rated_a: "", poles: "3", breaking_ka: "3P", curve: "C" };
    expect(changedValues(view("protective", fields), drafts)).toEqual({ rated_a: null, curve: "C" });
    expect(deviceCommands(["a", "b"], { curve: "C" })).toHaveLength(2);
    expect(deviceCommands(["a"], {})).toEqual([]);
  });

  // ja: 型番を変えても入力値は残し、新しい部品の定格と違うものと、前の部品から写した可能性があるものを挙げる
  it("names the kept entries to check after a part number change", () => {
    const old = { rated_current_a: 5 } as Part;
    const next = { rated_current_a: 10, ratings: { rated_a: 10 } } as unknown as Part;
    expect(keptInputs({ rated_a: 5 }, {}, old, null)).toEqual(["rated_a"]);
    expect(keptInputs({ rated_a: 3, poles: 3 }, {}, old, next)).toEqual(["rated_a"]);
    expect(keptInputs({ rated_a: 10 }, {}, old, next)).toEqual([]);
    expect(keptInputs({ rated_a: 5 }, { part_ratings: "{}" }, old, null)).toEqual([]);
    expect(keptInputs(undefined, {}, old, next)).toEqual([]);
  });

  // ja: 値が違う部品をまとめて選び、入力した文字を消しただけの欄は、どの部品の値も取り消さない
  it("does not clear differing values when a typed text is deleted again", () => {
    const mixed = field("rated_a", { mixed: true, source: "input" });
    expect(changedValues(view("load", [mixed], ["a", "b"]), { rated_a: "" })).toEqual({});
  });

  // ja: 型付きの定格を持つ部品は part_ratings に写し、型番を変えると前の部品の定格を残さない
  it("writes typed ratings from a part and replaces them on a part number change", () => {
    const a = { rated_current_a: 5, contact_config: "", ratings: { rated_a: 5 } } as unknown as Part;
    const b = { rated_current_a: 10, contact_config: "", ratings: { rated_a: 10 } } as unknown as Part;
    expect(partAttrs(a, "fuse")).toEqual({ part_ratings: '{"rated_a":5}' });
    expect(attrsForPartChange({ rating_a: "5" }, a, b, "fuse")).toEqual({ part_ratings: '{"rated_a":10}' });
    expect(attrsForPartChange({ part_ratings: '{"rated_a":5}', rating_a: "7" }, a, null, "fuse")).toEqual({ rating_a: "7" });
  });
});
