// 接続点とネットラベルを置く位置の判定の仕様テスト。
import { describe, expect, it } from "vitest";
import type { Entity, Sheet } from "../ipc";
import { junctionTarget, labelTarget, netLabelAt, wireAt, type PlaceContext } from "./placeTools";

const wire = (id: string, ...xy: [number, number][]): Entity =>
  ({ kind: "wire", id, points: xy.map(([x, y]) => ({ x, y })), color: "red", sq: 0.75 }) as unknown as Entity;
const junction = (id: string, x: number, y: number): Entity => ({ kind: "junction", id, at: { x, y } });
const label = (id: string, x: number, y: number, name = "P24"): Entity => ({ kind: "net_label", id, at: { x, y }, name, rotation: 0 });

function context(entities: Entity[], over: Partial<PlaceContext> = {}): PlaceContext {
  const sheet = { entities: Object.fromEntries(entities.map((e) => [e.id, e])) } as unknown as Sheet;
  return { sheet, visible: () => true, tolerance: 1.25, snap: true, ...over };
}

/** 水平の配線 (y=50) と垂直の配線 (x=60) が (60, 50) で交差する。 */
const cross = [wire("h", [40, 50], [80, 50]), wire("v", [60, 30], [60, 70])];

describe("junction placement", () => {
  // ja: 配線の交差部分の近くをクリックすると、交差の点に接続点を置く
  it("snaps a click near a wire crossing to the crossing point", () => {
    expect(junctionTarget(context(cross), { x: 60.8, y: 50.6 })).toEqual({ at: { x: 60, y: 50 } });
  });

  // ja: 配線の上をクリックすると、配線の上のグリッドに合わせた点に接続点を置く
  it("places a junction on a wire at the nearest grid point along the wire", () => {
    expect(junctionTarget(context(cross), { x: 71.3, y: 50.4 })).toEqual({ at: { x: 72.5, y: 50 } });
  });

  // ja: グリッドから外れた高さの配線でも、接続点は配線の上に置く
  it("keeps the junction on a wire that lies off the grid", () => {
    expect(junctionTarget(context([wire("h", [40, 51], [80, 51])]), { x: 50, y: 50.5 })).toEqual({ at: { x: 50, y: 51 } });
  });

  // ja: グリッドスナップが無効なら、クリックにいちばん近い配線上の点に置く
  it("uses the nearest point of the wire when snapping is off", () => {
    expect(junctionTarget(context(cross, { snap: false }), { x: 71.3, y: 50.4 })).toEqual({ at: { x: 71.3, y: 50 } });
  });

  // ja: 配線のない所には接続点を置かない
  it("refuses a point with no wire", () => {
    expect(junctionTarget(context(cross), { x: 20, y: 20 })).toEqual({ error: "noWire" });
  });

  // ja: すでに接続点がある位置には、重ねて置かない
  it("refuses a second junction on the same point", () => {
    expect(junctionTarget(context([...cross, junction("j", 60, 50)]), { x: 60.4, y: 50.2 })).toEqual({ error: "exists" });
  });

  // ja: 表示していない配線には接続点を置かない
  it("ignores hidden wires", () => {
    expect(junctionTarget(context(cross, { visible: (e) => e.kind !== "wire" }), { x: 60, y: 50 })).toEqual({ error: "noWire" });
  });
});

describe("net label placement", () => {
  const at = (c: PlaceContext, x: number, y: number, pins: { x: number; y: number }[] = []) =>
    labelTarget(c, { x, y }, pins, { x: Math.round(x / 2.5) * 2.5, y: Math.round(y / 2.5) * 2.5 });

  // ja: 配線の端の近くをクリックすると、端の点にラベルを置く
  it("snaps to the end of a wire", () => {
    expect(at(context(cross), 80.9, 50.3)).toEqual({ at: { x: 80, y: 50 }, attached: true });
  });

  // ja: 端子の近くをクリックすると、端子の点にラベルを置く
  it("snaps to a terminal before a wire", () => {
    expect(at(context(cross), 45.4, 50.2, [{ x: 45, y: 50 }])).toEqual({ at: { x: 45, y: 50 }, attached: true });
  });

  // ja: 配線も端子もない所にもラベルを置けるが、接続のないラベルとして扱う
  it("places a label on empty space and marks it as not connected", () => {
    expect(at(context(cross), 20, 20)).toEqual({ at: { x: 20, y: 20 }, attached: false });
  });

  // ja: 接続されていない配線の交差部分には、両方がつながってしまうのでラベルを置かない
  it("refuses a crossing of wires that are not connected", () => {
    expect(at(context(cross), 60.3, 50.2)).toEqual({ error: "crossing" });
  });

  // ja: 接続点のある交差部分には、ラベルを置ける
  it("allows a crossing that already has a junction", () => {
    expect(at(context([...cross, junction("j", 60, 50)]), 60.3, 50.2)).toEqual({ at: { x: 60, y: 50 }, attached: true });
  });

  // ja: 端子の上で配線が交わる所は、接続点がなくても端子でつながっているので、ラベルを置ける
  it("allows a point where wires already meet on a terminal", () => {
    expect(at(context(cross), 60.2, 50.1, [{ x: 60, y: 50 }])).toEqual({ at: { x: 60, y: 50 }, attached: true });
  });

  // ja: 配線を非表示にしていても、配線の上に置いたラベルは接続ありとして扱い、つながっていない交差には置かない
  it("judges the connection with hidden wires too", () => {
    const hidden = { visible: (e: Entity) => e.kind !== "wire" };
    expect(at(context(cross, hidden), 45, 50)).toEqual({ at: { x: 45, y: 50 }, attached: true });
    expect(at(context(cross, hidden), 60, 50)).toEqual({ error: "crossing" });
  });

  // ja: すでにラベルがある位置をクリックすると、そのラベルを返す
  it("returns the label that is already at the point", () => {
    const l = label("l", 45, 50);
    expect(at(context([...cross, l]), 45.2, 50.1)).toEqual({ existing: l });
  });

  // ja: ラベルの文字の上をクリックすると、そのラベルを掴む。文字から離れた配線の上は掴まない
  it("finds a label by its text, not by the wire beside it", () => {
    const c = context([...cross, label("l", 45, 50)]);
    expect(netLabelAt(c, { x: 48, y: 48.5 })?.id).toBe("l");
    expect(netLabelAt(c, { x: 48, y: 50 })).toBeNull();
    expect(netLabelAt(c, { x: 57, y: 48.5 })).toBeNull();
  });

  // ja: 注記文字高を小さくしたシートでは、小さく描かれた文字の範囲だけでラベルを掴む
  it("follows the note height of the sheet when finding a label by its text", () => {
    const c = context([label("l", 45, 50)]);
    expect(netLabelAt(c, { x: 48, y: 47.2 })?.id).toBe("l");
    c.sheet.annotation_text_mm = 1;
    expect(netLabelAt(c, { x: 48, y: 47.2 })).toBeNull();
  });
});

describe("wire lookup", () => {
  // ja: 2本の配線が近いときは、クリックに近い方の配線を選ぶ
  it("returns the wire nearest to the click", () => {
    const c = context([wire("a", [0, 10], [50, 10]), wire("b", [0, 11], [50, 11])]);
    expect(wireAt(c, { x: 20, y: 10.8 })?.id).toBe("b");
    expect(wireAt(c, { x: 20, y: 20 })).toBeNull();
  });
});
