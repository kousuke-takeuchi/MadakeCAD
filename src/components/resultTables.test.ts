// 下部パネルの表 (検証結果の位置の欄と、シミュレーションの部品ごとの結果) の仕様。
import { describe, expect, it } from "vitest";
import type { Diagnostic, Project, SimDevice, SimFinding, SimOpResult } from "../ipc";
import { diagnosticPlace, onSheet, simRows } from "./resultTables";

const symbol = (id: string, x: number, y: number) => ({ kind: "symbol", id, symbol_id: "lamp", at: { x, y }, rotation: 0, reference: "L1", value: "" });
const sheet = (id: string, entities: unknown[]) => ({
  id,
  name: id,
  size: "A3",
  orientation: "Landscape",
  zone_cols: 8,
  zone_rows: 6,
  entities: Object.fromEntries((entities as { id: string }[]).map((e) => [e.id, e])),
});
const project = {
  sheets: [
    sheet("s1", [symbol("a", 20, 20), { kind: "wire", id: "w", points: [{ x: 120, y: 100 }, { x: 20, y: 100 }] }]),
    sheet("s2", [symbol("b", 20, 20)]),
  ],
} as unknown as Project;
const diag = (over: Partial<Diagnostic> = {}): Diagnostic => ({ severity: "error", code: "erc.x", message: "m", sheet_id: "s1", entity_ids: ["a"], ...over });

describe("sheet and zone of a finding", () => {
  // ja: 位置の欄には、シートの番号と対象のゾーンを出す。
  it("shows the sheet number and the zone of the target", () => {
    expect(diagnosticPlace(diag(), project)).toBe("1 · A1");
    expect(diagnosticPlace(diag({ sheet_id: "s2", entity_ids: ["b"] }), project)).toBe("2 · A1");
  });

  // ja: 配線は、いちばん上で左の端のゾーンを出す。
  it("uses the top left end of a wire", () => {
    expect(diagnosticPlace(diag({ entity_ids: ["w"] }), project)).toBe("1 · B1");
  });

  // ja: 対象が複数の場所にあるときは並べて出し、同じ場所は1回にする。3か所目からは省略する。
  it("lists different places once each and shortens a long list", () => {
    expect(diagnosticPlace(diag({ entity_ids: ["a", "a", "b"] }), project)).toBe("1 · A1 / 2 · A1");
    expect(diagnosticPlace(diag({ entity_ids: ["a", "w", "b"] }), project)).toBe("1 · A1 / 1 · B1 …");
  });

  // ja: 対象の無い指摘には位置が無い。
  it("has no place without a target", () => {
    expect(diagnosticPlace(diag({ entity_ids: [] }), project)).toBeNull();
    expect(diagnosticPlace(diag(), null)).toBeNull();
  });

  // ja: シートで絞り込むと、そのシートの指摘と、そのシートに対象がある指摘を残す。
  it("keeps the findings of the chosen sheet and those with a target on it", () => {
    const list = [diag(), diag({ sheet_id: "s2", entity_ids: ["b"] }), diag({ entity_ids: ["a", "b"] })];
    expect(onSheet(list, null, project)).toEqual(list);
    expect(onSheet(list, "s2", project)).toEqual([list[1], list[2]]);
  });
});

const device = (over: Partial<SimDevice> = {}): SimDevice => ({
  entity_id: "a",
  reference: "F1",
  symbol_id: "fuse",
  volts: 0.1,
  amps: 1.84,
  rating: 5,
  rating_unit: "A",
  unjudged: null,
  ...over,
});
const finding = (over: Partial<SimFinding> = {}): SimFinding => ({
  code: "sim.fuse_rating",
  severity: "warning",
  reference: "F1",
  entity_ids: ["a"],
  value: 1.84,
  limit: 1,
  message: "F1: over",
  ...over,
});
const result = (devices: SimDevice[], findings: SimFinding[] = []) => ({ devices, findings }) as unknown as SimOpResult;

describe("simulation result of each part", () => {
  // ja: 定格と比べて超えていない部品は「定格内」にする。
  it("marks a part within the rating it was compared with", () => {
    expect(simRows(result([device()]))[0]).toMatchObject({ reference: "F1", volts: 0.1, amps: 1.84, rating: 5, judgement: "ok", findings: [] });
  });

  // ja: 定格を超えた指摘がある部品は、超過にして指摘を添える。
  it("marks a part over its rating and keeps the finding", () => {
    const rows = simRows(result([device({ rating: 1 })], [finding()]));
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ judgement: "over", findings: [finding()] });
  });

  // ja: 判定していない理由がある部品、または定格が無い部品は、合格にせず「未評価」にする。
  it("never shows a part that was not judged as within its rating", () => {
    const rows = simRows(result([device({ unjudged: "no_current", amps: null }), device({ entity_id: "b", rating: null, rating_unit: null })]));
    expect(rows.map((r) => r.judgement)).toEqual(["unevaluated", "unevaluated"]);
    expect(rows.map((r) => r.reason)).toEqual(["no_current", "no_rating"]);
  });

  // ja: 判定できなかったという指摘がある部品は「未評価」にする。
  it("marks a part with a not judged finding as not judged", () => {
    const rows = simRows(result([device()], [finding({ code: "sim.not_judged", severity: "info" })]));
    expect(rows[0].judgement).toBe("unevaluated");
  });

  // ja: 値を読み取れない部品はエラーにする。
  it("marks a part with an unreadable value as an error", () => {
    const rows = simRows(result([device({ unjudged: "no_rating", rating: null })], [finding({ code: "sim.unreadable_value", severity: "error" })]));
    expect(rows[0].judgement).toBe("error");
  });

  // ja: 電線の指摘は、部品の行の後に1行ずつ出し、電流と許容電流を添える。
  it("adds a row for each wire finding after the parts", () => {
    const wire = finding({ code: "sim.wire_ampacity", severity: "error", reference: "", entity_ids: ["w"], value: 9.2, limit: 7 });
    const unchecked = finding({ code: "sim.wire_unchecked", severity: "info", reference: "", entity_ids: ["w2"], value: 2, limit: 0 });
    const rows = simRows(result([device()], [wire, unchecked]));
    expect(rows).toHaveLength(3);
    expect(rows[1]).toMatchObject({ reference: "", volts: null, amps: 9.2, rating: 7, ratingUnit: "A", judgement: "over" });
    expect(rows[2]).toMatchObject({ rating: null, judgement: "unevaluated" });
  });

  // ja: 接点が定まらないという指摘は、コイルの行に混ぜず、値の無い行にする。
  it("keeps the unstable contact finding on its own row", () => {
    const unstable = finding({ code: "sim.contacts_unstable", reference: "", entity_ids: ["a"], value: 0, limit: 0 });
    const rows = simRows(result([device()], [unstable]));
    expect(rows.map((r) => r.judgement)).toEqual(["ok", "warning"]);
    expect(rows[1]).toMatchObject({ amps: null, rating: null });
  });

  // ja: 部品ごとの結果を返さないアプリ本体では、指摘の行だけを出す。
  it("shows the findings alone when the backend sends no part results", () => {
    expect(simRows({ findings: [finding()] } as unknown as SimOpResult)).toHaveLength(1);
  });
});
