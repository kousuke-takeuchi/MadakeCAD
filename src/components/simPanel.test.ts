// シミュレーションパネルの追加の一覧 (画面41) の並べ方の仕様。
import { describe, expect, it } from "vitest";
import type { LoadDrop, NotCalculated, Project, Sheet, SimOpResult, SkipReason } from "../ipc";
import { dropRows, inSheet, ratingRows, skippedGroups, viewSheets } from "./simPanel";
import { simRows } from "./resultTables";

const sheet = (id: string, over: Partial<Sheet> = {}) => ({ id, name: id, entities: {}, ...over }) as Sheet;
const part = (reference: string, reason: SkipReason): NotCalculated => ({ entity_id: reference, reference, symbol_id: "lamp", reason, supply: null, message: null });
const load = (reference: string, over: Partial<LoadDrop> = {}): LoadDrop => ({
  entity_id: reference, reference, supply_volts: 24, load_volts: 23, drop: 1, percent: 4, over: false, three_phase: false, reason: null, ...over,
});

describe("range of the lists", () => {
  const project = { sheets: [sheet("a"), sheet("p", { kind: "panel" }), sheet("v", { variant_of: "a" })] } as Project;

  // ja: 選択肢は回路図だけで、盤レイアウトとバリアントは含めない。バリアントを計算したときは、そのシートだけにする
  it("offers the schematic sheets, or only the calculated variant", () => {
    expect(viewSheets(project, null).map((s) => s.id)).toEqual(["a"]);
    expect(viewSheets(project, "v").map((s) => s.id)).toEqual(["v"]);
    expect(viewSheets(null, null)).toEqual([]);
  });

  // ja: シートを選ぶとそのシートの項目だけにし、対象のない項目は残す
  it("keeps the items of the chosen sheet and those without a target", () => {
    const items = ["x", "y", undefined];
    const chosen = sheet("a", { entities: { x: {} } as never });
    expect(inSheet(items, chosen, (i) => i)).toEqual(["x", undefined]);
    expect(inSheet(items, null, (i) => i)).toEqual(items);
  });
});

describe("rating rows", () => {
  // ja: 安定しない接点の指摘と、理由の一覧にある部品のまとめの指摘は行にせず、安定しない機器の行を先頭にする
  it("drops the rows shown elsewhere and puts the unstable device first", () => {
    const finding = (code: string, ids: string[], reference = "") => ({ code, severity: "info" as const, reference, entity_ids: ids, value: 0, limit: 0, message: code });
    const device = (id: string) => ({ entity_id: id, reference: id, symbol_id: "lamp", volts: 1, amps: 1, rating: 2, rating_unit: "A" as const, unjudged: null });
    const result = {
      voltage: 24, nets: [], components: [], warnings: [],
      devices: [device("L1"), device("K1")],
      findings: [finding("sim.contacts_unstable", ["coil"]), finding("sim.not_judged", ["M1"])],
      unstable: { passes: 3, devices: [{ reference: "K1", entity_id: "K1" }] },
      not_calculated: [part("M1", "no_current")],
    } as SimOpResult;
    const shown = ratingRows(simRows(result), result);
    expect(shown.rows.map((r) => r.reference)).toEqual(["K1", "L1"]);
    expect([...shown.unstable]).toEqual(["K1"]);
  });
});

describe("parts not calculated", () => {
  // ja: 件数の多い理由を先にし、3件までは開き、4件以上は閉じる。開閉は切り替えられる
  it("puts the larger reason first and opens only the small ones", () => {
    const parts = [part("A", "not_fed"), ...["B", "C", "D", "E"].map((r) => part(r, "no_current"))];
    const groups = skippedGroups(parts, new Set());
    expect(groups.map((g) => [g.reason, g.items.length, g.open])).toEqual([["no_current", 4, false], ["not_fed", 1, true]]);
    expect(skippedGroups(parts, new Set(["no_current", "not_fed"])).map((g) => g.open)).toEqual([true, false]);
    expect(skippedGroups([], new Set())).toEqual([]);
  });
});

describe("voltage drop rows", () => {
  // ja: 判定した負荷を本体の順で並べ、同じ理由の未評価が4件以上なら見出しにまとめる
  it("keeps the judged loads first and folds many unjudged loads of one reason", () => {
    const unjudged = ["A", "B", "C", "D"].map((r) => load(r, { reason: "no_length" }));
    const loads = [load("M1"), ...unjudged, load("S1", { reason: "no_current" })];
    const text = (toggled: Set<string>) => dropRows(loads, toggled).map((r) => (r.group ? `${r.group.reason}:${r.group.items.length}` : r.load!.reference));
    expect(text(new Set())).toEqual(["M1", "no_length:4", "S1"]);
    expect(text(new Set(["no_length"]))).toEqual(["M1", "no_length:4", "A", "B", "C", "D", "S1"]);
  });
});
