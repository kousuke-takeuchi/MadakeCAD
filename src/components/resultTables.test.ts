// 下部パネルの表 (検証結果の位置の欄と、シミュレーションの部品ごとの結果) の仕様。
import { describe, expect, it } from "vitest";
import type { Diagnostic, Project, SimDevice, SimFinding, SimOpResult } from "../ipc";
import { diagnosticPlace, findingAction, findingRows, onSheet, sheetToOpen, shownReason, simRows, tableItems, unknownLoadCount } from "./resultTables";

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
    const rows = findingRows(list, project);
    expect(onSheet(rows, null).map((r) => r.diagnostic)).toEqual(list);
    expect(onSheet(rows, "s2").map((r) => r.diagnostic)).toEqual([list[1], list[2]]);
  });

  // ja: 図面全体の指摘は、どのシートで絞り込んでも残す。
  it("keeps a finding about the whole drawing on every sheet", () => {
    const rows = findingRows([diag({ code: "elec.not_evaluated", severity: "info", entity_ids: [] })], project);
    expect(onSheet(rows, "s2")).toHaveLength(1);
    expect(rows[0].place).toBeNull();
  });

  // ja: 対象が図面にもう無い指摘は、「全体」とせず、シートの番号を出す。
  it("shows the sheet number when the target is gone", () => {
    expect(diagnosticPlace(diag({ sheet_id: "s2", entity_ids: ["deleted"] }), project)).toBe("2");
  });

  // ja: 同じ対象が複数のシートにあるときは、指摘のシートの位置を出す。
  it("prefers the sheet of the finding when several sheets hold the same id", () => {
    const copies = { sheets: [sheet("s1", [symbol("a", 20, 20)]), sheet("s2", [symbol("a", 20, 20)])] } as unknown as Project;
    expect(diagnosticPlace(diag({ sheet_id: "s2" }), copies)).toBe("2 · A1");
  });

  // ja: 尺度のある盤レイアウトシートでは、用紙の上のゾーンを出す。
  it("counts the zone on the paper of a scaled panel sheet", () => {
    const panel = { ...sheet("p", [symbol("a", 100, 100)]), kind: "panel", scale: 5 };
    expect(diagnosticPlace(diag({ sheet_id: "p" }), { sheets: [panel] } as unknown as Project)).toBe("1 · A1");
  });

  // ja: 行はエラー、警告、未評価、情報の順に並べ、同じ区分の中の順は変えない。
  it("lists errors first, then warnings, not evaluated and info", () => {
    const list = [
      diag({ severity: "info", code: "panel.rail_fill" }),
      diag({ severity: "info", code: "elec.no_current_attr" }),
      diag({ severity: "warning", code: "w1" }),
      diag({ code: "e1" }),
      diag({ severity: "warning", code: "w2" }),
    ];
    expect(findingRows(list, project).map((r) => r.code)).toEqual(["e1", "w1", "w2", "elec.no_current_attr", "panel.rail_fill"]);
  });

  // ja: 行を押すと指摘のシートを開く。絞り込んだシートにも対象があれば、そのシートを開く。
  it("opens the sheet of the finding, or the filtered sheet when it holds a target", () => {
    const [row] = findingRows([diag({ entity_ids: ["a", "b"] })], project);
    expect(sheetToOpen(row, null, project)).toBe("s1");
    expect(sheetToOpen(row, "s2", project)).toBe("s2");
  });

  // ja: 図面全体の指摘と、削除したシートの指摘では、シートを切り替えない。
  it("does not switch the sheet for the whole drawing or a deleted sheet", () => {
    const rows = findingRows([diag({ entity_ids: [] }), diag({ sheet_id: "gone", entity_ids: ["x"] })], project);
    expect(rows.map((r) => sheetToOpen(r, null, project))).toEqual([null, null]);
  });

  // ja: 接続がないデータの指摘を押すと、図面上に対象がなくても、削除の確認を開く。ほかの指摘では開かない。
  it("opens the confirmation for data without a connection although nothing is on the sheet", () => {
    const rows = findingRows([diag({ code: "conn.data_orphaned", severity: "warning", entity_ids: [] }), diag({ code: "e1", entity_ids: ["a"] })], project);
    const action = (code: string) => findingAction(rows.find((r) => r.code === code)!, null, project);
    expect(action("conn.data_orphaned")).toEqual({ dialog: "orphans", sheetId: null });
    expect(action("e1")).toEqual({ dialog: null, sheetId: "s1" });
  });

  // ja: 使っていない接続順の指摘を押すと、シートを開いて接続順の編集を開く。削除したシートの指摘では開かない。
  it("opens the sheet and the order editor for an order that is not used", () => {
    const stale = { code: "conn.sequence_stale", severity: "warning" as const, entity_ids: ["a"] };
    const rows = findingRows([diag(stale), diag({ ...stale, sheet_id: "gone", entity_ids: ["x"] })], project);
    expect(rows.map((r) => findingAction(r, null, project))).toEqual([
      { dialog: "order", sheetId: "s1" },
      { dialog: null, sheetId: null },
    ]);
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

  // ja: 電線の指摘は1行ずつ出し、電流と許容電流を添える。
  it("adds a row for each wire finding with its current and ampacity", () => {
    const wire = finding({ code: "sim.wire_ampacity", severity: "error", reference: "", entity_ids: ["w"], value: 9.2, limit: 7 });
    const unchecked = finding({ code: "sim.wire_unchecked", severity: "info", reference: "", entity_ids: ["w2"], value: 2, limit: 0 });
    const rows = simRows(result([device()], [wire, unchecked]));
    expect(rows).toHaveLength(3);
    expect(rows[0]).toMatchObject({ reference: "", volts: null, amps: 9.2, rating: 7, ratingUnit: "A", judgement: "over" });
    expect(rows[1]).toMatchObject({ rating: null, judgement: "unevaluated" });
    expect(rows[2]).toMatchObject({ reference: "F1", judgement: "ok" });
  });

  // ja: 接点が定まらないという指摘は、コイルの行に混ぜず、値の無い行にする。
  it("keeps the unstable contact finding on its own row", () => {
    const unstable = finding({ code: "sim.contacts_unstable", reference: "", entity_ids: ["a"], value: 0, limit: 0 });
    const rows = simRows(result([device()], [unstable]));
    expect(rows.map((r) => r.judgement)).toEqual(["warning", "ok"]);
    expect(rows[0]).toMatchObject({ amps: null, rating: null });
  });

  // ja: 部品ごとの結果を返さないアプリ本体では、指摘の行だけを出す。
  it("shows the findings alone when the backend sends no part results", () => {
    expect(simRows({ findings: [finding()] } as unknown as SimOpResult)).toHaveLength(1);
  });

  // ja: 問題のある行を先に、未評価をその次に、定格内を最後に並べる。
  it("lists problems first, then not evaluated parts, then parts within their rating", () => {
    const devices = [device({ entity_id: "ok" }), device({ entity_id: "none", unjudged: "no_rating", rating: null }), device({ entity_id: "low" }), device({ entity_id: "over" }), device({ entity_id: "bad" })];
    const rows = simRows(
      result(devices, [
        finding({ code: "sim.load_voltage", entity_ids: ["low"] }),
        finding({ entity_ids: ["over"] }),
        finding({ code: "sim.unreadable_value", severity: "error", entity_ids: ["bad"] }),
      ]),
    );
    expect(rows.map((r) => r.key)).toEqual(["bad", "over", "low", "none", "ok"]);
  });

  // ja: 指摘が理由を述べている行と、値を読み取れない行には、「入力されていません」の理由を重ねて出さない。
  it("does not add a reason that a finding already gives", () => {
    const bare = device({ unjudged: "no_rating", rating: null });
    const shown = (findings: SimFinding[]) => shownReason(simRows(result([bare], findings))[0]);
    expect(shown([])).toBe("no_rating");
    expect(shown([finding({ code: "sim.not_judged", severity: "info" })])).toBeNull();
    expect(shown([finding({ code: "sim.unreadable_value", severity: "error" })])).toBeNull();
  });

  // ja: 電流が分からない負荷の数を数える。電源とヒューズの電流に含まれない分を知らせるため。
  it("counts the loads whose current is unknown", () => {
    const rows = simRows(result([device(), device({ entity_id: "m1", unjudged: "no_current" }), device({ entity_id: "m2", unjudged: "no_rating" })]));
    expect(unknownLoadCount(rows)).toBe(1);
  });
});

describe("grouping of parts that were not evaluated", () => {
  const bare = (n: number, unjudged: SimDevice["unjudged"], name: string) =>
    Array.from({ length: n }, (_, i) => device({ entity_id: `${name}${i}`, unjudged, rating: null }));
  const keys = (rows: ReturnType<typeof simRows>, opened: string[] = []) => tableItems(rows, new Set(opened)).map((i) => i.key);

  // ja: 同じ理由の未評価が3件までなら、1行ずつ出す。
  it("shows up to three parts with the same reason one by one", () => {
    expect(keys(simRows(result(bare(3, "no_rating", "k"))))).toEqual(["k0", "k1", "k2"]);
  });

  // ja: 4件以上は、理由と件数の見出し1行にまとめ、問題の行と定格内の行の間に置く。
  it("folds four or more into one line with the reason and the number, between the problems and the rest", () => {
    const rows = simRows(result([device({ entity_id: "ok" }), ...bare(4, "no_rating", "k"), device({ entity_id: "f" })], [finding({ entity_ids: ["f"] })]));
    expect(keys(rows)).toEqual(["f", "group:no_rating", "ok"]);
    expect(tableItems(rows, new Set())[1].group).toEqual({ key: "no_rating", reason: "no_rating", code: null, count: 4, open: false });
  });

  // ja: 見出しを開くと、その理由の行が見出しの下に並ぶ。ほかの理由は閉じたままにする。
  it("shows the parts of an opened reason and keeps the other reasons folded", () => {
    const rows = simRows(result([...bare(4, "no_rating", "k"), ...bare(5, "no_current", "m")]));
    expect(keys(rows, ["no_rating"])).toEqual(["group:no_current", "group:no_rating", "k0", "k1", "k2", "k3"]);
  });

  // ja: 理由が無い未評価 (電線の太さなど) は、指摘の種類でまとめる。
  it("groups findings without a reason by their kind", () => {
    const wires = Array.from({ length: 4 }, (_, i) => finding({ code: "sim.wire_unchecked", severity: "info", entity_ids: [`w${i}`], limit: 0 }));
    expect(tableItems(simRows(result([], wires)), new Set())[0].group).toMatchObject({ reason: null, code: "sim.wire_unchecked", count: 4 });
  });

  // ja: 部品が数千件あっても、すぐに並べ替えとまとめが終わる。
  it("handles thousands of parts and findings quickly", () => {
    const devices = Array.from({ length: 5000 }, (_, i) => device({ entity_id: `d${i}` }));
    const findings = devices.map((d) => finding({ entity_ids: [d.entity_id] }));
    const start = performance.now();
    expect(tableItems(simRows(result(devices, findings)), new Set())).toHaveLength(5000);
    expect(performance.now() - start).toBeLessThan(1000);
  });
});
