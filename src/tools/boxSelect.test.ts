// 矩形選択 (窓選択 / 交差選択)
import { describe, expect, it } from "vitest";

import type { Entity, Sheet } from "../ipc";
import { boxMode, boxSelect, defaultGeometry, type GeometryOf } from "./boxSelect";

const wire = (id: string, ...xy: [number, number][]) =>
  ({ kind: "wire", id, points: xy.map(([x, y]) => ({ x, y })) }) as unknown as Entity;
const sheetOf = (...es: Entity[]) =>
  ({ entities: Object.fromEntries(es.map((e) => [e.id, e])) }) as unknown as Sheet;
const rectGeometry: GeometryOf = () => ({ rect: { min: { x: 5, y: 5 }, max: { x: 15, y: 15 } } });
const one = sheetOf(wire("a", [0, 0]));
const p = (x: number, y: number) => ({ x, y });

describe("box selection", () => {
  // ja: 左から右へ(または真下へ)ドラッグすると窓選択になる
  it("dragging left to right, or straight down, is a window selection", () => {
    expect(boxMode(p(0, 10), p(5, 0))).toBe("window");
    expect(boxMode(p(3, 0), p(3, 8))).toBe("window");
  });

  // ja: 右から左へドラッグすると交差選択になる
  it("dragging right to left is a crossing selection", () => {
    expect(boxMode(p(5, 0), p(0, 10))).toBe("crossing");
  });

  // ja: 窓選択は枠の中に全部入った配線を選び、半分だけ入った配線は選ばない
  it("a window selection takes a wire fully inside and not one half inside", () => {
    const s = sheetOf(wire("in", [2, 2], [8, 2]), wire("half", [5, 5], [20, 5]));
    expect(boxSelect(s, defaultGeometry, p(0, 0), p(10, 10), "window")).toEqual(["in"]);
  });

  // ja: 交差選択は、端が枠の外にあって枠を通り抜けるだけの配線も選ぶ
  it("a crossing selection takes a wire that only passes through the box", () => {
    const s = sheetOf(wire("through", [-5, 5], [20, 5]), wire("slant", [-2, 5], [5, -2]), wire("away", [-5, 20], [20, 20]));
    expect(boxSelect(s, defaultGeometry, p(10, 10), p(0, 0), "crossing")).toEqual(["through", "slant"]);
  });

  // ja: 交差選択は、枠の角をかすめない斜めの配線は選ばない
  it("a crossing selection skips a slanted wire that misses the corner", () => {
    const s = sheetOf(wire("near", [-5, 4], [4, -5]));
    expect(boxSelect(s, defaultGeometry, p(10, 10), p(0, 0), "crossing")).toEqual([]);
  });

  // ja: 交差選択は、枠と重なる外形の部品を選ぶ
  it("a crossing selection takes an outline that overlaps the box", () => {
    expect(boxSelect(one, rectGeometry, p(10, 10), p(0, 0), "crossing")).toEqual(["a"]);
  });

  // ja: 交差選択は、部品の外形の内側に枠を描いた場合もその部品を選ぶ
  it("a crossing selection takes an outline that surrounds the whole box", () => {
    expect(boxSelect(one, rectGeometry, p(9, 9), p(8, 8), "crossing")).toEqual(["a"]);
  });

  // ja: 窓選択は外形の全体が枠に入ったときだけ部品を選ぶ
  it("a window selection needs the whole outline inside the box", () => {
    expect(boxSelect(one, rectGeometry, p(0, 0), p(10, 10), "window")).toEqual([]);
    expect(boxSelect(one, rectGeometry, p(0, 0), p(20, 20), "window")).toEqual(["a"]);
  });

  // ja: 外形と配線の両方を持つものは、窓選択では両方が入ったときだけ選ぶ
  it("a window selection needs both the lines and the outline inside", () => {
    const g: GeometryOf = () => ({ rect: { min: p(1, 1), max: p(2, 2) }, segments: [[p(2, 2), p(30, 2)]] });
    expect(boxSelect(one, g, p(0, 0), p(10, 10), "window")).toEqual([]);
  });

  // ja: 枠の線上に接しているものは、窓選択では内側とみなす
  it("touching the border counts as inside for a window selection", () => {
    const s = sheetOf(wire("edge", [0, 0], [10, 10]));
    expect(boxSelect(s, defaultGeometry, p(0, 0), p(10, 10), "window")).toEqual(["edge"]);
  });

  // ja: 枠の線に接するだけの配線や外形も、交差選択で選ぶ
  it("touching the border counts for a crossing selection", () => {
    const s = sheetOf(wire("w", [10, -5], [10, 20]));
    expect(boxSelect(s, defaultGeometry, p(10, 10), p(0, 0), "crossing")).toEqual(["w"]);
    expect(boxSelect(one, rectGeometry, p(5, 5), p(0, 0), "crossing")).toEqual(["a"]);
  });

  // ja: 枠の2つの角はどの順番で指定しても同じ結果になる
  it("the two corners can be given in any order", () => {
    const s = sheetOf(wire("in", [2, 2], [8, 8]));
    for (const [a, b] of [[p(0, 0), p(10, 10)], [p(10, 10), p(0, 0)], [p(0, 10), p(10, 0)], [p(10, 0), p(0, 10)]]) {
      expect(boxSelect(s, defaultGeometry, a, b, "window")).toEqual(["in"]);
    }
  });

  // ja: 形状が分からないものや形状が空のものは選ばない
  it("nothing is selected when there is no geometry", () => {
    expect(boxSelect(one, () => null, p(-10, -10), p(10, 10), "window")).toEqual([]);
    expect(boxSelect(one, () => ({}), p(-10, -10), p(10, 10), "window")).toEqual([]);
    expect(boxSelect(one, () => ({ segments: [] }), p(10, 10), p(-10, -10), "crossing")).toEqual([]);
  });
});

describe("default geometry for box selection", () => {
  // ja: 配線は隣り合う点を結ぶ線分になる
  it("a wire becomes the segments between its points", () => {
    expect(defaultGeometry(wire("w", [0, 0], [5, 0], [5, 5]))?.segments).toEqual([
      [p(0, 0), p(5, 0)],
      [p(5, 0), p(5, 5)],
    ]);
  });

  // ja: 点が1つの配線は、その位置の大きさの無い矩形になり、点が無ければ対象外になる
  it("a wire with one point is a spot, and without points it has no geometry", () => {
    expect(defaultGeometry(wire("w", [3, 4]))).toEqual({ rect: { min: p(3, 4), max: p(3, 4) } });
    expect(defaultGeometry(wire("w"))).toBeNull();
  });

  // ja: ジャンクションは置かれた位置の大きさの無い矩形になる
  it("a junction is a spot at its position", () => {
    const j = { kind: "junction", id: "j", at: p(2, 3) } as Entity;
    expect(defaultGeometry(j)).toEqual({ rect: { min: p(2, 3), max: p(2, 3) } });
  });

  // ja: ハーネス囲みは、最後の点から最初の点へ戻る辺も含む
  it("a harness includes the closing edge back to its first point", () => {
    const h = { kind: "harness", id: "h", points: [p(0, 0), p(10, 0), p(10, 10), p(0, 10)] } as unknown as Entity;
    const g = defaultGeometry(h);
    expect(g?.closed).toBe(true);
    expect(g?.segments).toHaveLength(4);
    expect(g?.segments?.[3]).toEqual([p(0, 10), p(0, 0)]);
  });

  // ja: 矩形の図形は、対角線ではなく4辺で判定する
  it("a rectangle shape is judged by its four sides, not its diagonal", () => {
    const r = { kind: "shape", id: "r", shape: "rect", points: [p(0, 0), p(10, 10)] } as unknown as Entity;
    const s = sheetOf(r);
    expect(boxSelect(s, defaultGeometry, p(9, 2), p(11, 1), "crossing")).toEqual(["r"]);
    expect(boxSelect(s, defaultGeometry, p(6, 6), p(4, 4), "crossing")).toEqual([]);
  });

  // ja: 円の図形は、円周の全体が枠に入ったときに窓選択できる
  it("a circle shape is window-selected only when the whole circle is inside", () => {
    const c = { kind: "shape", id: "c", shape: "circle", points: [p(10, 10), p(15, 10)] } as unknown as Entity;
    const s = sheetOf(c);
    expect(boxSelect(s, defaultGeometry, p(4, 4), p(16, 16), "window")).toEqual(["c"]);
    expect(boxSelect(s, defaultGeometry, p(9, 9), p(16, 16), "window")).toEqual([]);
  });

  // ja: 折れ線の図形は、点を順に結ぶ線分になる
  it("a polyline shape becomes the segments between its points without closing", () => {
    const l = { kind: "shape", id: "l", shape: "polyline", points: [p(0, 0), p(5, 0), p(5, 5)] } as unknown as Entity;
    expect(defaultGeometry(l)?.segments).toHaveLength(2);
  });

  // ja: 位置の点を持たないものは対象外になる
  it("an entity without a position point has no geometry", () => {
    const d = { kind: "dimension", id: "d", at: 40 } as unknown as Entity;
    const r = { kind: "din_rail", id: "r", y: 1, x1: 0, x2: 9 } as Entity;
    expect(defaultGeometry(d)).toBeNull();
    expect(defaultGeometry(r)).toBeNull();
  });
});
