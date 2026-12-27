
import { describe, expect, it } from "vitest";
import type { EntityLoad, Sheet, SimOpResult } from "../ipc";
import { buildOverlay, formatAmps, formatNetVolts, formatProbe, loadLevel, overLabel } from "./simOverlay";

const load = (id: string, amps: number, limit: number | null, kind: "wire" | "component" = "wire"): EntityLoad => ({
  entity_id: id,
  kind,
  amps,
  volts: [24, 23.5],
  limit,
  limit_kind: limit === null ? null : kind === "wire" ? "wire_ampacity" : "fuse_rating",
  ratio: limit === null ? null : amps / limit,
});
const result = (loads: EntityLoad[]): SimOpResult => ({ voltage: 24, nets: [], components: [], warnings: [], findings: [], loads });
const sheetWith = (ids: string[]): Sheet =>
  ({ id: "s1", entities: Object.fromEntries(ids.map((id) => [id, { kind: "wire", id, points: [] }])) }) as unknown as Sheet;

describe("simulation overlay", () => {
  // ja: 負荷率 0.8 未満と限度の無いものは色なし、0.8〜1.0 は注意 (橙)、1.0 を超えると超過 (赤)
  it("levels: below 0.8 or no limit is none, 0.8 to 1.0 is near, above 1.0 is over", () => {
    expect(loadLevel(null)).toBe("none");
    expect(loadLevel(0.79)).toBe("none");
    expect(loadLevel(0.8)).toBe("near");
    expect(loadLevel(1.0)).toBe("near");
    expect(loadLevel(1.01)).toBe("over");
  });

  // ja: 超過の札は「電流 (小数1桁) A / 限度 A」
  it("an over label reads current with one decimal over the limit", () => {
    expect(overLabel(load("w", 70.96, 50))).toBe("71.0A / 50A");
    expect(overLabel(load("w", 31, 30))).toBe("31.0A / 30A");
  });

  // ja: 重ねる表示には注意と超過だけが入り、超過にだけ札が付く
  it("the overlay holds only near and over items, and only over items get a label", () => {
    const m = buildOverlay(result([load("a", 1, 10), load("b", 9, 10), load("c", 12, 10), load("d", 5, null)]), sheetWith(["a", "b", "c", "d"]));
    expect([...m.keys()].sort()).toEqual(["b", "c"]);
    expect(m.get("b")).toEqual({ entityId: "b", kind: "wire", level: "near", label: null });
    expect(m.get("c")?.label).toBe("12.0A / 10A");
  });

  // ja: 計算の後で消された電線・部品は重ねる表示から外れる
  it("entities deleted after the run are left out", () => {
    const m = buildOverlay(result([load("gone", 12, 10)]), sheetWith([]));
    expect(m.size).toBe(0);
  });

  // ja: 許容電流を超えた区間ケーブルも、電線と同じように重ねる表示に入る
  it("keeps an overloaded run cable like a wire", () => {
    const sheet = { id: "s1", entities: { c1: { kind: "run_cable", id: "c1", run: [{ x: 0, y: 0 }, { x: 10, y: 0 }] } } } as unknown as Sheet;
    expect(buildOverlay(result([load("c1", 12, 10)]), sheet).get("c1")).toEqual({
      entityId: "c1", kind: "wire", level: "over", label: "12.0A / 10A",
    });
  });

  // ja: 許容電流を超えた電源も、部品として重ねる表示に入る
  it("keeps an overloaded source as a component", () => {
    const sheet = { id: "s1", entities: { bt: { kind: "symbol", id: "bt" } } } as unknown as Sheet;
    const source: EntityLoad = { ...load("bt", 4, 3, "component"), limit_kind: "source_max" };
    expect(buildOverlay(result([source]), sheet).get("bt")).toEqual({
      entityId: "bt", kind: "component", level: "over", label: "4.0A / 3A",
    });
  });

  // ja: 古い結果 (loads の無い結果) でも空の表示になり、落ちない
  it("a result without loads gives an empty overlay", () => {
    const r = result([]);
    delete (r as { loads?: unknown }).loads;
    expect(buildOverlay(r, sheetWith(["a"])).size).toBe(0);
  });

  // ja: プローブは電流・電圧・限度・負荷率を読める文字にし、限度が無ければ限度と負荷率は出さない
  it("the probe text shows current, voltages, limit and ratio, without limit and ratio when there is none", () => {
    expect(formatProbe(load("w", 6, 12), "なし")).toEqual({ amps: "6.00 A", volts: "24.00 V → 23.50 V", limit: "12 A", ratio: "50%" });
    expect(formatProbe(load("w", 6, null), "なし")).toEqual({ amps: "6.00 A", volts: "24.00 V → 23.50 V", limit: null, ratio: null });
    expect(formatProbe({ ...load("p", 2, 5, "component"), volts: [24, 23.9, 0] }, "なし").volts).toBe("24.00 / 23.90 / 0.00 V");
  });

  // ja: 計算していない電線と部品のピンは 0 ではなく「なし」にし、戻り側の 0 V はそのまま表示する
  it("the probe shows no value where nothing was calculated and keeps a real 0 V", () => {
    const wire = { ...load("w", 0, 12), amps: null, ratio: null, volts: [null, null] };
    expect(formatProbe(wire, "なし")).toEqual({ amps: "なし", volts: "なし", limit: "12 A", ratio: null });
    expect(formatProbe({ ...load("p", 0, null, "component"), volts: [null, 0] }, "なし").volts).toBe("なし / 0.00 V");
  });

  // ja: ネット電圧は、計算していないネットを「なし」、0 V のネットを「0.00 V」と表示する
  it("a net that was not calculated shows no voltage, and a 0 V net shows 0.00 V", () => {
    expect(formatNetVolts({ volts_min: null, volts_max: null }, "なし")).toBe("なし");
    expect(formatNetVolts({ volts_min: 0, volts_max: 0 }, "なし")).toBe("0.00 V");
    expect(formatNetVolts({ volts_min: 23, volts_max: 24 }, "なし")).toBe("23.00 〜 24.00 V");
  });

  // ja: 0.01 A より小さい電流は小数第3位まで出し、流れていない電流と区別する
  it("shows a current below 0.01 A with three decimals", () => {
    expect(formatAmps(0.004)).toBe("0.004 A");
    expect(formatAmps(0.04)).toBe("0.04 A");
    expect(formatAmps(0)).toBe("0.00 A");
    expect(formatAmps(0.000024)).toBe("0.00 A");
  });
});
