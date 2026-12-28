import { describe, expect, it } from "vitest";
import type { Point, Project, SimCase, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { nearestPin, simMenuItems } from "./simMenu";

const wire = { kind: "wire", id: "w1", points: [{ x: 0, y: 0 }, { x: 20, y: 0 }], color: "", sq: 0 };
const sym = {
  kind: "symbol",
  id: "f1",
  symbol_id: "fuse2",
  at: { x: 0, y: 10 },
  rotation: 0,
  mirror: false,
  reference: "F1",
  value: "",
  attrs: {},
} as unknown as SymbolInstance;
const def = {
  id: "fuse2",
  pins: [
    { number: "1", at: { x: 0, y: 0 } },
    { number: "2", at: { x: 10, y: 0 } },
  ],
} as unknown as SymbolDef;
const sheet = {
  id: "s",
  entities: { w1: wire, f1: sym, j1: { kind: "junction", id: "j1", at: { x: 0, y: 0 } } },
} as unknown as Sheet;
const resolve = (i: SymbolInstance) => (i.symbol_id === "fuse2" ? def : undefined);
const caseWith = (faults: SimCase["faults"]): SimCase => ({ id: "c", name: "c", open_switches: [], overrides: {}, faults });
const at = (x: number, y: number): Point => ({ x, y });

describe("simulation right-click menu", () => {
  // ja: 電線の上では「ここで短絡」と「ここで断線」が出る
  it("offers a short and a break on a wire", () => {
    expect(simMenuItems("w1", sheet, resolve, at(5, 0), null)).toEqual([
      { kind: "short_wire", wireId: "w1" },
      { kind: "open_wire", wireId: "w1" },
    ]);
  });

  // ja: ケースに既にその電線の故障があれば「この条件を外す」も出る
  it("also offers to remove a fault the case already has on that wire", () => {
    const short = { kind: "short" as const, target: { wire_id: "w1" } };
    const items = simMenuItems("w1", sheet, resolve, at(5, 0), caseWith([short]));
    expect(items).toContainEqual({ kind: "remove", fault: short });
  });

  // ja: 部品の上では、マウスに一番近いピンで「ピン N で短絡」が出る
  it("offers a short at the pin nearest the pointer on a part", () => {
    expect(nearestPin(sym, def, at(8, 11))).toBe("2");
    expect(simMenuItems("f1", sheet, resolve, at(8, 11), null)).toEqual([{ kind: "short_pin", entityId: "f1", pin: "2" }]);
  });

  // ja: 端子番号のある接点では、記録するのはシンボルのピン、表示するのは図面に印字した端子番号
  it("labels the short with the terminal printed on the drawing", () => {
    const contact = { ...sym, id: "k1", symbol_id: "relay_contact_no", device: "d1", function: "13-14" } as SymbolInstance;
    const devices = {
      d1: { id: "d1", tag: { product: "K1" }, kind: "relay", functions: [{ key: "13-14", kind: "contact_no", terminals: ["13", "14"], origin: "derived" }] },
    } as unknown as Project["devices"];
    const items = simMenuItems("k1", { ...sheet, entities: { k1: contact } } as unknown as Sheet, () => def, at(8, 11), null, { sheets: [], devices } as unknown as Project);
    expect(items).toContainEqual({ kind: "short_pin", entityId: "k1", pin: "2", label: "14" });
  });

  // ja: ケースに既にその部品のピンの短絡があれば「この条件を外す」も出る
  it("also offers to remove a short the case already has on that part", () => {
    const short = { kind: "short" as const, target: { entity_id: "f1", pin: "1" } };
    expect(simMenuItems("f1", sheet, resolve, at(1, 10), caseWith([short]))).toContainEqual({ kind: "remove", fault: short });
  });

  // ja: 何も無い所や、電線・部品以外 (接続点など) では何も出さない
  it("offers nothing on empty canvas or on other kinds of entities", () => {
    expect(simMenuItems(null, sheet, resolve, at(50, 50), null)).toEqual([]);
    expect(simMenuItems("j1", sheet, resolve, at(0, 0), null)).toEqual([]);
  });

  // ja: コネクタ接点の上では、ピン番号ではなく極の番号がピンとして選ばれる
  it("picks a connector contact by its pole", () => {
    const contact = { id: "connector_contact", through: true, pins: [{ number: "1", at: { x: -2.5, y: 0 } }, { number: "1", at: { x: 2.5, y: 0 } }] } as unknown as SymbolDef;
    const inst = { ...sym, symbol_id: "connector_contact", value: "5", at: { x: 0, y: 0 } } as unknown as SymbolInstance;
    expect(nearestPin(inst, contact, at(2, 0))).toBe("5");
    expect(nearestPin({ ...inst, value: "" } as SymbolInstance, contact, at(2, 0))).toBe("1");
  });

  // ja: 定義の引けない部品やピンの無い部品では短絡を出さない
  it("offers no pin short for a part without a definition or pins", () => {
    expect(nearestPin(sym, { ...def, pins: [] } as SymbolDef, at(0, 10))).toBeNull();
    expect(simMenuItems("f1", sheet, () => undefined, at(0, 10), null)).toEqual([]);
  });

  const part = (over: object) => ({ id: "x", pins: [], category: "switch", ...over }) as unknown as SymbolDef;
  const kinds = (d: SymbolDef) => simMenuItems("f1", sheet, () => d, at(0, 10), null).map((i) => i.kind);

  // ja: 切り替えられる部品の上では「操作した状態にする」と「開路にする」が出る
  it("offers to operate or open a part that can switch", () => {
    for (const d of [
      part({}),
      part({ category: "relay", id: "relay_contact_no" }),
      part({ category: "user", id: "my_contact" }),
      part({ category: "user", sim: { role: "conductor" } }),
    ]) {
      expect(kinds(d), JSON.stringify(d)).toEqual(["operate", "open_switch"]);
    }
  });

  // ja: ヒューズと遮断器は常に閉じているので、「開路にする」だけが出る
  it("offers only to open a fuse or a breaker", () => {
    for (const d of [
      part({ category: "protection" }),
      part({ category: "protection", id: "fuse" }),
      part({ category: "user", sim: { role: "fuse" } }),
    ]) {
      expect(kinds(d), JSON.stringify(d)).toEqual(["open_switch"]);
    }
  });

  // ja: サーマルリレーのヒータでは、同じ機器の接点が図面にあるときだけ「操作した状態にする」も出る
  it("offers to operate a thermal relay from its heater when one of its contacts is drawn", () => {
    const heaterDef = part({ category: "protection", id: "thermal_overload_3p" });
    const heater = { ...sym, id: "h", symbol_id: "thermal_overload_3p", device: "d1" } as SymbolInstance;
    const contact = { ...sym, id: "c", symbol_id: "thermal_overload_contact_nc", device: "d1" } as SymbolInstance;
    const here = { id: "s", entities: { h: heater } } as unknown as Sheet;
    const on = (c: SymbolInstance) => ({ sheets: [here, { id: "t", entities: { c } }], devices: {} }) as unknown as Project;
    const offered = (project?: Project) => simMenuItems("h", here, () => heaterDef, at(0, 10), null, project).map((i) => i.kind);
    expect(offered(on(contact))).toEqual(["operate", "open_switch"]);
    expect(offered(on({ ...contact, device: "d2" } as SymbolInstance))).toEqual(["open_switch"]);
    expect(offered()).toEqual(["open_switch"]);
  });

  // ja: すでに操作指定があるヒューズでは「操作を解除」が出る
  it("offers to release a fuse the case already operates", () => {
    const c = { ...caseWith([]), operated: ["F1"] };
    const items = simMenuItems("f1", sheet, () => part({ category: "protection" }), at(0, 10), c);
    expect(items.map((i) => i.kind)).toEqual(["release", "open_switch"]);
  });

  // ja: ランプ、コイル、電源、コネクタ接点のように切り替えない部品では出さない
  it("offers neither on parts that do not switch", () => {
    for (const d of [
      part({ category: "output", id: "lamp" }),
      part({ category: "relay", id: "relay_coil" }),
      part({ category: "switch", sim: { role: "source" } }),
      part({ category: "connector", id: "connector_contact", through: true }),
    ]) {
      expect(kinds(d), JSON.stringify(d)).toEqual([]);
    }
  });

  // ja: ケースで操作中、開路中の部品では「操作を解除」「開路を解除」が出る
  it("offers to release or close a part the case already operates or opens", () => {
    const c = { ...caseWith([]), operated: ["F1"], open_switches: ["F1"] };
    expect(simMenuItems("f1", sheet, () => part({}), at(0, 10), c)).toEqual([
      { kind: "release", reference: "F1" },
      { kind: "close_switch", reference: "F1" },
    ]);
  });

  // ja: 参照記号の無い部品では操作も開路も出さない
  it("offers neither on a part without a reference", () => {
    const blank = { id: "s", entities: { f1: { ...sym, reference: "" } } } as unknown as Sheet;
    expect(simMenuItems("f1", blank, () => part({}), at(0, 10), null)).toEqual([]);
  });
});
