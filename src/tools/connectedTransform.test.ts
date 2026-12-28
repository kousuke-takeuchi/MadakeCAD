// 部品の移動・回転・反転に配線を追従させる計画 (connectedTransform) の仕様
import { describe, expect, it } from "vitest";

import { transformLocal } from "../canvas/dynamicSymbol";
import type { Entity, Point, Sheet, SymbolDef, SymbolInstance, Wire } from "../ipc";
import {
  applyPlan,
  planCommands,
  planTransform,
  selectionPivot,
  transformEntity,
  transformPoint,
  type Transform,
} from "./connectedTransform";

const def: SymbolDef = {
  id: "r",
  name: "R",
  name_ja: "抵抗",
  category: "passive",
  ref_prefix: "R",
  primitives: [],
  pins: [
    { number: "1", name: "", at: { x: -5, y: 0 }, dir: "left" },
    { number: "2", name: "", at: { x: 5, y: 0 }, dir: "right" },
  ],
} as unknown as SymbolDef;
const resolve = (_: SymbolInstance) => def;

const sym = (id: string, x: number, y: number, rotation = 0, mirror = false) =>
  ({ kind: "symbol", id, symbol_id: "r", at: { x, y }, rotation, mirror, reference: id, value: "", attrs: {} }) as Entity &
    SymbolInstance;
const pts = (...xy: [number, number][]): Point[] => xy.map(([x, y]) => ({ x, y }));
const wire = (id: string, ...xy: [number, number][]) =>
  ({ kind: "wire", id, points: pts(...xy), color: "red", sq: 0.75, length_m: null, part_no: null, net: "N1" }) as Entity &
    Wire;
const sheetOf = (...es: Entity[]) =>
  ({ entities: Object.fromEntries(es.map((e) => [(e as { id: string }).id, e])) }) as unknown as Sheet;

const move = (dx: number, dy: number): Transform => ({ kind: "translate", dx, dy });
const follow = { follow: true };
const updated = (plan: { updates: Entity[] }, id: string) =>
  plan.updates.find((e) => (e as { id: string }).id === id) as (Entity & Wire) | undefined;
const orthogonal = (ps: Point[]) => ps.slice(1).every((p, i) => p.x === ps[i].x || p.y === ps[i].y);

describe("transforming a point", () => {
  // ja: 移動は点を指定した量だけずらす
  it("shifts a point by the given amount when translating", () => {
    expect(transformPoint({ x: 1, y: 2 }, move(2.5, -5))).toEqual({ x: 3.5, y: -3 });
  });

  // ja: 回転は基準点を中心に、部品の回転角を90度増やすのと同じ向きに点を回す
  it("turns a point by 90 degrees around the pivot", () => {
    expect(transformPoint({ x: 15, y: 10 }, { kind: "rotate", pivot: { x: 10, y: 10 } })).toEqual({ x: 10, y: 15 });
  });

  // ja: 左右反転はXを、上下反転はYを基準点の反対側へ移す
  it("reflects a point left-right or up-down across the pivot", () => {
    const pivot = { x: 10, y: 10 };
    expect(transformPoint({ x: 15, y: 12 }, { kind: "mirror_x", pivot })).toEqual({ x: 5, y: 12 });
    expect(transformPoint({ x: 15, y: 12 }, { kind: "mirror_y", pivot })).toEqual({ x: 15, y: 8 });
  });
});

describe("transforming a part", () => {
  // ja: どの向きと反転の部品を回転・反転しても、すべてのピンは点を同じように変換した位置に来る
  it("keeps every pin exactly where the transform of its old position says", () => {
    const pivot = { x: 30, y: 20 };
    const transforms: Transform[] = [
      { kind: "rotate", pivot },
      { kind: "mirror_x", pivot },
      { kind: "mirror_y", pivot },
    ];
    for (const rotation of [0, 90, 180, 270]) {
      for (const mirror of [false, true]) {
        for (const t of transforms) {
          const before = sym("a", 40, 25, rotation, mirror);
          const after = transformEntity(before, t) as Entity & SymbolInstance;
          for (const local of [...def.pins.map((p) => p.at), { x: 2.5, y: 7.5 }]) {
            const want = transformPoint(transformLocal(local, before), t);
            const got = transformLocal(local, after);
            expect(got.x).toBeCloseTo(want.x, 9);
            expect(got.y).toBeCloseTo(want.y, 9);
          }
        }
      }
    }
  });
});

describe("transforming other entities", () => {
  const pivot = { x: 0, y: 0 };
  const label = { kind: "net_label", id: "n", at: { x: 5, y: 0 }, name: "A", rotation: 0 } as unknown as Entity;

  // ja: ネットラベルは回転すると向きが90度増える
  it("adds 90 degrees to a net label when rotating", () => {
    expect(transformEntity(label, { kind: "rotate", pivot })).toMatchObject({ at: { x: 0, y: 5 }, rotation: 90 });
  });

  // ja: ネットラベルは左右反転で0度と180度が、上下反転で90度と270度が入れ替わる
  it("swaps the direction of a net label when mirroring", () => {
    expect(transformEntity(label, { kind: "mirror_x", pivot })).toMatchObject({ rotation: 180 });
    expect(transformEntity(label, { kind: "mirror_y", pivot })).toMatchObject({ rotation: 0 });
    const up = { ...label, rotation: 90 } as Entity;
    expect(transformEntity(up, { kind: "mirror_y", pivot })).toMatchObject({ rotation: 270 });
  });

  // ja: テキストは回転しても位置だけが変わり、文字の向きは変わらない
  it("moves only the place of a text", () => {
    const text = { kind: "text", id: "t", at: { x: 5, y: 0 }, text: "a", height: 3, rotation: 0 } as unknown as Entity;
    expect(transformEntity(text, { kind: "rotate", pivot })).toMatchObject({ at: { x: 0, y: 5 }, rotation: 0 });
  });

  const rotate: Transform = { kind: "rotate", pivot };
  const mirrorX: Transform = { kind: "mirror_x", pivot };
  const mirrorY: Transform = { kind: "mirror_y", pivot };
  const as = (e: object) => e as unknown as Entity;

  // ja: 図形は、移動・回転・反転のどれでも頂点がそのまま変換される
  it("moves, rotates and mirrors the points of a shape", () => {
    const shape = as({ kind: "shape", id: "s", shape: "line", points: pts([0, 0], [5, 2.5]) });
    expect(transformEntity(shape, move(5, 0))).toMatchObject({ points: pts([5, 0], [10, 2.5]) });
    expect(transformEntity(shape, rotate)).toMatchObject({ points: [{ x: 0, y: 0 }, { x: -2.5, y: 5 }] });
    expect(transformEntity(shape, mirrorX)).toMatchObject({ points: [{ x: 0, y: 0 }, { x: -5, y: 2.5 }] });
    expect(transformEntity(shape, mirrorY)).toMatchObject({ points: [{ x: 0, y: 0 }, { x: 5, y: -2.5 }] });
  });

  // ja: 矩形の図形は、回転すると縦横が入れ替わった矩形になる
  it("turns a rectangle shape into one with its width and height swapped", () => {
    const rect = as({ kind: "shape", id: "s", shape: "rect", points: pts([0, 0], [10, 5]) });
    const next = transformEntity(rect, rotate) as Entity & { points: Point[] };
    const [a, b] = next.points;
    expect(Math.abs(b.x - a.x)).toBe(5);
    expect(Math.abs(b.y - a.y)).toBe(10);
  });

  // ja: 円の図形は、回転しても半径が変わらない
  it("keeps the radius of a circle shape when rotating", () => {
    const circle = as({ kind: "shape", id: "s", shape: "circle", points: pts([5, 0], [10, 0]) });
    const [c, rim] = (transformEntity(circle, rotate) as Entity & { points: Point[] }).points;
    expect(c).toEqual({ x: 0, y: 5 });
    expect(Math.hypot(rim.x - c.x, rim.y - c.y)).toBe(5);
  });

  // ja: ハーネス境界は、回転と反転で頂点が変換され、名前と備考は変わらない
  it("rotates and mirrors a harness boundary and keeps its name", () => {
    const harness = as({ kind: "harness", id: "h", name: "W1", note: "n", points: pts([0, 0], [10, 0], [10, 5], [0, 5]) });
    expect(transformEntity(harness, rotate)).toMatchObject({
      name: "W1",
      note: "n",
      points: [{ x: 0, y: 0 }, { x: 0, y: 10 }, { x: -5, y: 10 }, { x: -5, y: 0 }],
    });
    expect(transformEntity(harness, mirrorX)).toMatchObject({
      points: [{ x: 0, y: 0 }, { x: -10, y: 0 }, { x: -10, y: 5 }, { x: 0, y: 5 }],
    });
  });

  // ja: ケーブルの定義線は、回転と反転で2点が変換され、芯線の割当は変わらない
  it("rotates and mirrors a cable definition line and keeps its cores", () => {
    const cores = [{ core: "1", color: "red", wire: "w1" }];
    const cable = as({ kind: "cable", id: "c", reference: "W1", points: pts([0, 0], [5, 10]), cores });
    expect(transformEntity(cable, rotate)).toMatchObject({ points: [{ x: 0, y: 0 }, { x: -10, y: 5 }], cores });
    expect(transformEntity(cable, mirrorY)).toMatchObject({ points: [{ x: 0, y: 0 }, { x: 5, y: -10 }], cores });
  });

  // ja: 区間ケーブルは、1本線の区間も一緒に回転する
  it("rotates the run of a run cable too", () => {
    const cable = as({ kind: "run_cable", id: "c", points: [], run: pts([0, 0], [10, 0]), cores: [] });
    expect(transformEntity(cable, rotate)).toMatchObject({ run: [{ x: 0, y: 0 }, { x: 0, y: 10 }] });
  });

  // ja: フットプリントは、回転するたびに0度と90度が入れ替わり、占める矩形が基準点のまわりを回る
  it("toggles a footprint between 0 and 90 degrees and turns its rectangle about the pivot", () => {
    const fp = as({ kind: "footprint", id: "f", at: { x: 10, y: 0 }, w: 20, h: 40, rotation: 0, reference: "K1" });
    const once = transformEntity(fp, rotate) as Entity & { at: Point; rotation: number; w: number; h: number };
    // 矩形 (10,0)-(30,40) は (-40,10)-(0,30) へ回る。部品そのものの幅と高さは変えない
    expect(once).toMatchObject({ at: { x: -40, y: 10 }, rotation: 90, w: 20, h: 40 });
    expect(transformEntity(once, rotate)).toMatchObject({ at: { x: -30, y: -40 }, rotation: 0 });
  });

  // ja: フットプリントは、反転しても向きは変わらず、位置だけが基準点の反対側へ移る
  it("mirrors only the place of a footprint", () => {
    const fp = as({ kind: "footprint", id: "f", at: { x: 10, y: 5 }, w: 20, h: 40, rotation: 90, reference: "K1" });
    // 90度の部品が占める矩形は幅40・高さ20
    expect(transformEntity(fp, mirrorX)).toMatchObject({ at: { x: -50, y: 5 }, rotation: 90 });
    expect(transformEntity(fp, mirrorY)).toMatchObject({ at: { x: 10, y: -25 }, rotation: 90 });
  });

  // ja: ダクトと盤枠は、回転すると幅と高さが入れ替わる
  it("swaps the width and height of a duct and an enclosure when rotating", () => {
    for (const kind of ["duct", "panel_outline"]) {
      const box = as({ kind, id: "d", at: { x: 0, y: 0 }, w: 100, h: 20, name: "" });
      expect(transformEntity(box, rotate)).toMatchObject({ at: { x: -20, y: 0 }, w: 20, h: 100 });
      expect(transformEntity(box, mirrorX)).toMatchObject({ at: { x: -100, y: 0 }, w: 100, h: 20 });
    }
  });

  // ja: DINレールは水平にしか置けないので、回転は受け付けない (そのまま残る)
  it("refuses to rotate a DIN rail, which can only be horizontal", () => {
    const rail = as({ kind: "din_rail", id: "r", y: 10, x1: 20, x2: 120 });
    expect(transformEntity(rail, rotate)).toBeNull();
  });

  // ja: DINレールは、左右反転で左右の位置が、上下反転で高さが、基準点の反対側へ移る
  it("mirrors a DIN rail", () => {
    const rail = as({ kind: "din_rail", id: "r", y: 10, x1: 20, x2: 120 });
    expect(transformEntity(rail, mirrorX)).toMatchObject({ y: 10, x1: -120, x2: -20 });
    expect(transformEntity(rail, mirrorY)).toMatchObject({ y: -10, x1: 20, x2: 120 });
  });

  // ja: 単独の銘板は、回転と反転で中心の位置だけが移り、大きさと文字の向きは変わらない
  it("moves the centre of a standalone nameplate and keeps its size", () => {
    const plate = as({ kind: "nameplate", id: "n", footprint: null, at: { x: 10, y: 0 }, w: 30, h: 10, lines: ["A"] });
    // 中心 (25,5) は回転で (-5,25) へ移る
    expect(transformEntity(plate, rotate)).toMatchObject({ at: { x: -20, y: 20 }, w: 30, h: 10 });
    expect(transformEntity(plate, mirrorX)).toMatchObject({ at: { x: -40, y: 0 }, w: 30, h: 10 });
  });

  // ja: 部品に結び付いた銘板は、部品に付いて動くので、回転と反転では変換しない
  it("leaves a nameplate bound to a part alone, because it follows the part", () => {
    const plate = as({ kind: "nameplate", id: "n", footprint: "f", at: { x: 10, y: 0 }, w: 30, h: 10, lines: [] });
    expect(transformEntity(plate, rotate)).toBeNull();
    expect(transformEntity(plate, mirrorX)).toBeNull();
  });

  // ja: 凡例表は、表の大きさが分かれば中心の位置を移し、表の向きは変えない
  it("moves the centre of a legend table when its size is known", () => {
    const legend = as({ kind: "wire_legend", id: "l", at: { x: 10, y: 0 } });
    const boxOf = () => ({ x: 10, y: 0, w: 40, h: 20 });
    // 中心 (30,10) は左右反転で (-30,10) へ移る
    expect(transformEntity(legend, mirrorX, boxOf)).toMatchObject({ at: { x: -50, y: 0 } });
    expect(transformEntity(as({ ...legend, kind: "panel_legend" }), mirrorX, boxOf)).toMatchObject({ at: { x: -50, y: 0 } });
  });

  // ja: 凡例表の大きさが分からないときは、左上の位置を変換する
  it("transforms the corner of a legend table when its size is unknown", () => {
    const legend = as({ kind: "wire_legend", id: "l", at: { x: 10, y: 0 } });
    expect(transformEntity(legend, mirrorX)).toMatchObject({ at: { x: -10, y: 0 } });
  });

  // ja: 寸法線は、回転すると水平と垂直が入れ替わり、寸法線の位置と点の端点も一緒に回る
  it("swaps a dimension between horizontal and vertical when rotating", () => {
    const dim = as({
      kind: "dimension",
      id: "d",
      a: { kind: "point", at: { x: 0, y: 10 } },
      b: { kind: "footprint", id: "f" },
      axis: "horizontal",
      at: 30,
    });
    // 結び付いた部品も一緒に回す場合
    const turned = transformEntity(dim, { kind: "rotate", pivot: { x: 5, y: 5 } }, undefined, new Set(["f"]));
    expect(turned).toMatchObject({
      axis: "vertical",
      at: -20,
      a: { kind: "point", at: { x: 0, y: 0 } },
      b: { kind: "footprint", id: "f" },
    });
    expect(transformEntity(turned!, { kind: "rotate", pivot: { x: 5, y: 5 } }, undefined, new Set(["f"]))).toMatchObject({
      axis: "horizontal",
      at: -20,
    });
  });

  // ja: 寸法線は、寸法線と直角の向きの反転でだけ位置が変わる
  it("mirrors the place of a dimension line only across its own direction", () => {
    const horizontal = as({ kind: "dimension", id: "d", a: { kind: "footprint", id: "f" }, b: { kind: "footprint", id: "g" }, axis: "horizontal", at: 30 });
    const vertical = as({ ...horizontal, axis: "vertical" });
    const p = { x: 10, y: 10 };
    const both = new Set(["f", "g"]); // 結び付いた部品も一緒に反転する場合
    expect(transformEntity(horizontal, { kind: "mirror_x", pivot: p }, undefined, both)).toMatchObject({ at: 30 });
    expect(transformEntity(horizontal, { kind: "mirror_y", pivot: p }, undefined, both)).toMatchObject({ at: -10 });
    expect(transformEntity(vertical, { kind: "mirror_x", pivot: p }, undefined, both)).toMatchObject({ at: -10 });
    expect(transformEntity(vertical, { kind: "mirror_y", pivot: p }, undefined, both)).toMatchObject({ at: 30 });
  });

  // ja: どの種類の要素も、同じ基準点で4回まわすと元の位置と向きへ戻る
  it("returns every kind of entity to where it started after four rotations", () => {
    const samples = [
      as({ kind: "shape", id: "s", shape: "rect", points: pts([0, 0], [10, 5]) }),
      as({ kind: "harness", id: "h", name: "W1", note: "", points: pts([0, 0], [10, 0], [10, 5], [0, 5]) }),
      as({ kind: "cable", id: "c", points: pts([0, 0], [5, 10]), cores: [] }),
      as({ kind: "footprint", id: "f", at: { x: 10, y: 0 }, w: 20, h: 40, rotation: 0 }),
      as({ kind: "duct", id: "d", at: { x: 0, y: 0 }, w: 100, h: 20 }),
      as({ kind: "nameplate", id: "n", footprint: null, at: { x: 10, y: 0 }, w: 30, h: 10 }),
      as({ kind: "dimension", id: "m", a: { kind: "point", at: { x: 0, y: 10 } }, b: { kind: "point", at: { x: 20, y: 10 } }, axis: "horizontal", at: 30 }),
    ];
    const t: Transform = { kind: "rotate", pivot: { x: 7.5, y: 2.5 } };
    for (const sample of samples) {
      let e = sample;
      for (let i = 0; i < 4; i++) e = transformEntity(e, t)!;
      expect(e).toEqual(sample);
    }
  });

  // ja: どの種類の要素も、同じ基準点で2回反転すると元へ戻る
  it("returns every kind of entity to where it started after mirroring twice", () => {
    const samples = [
      as({ kind: "shape", id: "s", shape: "line", points: pts([0, 0], [10, 5]) }),
      as({ kind: "footprint", id: "f", at: { x: 10, y: 0 }, w: 20, h: 40, rotation: 90 }),
      as({ kind: "din_rail", id: "r", y: 10, x1: 20, x2: 120 }),
      as({ kind: "panel_outline", id: "o", at: { x: 0, y: 0 }, w: 100, h: 20, name: "" }),
    ];
    for (const kind of ["mirror_x", "mirror_y"] as const) {
      const t: Transform = { kind, pivot: { x: 7.5, y: 2.5 } };
      for (const sample of samples) expect(transformEntity(transformEntity(sample, t)!, t)).toEqual(sample);
    }
  });
});

describe("choosing the pivot of a selection", () => {
  // ja: 部品を1つだけ選んだときは、その部品の配置点が回転の中心になる
  it("uses the place of the part when only one part is selected", () => {
    expect(selectionPivot(sheetOf(sym("a", 11, 13)), ["a"])).toEqual({ x: 11, y: 13 });
  });

  // ja: 複数を選んで回転するときは、全体を囲む四角の中心が基準になる。中心のままでは点がグリッドから外れる場合だけ、横へ1.25mmずらす
  it("rotates several things about the centre of everything, shifted 1.25 mm sideways only when points would leave the grid", () => {
    const sheet = sheetOf(sym("a", 10, 10), wire("w", [20, 10], [22.5, 25]));
    expect(selectionPivot(sheet, ["a", "w"])).toEqual({ x: 15, y: 17.5 });
  });

  // ja: 反転するときは、全体を囲む四角の中心そのものが基準になる
  it("mirrors about the exact centre of everything", () => {
    const sheet = sheetOf(sym("a", 10, 10), wire("w", [20, 10], [22.5, 25]));
    expect(selectionPivot(sheet, ["a", "w"], undefined, "mirror_x")).toEqual({ x: 16.25, y: 17.5 });
  });

  // ja: キーで反転を2回くり返すと、幅がグリッドの奇数個ぶんの図形やDINレールも元の位置へ戻る (少しずつずれていかない)
  it("brings shapes and rails back after mirroring twice with the pivot the keys use", () => {
    const samples = [
      { kind: "shape", id: "e", shape: "rect", points: pts([10, 10], [12.5, 15]) },
      { kind: "din_rail", id: "e", y: 10, x1: 10, x2: 22.5 },
      { kind: "duct", id: "e", at: { x: 0, y: 0 }, w: 40, h: 22.5 },
    ] as unknown as Entity[];
    for (const kind of ["mirror_x", "mirror_y"] as const) {
      for (const start of samples) {
        let e = start;
        for (let i = 0; i < 2; i++) {
          e = transformEntity(e, { kind, pivot: selectionPivot(sheetOf(e), ["e"], undefined, kind) })!;
        }
        expect(e).toEqual(start);
      }
    }
  });

  // ja: キーで回転を4回くり返すと、縦横がグリッドの奇数個ぶん違う図形やダクトも元の位置へ戻り、途中もグリッドから外れない
  it("brings shapes and ducts back after four rotations with the pivot the keys use, staying on the grid", () => {
    const onGrid = (v: number) => Math.abs(v / 2.5 - Math.round(v / 2.5)) < 1e-9;
    const samples = [
      { kind: "shape", id: "e", shape: "rect", points: pts([0, 0], [5, 2.5]) },
      { kind: "duct", id: "e", at: { x: 0, y: 0 }, w: 40, h: 22.5 },
      { kind: "panel_outline", id: "e", at: { x: 10, y: 20 }, w: 22.5, h: 100, name: "" },
    ] as unknown as Entity[];
    for (const start of samples) {
      let e = start;
      for (let i = 0; i < 4; i++) {
        e = transformEntity(e, { kind: "rotate", pivot: selectionPivot(sheetOf(e), ["e"]) })!;
        const corners = "points" in e ? (e.points as Point[]) : [(e as unknown as { at: Point }).at];
        for (const c of corners) expect(onGrid(c.x) && onGrid(c.y)).toBe(true);
      }
      if ("points" in start) {
        // 図形は点の並びが一巡するので、占める範囲で比べる
        const range = (x: Entity) => {
          const p = (x as unknown as { points: Point[] }).points;
          return [Math.min(p[0].x, p[1].x), Math.min(p[0].y, p[1].y), Math.max(p[0].x, p[1].x), Math.max(p[0].y, p[1].y)];
        };
        expect(range(e)).toEqual(range(start));
      } else expect(e).toEqual(start);
    }
  });

  // ja: 円を1つ選んで反転しても回転しても、円は動かない (円の中心が基準になる)
  it("leaves a single circle where it is when mirrored or rotated", () => {
    const circle = { kind: "shape", id: "c", shape: "circle", points: pts([50, 50], [60, 50]) } as unknown as Entity;
    for (const kind of ["rotate", "mirror_x", "mirror_y"] as const) {
      const pivot = selectionPivot(sheetOf(circle), ["c"], undefined, kind);
      expect(pivot).toEqual({ x: 50, y: 50 });
      const next = transformEntity(circle, { kind, pivot }) as unknown as { points: Point[] };
      expect(next.points[0]).toEqual({ x: 50, y: 50 });
    }
  });

  // ja: 部品に結び付いた銘板は、基準点の計算に数えない (銘板が持つ古い位置に引っ張られない)
  it("ignores a nameplate bound to a part when choosing the pivot", () => {
    const fp = { kind: "footprint", id: "f", at: { x: 200, y: 100 }, w: 20, h: 40, rotation: 0 } as unknown as Entity;
    const plate = { kind: "nameplate", id: "n", at: { x: 0, y: 0 }, w: 20, h: 8, footprint: "f", text: "" } as unknown as Entity;
    expect(selectionPivot(sheetOf(fp, plate), ["f", "n"], undefined, "mirror_x")).toEqual({ x: 210, y: 120 });
  });

  // ja: 部品に結び付いた寸法線だけを選んで回転や反転をしても、寸法線は変わらない (部品が動かないので、測る向きも線の位置もそのまま)
  it("does not rotate or mirror a dimension bound to parts that stay", () => {
    const dim = {
      kind: "dimension", id: "d", axis: "horizontal", at: 100,
      a: { kind: "footprint", id: "f1" }, b: { kind: "footprint", id: "f2" },
    } as unknown as Entity;
    for (const kind of ["rotate", "mirror_x", "mirror_y"] as const) {
      expect(transformEntity(dim, { kind, pivot: { x: 0, y: 0 } })).toBeNull();
      expect(transformEntity(dim, { kind, pivot: { x: 0, y: 0 } }, undefined, new Set(["f1"]))).toBeNull();
    }
  });

  // ja: 寸法線を、結び付いた部品と一緒に選んで回転すると、寸法線も一緒に回る
  it("rotates a dimension together with the parts it is bound to", () => {
    const dim = {
      kind: "dimension", id: "d", axis: "horizontal", at: 100,
      a: { kind: "footprint", id: "f1" }, b: { kind: "footprint", id: "f2" },
    } as unknown as Entity;
    const next = transformEntity(dim, { kind: "rotate", pivot: { x: 50, y: 50 } }, undefined, new Set(["f1", "f2"]));
    expect(next).toMatchObject({ axis: "vertical", at: 0 });
  });

  // ja: 部品に結び付いた寸法線も、移動はできる
  it("still moves a dimension bound to parts", () => {
    const dim = {
      kind: "dimension", id: "d", axis: "horizontal", at: 100,
      a: { kind: "footprint", id: "f1" }, b: { kind: "footprint", id: "f2" },
    } as unknown as Entity;
    expect(transformEntity(dim, move(5, 10))).toMatchObject({ at: 110 });
  });

  // ja: フットプリントを1つだけ選んだときは、その矩形の中心が回転の中心になる (その場で回る)
  it("turns a single footprint about the centre of its rectangle", () => {
    const fp = { kind: "footprint", id: "f", at: { x: 10, y: 0 }, w: 21, h: 40, rotation: 0 } as unknown as Entity;
    expect(selectionPivot(sheetOf(fp), ["f"])).toEqual({ x: 20.5, y: 20 });
  });

  // ja: フットプリントを1つだけ選んで4回まわすと、元の位置へ戻る
  it("brings a single footprint back after four rotations about its own centre", () => {
    const start = { kind: "footprint", id: "f", at: { x: 10, y: 0 }, w: 21, h: 40, rotation: 0 } as unknown as Entity;
    let e = start;
    for (let i = 0; i < 4; i++) {
      e = transformEntity(e, { kind: "rotate", pivot: selectionPivot(sheetOf(e), ["f"]) })!;
    }
    expect(e).toEqual(start);
  });

  // ja: 図形・ハーネス・ケーブルだけを選んだときも、選んだもの全体の中心が回転の中心になる
  it("uses the centre of shapes, harnesses and cables when only those are selected", () => {
    const shape = { kind: "shape", id: "s", shape: "rect", points: pts([0, 0], [10, 20]) } as unknown as Entity;
    const cable = { kind: "cable", id: "c", points: pts([20, 0], [30, 20]), cores: [] } as unknown as Entity;
    expect(selectionPivot(sheetOf(shape), ["s"])).toEqual({ x: 5, y: 10 });
    expect(selectionPivot(sheetOf(shape, cable), ["s", "c"])).toEqual({ x: 15, y: 10 });
  });

  // ja: 盤の要素を複数選んだときは、占める矩形全体の中心をグリッドに合わせた点が中心になる
  it("uses the centre of the rectangles of several panel elements", () => {
    const fp = { kind: "footprint", id: "f", at: { x: 0, y: 0 }, w: 20, h: 40, rotation: 0 } as unknown as Entity;
    const rail = { kind: "din_rail", id: "r", y: 60, x1: 0, x2: 100 } as unknown as Entity;
    expect(selectionPivot(sheetOf(fp, rail), ["f", "r"])).toEqual({ x: 50, y: 30 });
  });

  // ja: 何も選んでいないときは原点を返す
  it("returns the origin for an empty selection", () => {
    expect(selectionPivot(sheetOf(), [])).toEqual({ x: 0, y: 0 });
  });
});

describe("wires following a moved part", () => {
  // 部品aのピンは (15,20) と (25,20)。配線は右ピンから右へ
  const a = sym("a", 20, 20);

  // ja: 配線に沿って部品を動かすと、水平な配線は2点のまま長さが変わる
  it("lengthens or shortens a straight wire when the part moves along it", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 20], [40, 20])), resolve, ["a"], move(-5, 0), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([20, 20], [40, 20]));
  });

  // ja: 配線と直角に部品を動かすと、両端が水平に出るZ形に折れ、反対側の端は動かない
  it("bends a straight wire into a Z shape when the part moves sideways", () => {
    const plan = planTransform(sheetOf(a, wire("w", [40, 20], [25, 20])), resolve, ["a"], move(0, 10), follow);
    const points = updated(plan, "w")!.points;
    expect(points).toEqual(pts([40, 20], [32.5, 20], [32.5, 30], [25, 30]));
    expect(orthogonal(points)).toBe(true);
  });

  // ja: L字の配線は、部品を動かすと曲がり角が滑って3点のまま追従する
  it("slides the corner of an L-shaped wire", () => {
    const sheet = sheetOf(a, wire("w", [40, 40], [40, 20], [25, 20]));
    const plan = planTransform(sheet, resolve, ["a"], move(0, 5), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([40, 40], [40, 25], [25, 25]));
  });

  // ja: 縦の区間で終わる配線を横に動かすと、縦に出るZ形になる
  it("bends a vertical wire into a Z shape with vertical exits", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 40], [25, 20])), resolve, ["a"], move(5, 0), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([25, 40], [25, 30], [30, 30], [30, 20]));
  });

  // ja: 始点がピンにつながる配線は、点の並び順を保ったまま追従する
  it("keeps the direction of a wire attached by its first point", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 20], [40, 20])), resolve, ["a"], move(0, 10), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([25, 30], [32.5, 30], [32.5, 20], [40, 20]));
    expect(plan.changedWires).toEqual([{ id: "w", points: updated(plan, "w")!.points }]);
  });

  // ja: 追従する配線は色や線径などの属性を保つ
  it("keeps the other fields of a following wire", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 20], [40, 20])), resolve, ["a"], move(5, 0), follow);
    expect(updated(plan, "w")).toMatchObject({ color: "red", sq: 0.75, net: "N1" });
  });

  // ja: 斜めの区間で終わる配線は、端の点を新しいピン位置に差し替える
  it("moves the end of a diagonal wire straight to the new pin place", () => {
    const plan = planTransform(sheetOf(a, wire("w", [40, 30], [25, 20])), resolve, ["a"], move(0, -5), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([40, 30], [25, 15]));
  });

  // ja: 端が反対側の端に重なる移動では、配線は2点のまま残る
  it("keeps two points when the moved end lands on the far end", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 20], [40, 20])), resolve, ["a"], move(15, 0), follow);
    expect(updated(plan, "w")?.points).toEqual(pts([40, 20], [40, 20]));
  });

  // ja: 両端が選んだ部品につながる配線は、形を変えずにまとめて移動する
  it("moves a wire between two selected parts rigidly", () => {
    const sheet = sheetOf(a, sym("b", 50, 20), wire("w", [25, 20], [45, 20]));
    const plan = planTransform(sheet, resolve, ["a", "b"], move(0, 5), follow);
    expect(plan.rigidIds).toEqual(["a", "b", "w"]);
    expect(plan.updates).toEqual([]);
    expect(plan.changedWires).toEqual([{ id: "w", points: pts([25, 25], [45, 25]) }]);
  });

  // ja: 選んだ配線は移動対象にそのまま含まれる
  it("lists a selected wire among the rigidly moved ids", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20]));
    const plan = planTransform(sheet, resolve, ["a", "w"], move(5, 5), follow);
    expect(plan.rigidIds).toEqual(["a", "w"]);
    expect(plan.changedWires).toEqual([{ id: "w", points: pts([30, 25], [45, 25]) }]);
    expect(plan.updates).toEqual([]);
  });

  // ja: 追従を切ると、選んでいない配線は変わらない
  it("leaves wires alone when following is turned off", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20]));
    const plan = planTransform(sheet, resolve, ["a"], move(0, 10), { follow: false });
    expect(plan.updates).toEqual([]);
    expect(plan.changedWires).toEqual([]);
  });

  // ja: ピンにつながっていない配線は変わらない
  it("does not touch wires that are not on a pin", () => {
    const sheet = sheetOf(a, wire("w", [25, 22.5], [40, 22.5]));
    const plan = planTransform(sheet, resolve, ["a"], move(0, 10), follow);
    expect(plan.updates).toEqual([]);
    expect(plan.changedWires).toEqual([]);
  });

  // ja: 動きがゼロのときは配線を書き換えない
  it("changes no wire when the movement is zero", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20]));
    expect(planTransform(sheet, resolve, ["a"], move(0, 0), follow).changedWires).toEqual([]);
  });
});

describe("wires following a part at a shared connection", () => {
  // ja: 部品のピンに配線が2本つながっているとき、部品を動かしても2本とも元の接続位置を通ったまま、片方がピンまで伸びる (配線どうしの接続が切れない)
  it("keeps both wires through the old connection place when two wires meet on the moved pin", () => {
    const sheet = sheetOf(sym("a", 20, 20), wire("w1", [25, 20], [40, 20]), wire("w2", [25, 20], [25, 40]));
    const plan = planTransform(sheet, resolve, ["a"], move(0, -10), follow);
    const all = [updated(plan, "w1"), updated(plan, "w2")].filter((w) => !!w);
    // 伸びるのは1本だけ。その配線は元の接続位置 (25,20) を通り、新しいピン (25,10) で終わる
    expect(all).toHaveLength(1);
    const grown = all[0]!;
    expect(grown.points.some((p) => p.x === 25 && p.y === 20)).toBe(true);
    const ends = [grown.points[0], grown.points[grown.points.length - 1]];
    expect(ends.some((p) => p.x === 25 && p.y === 10)).toBe(true);
    expect(orthogonal(grown.points)).toBe(true);
  });

  // ja: ピンの位置に接続点があるときも、配線は元の接続位置を通ったままピンまで伸びる
  it("keeps the wire through a junction that sits on the moved pin", () => {
    const junction = { kind: "junction", id: "j", at: { x: 25, y: 20 } } as Entity;
    const sheet = sheetOf(sym("a", 20, 20), wire("w1", [25, 20], [40, 20]), wire("w2", [25, 0], [25, 40]), junction);
    const plan = planTransform(sheet, resolve, ["a"], move(-10, 0), follow);
    const grown = updated(plan, "w1")!;
    // まっすぐ伸びるので曲がり角は増えないが、線は元の接続位置 (25,20) の上を通っている
    expect(grown.points).toEqual(pts([15, 20], [40, 20]));
  });
});

describe("wires following a rotated or mirrored part", () => {
  const a = sym("a", 20, 20);
  const pivot = { x: 20, y: 20 };

  // ja: 部品を回転すると配線の端は回転後のピンに乗り、すべての区間は水平か垂直のままになる
  it("keeps the wire on the rotated pin with only horizontal and vertical segments", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20]));
    const plan = planTransform(sheet, resolve, ["a"], { kind: "rotate", pivot }, follow);
    const points = updated(plan, "w")!.points;
    expect(points[0]).toEqual({ x: 20, y: 25 });
    expect(points[points.length - 1]).toEqual({ x: 40, y: 20 });
    expect(orthogonal(points)).toBe(true);
    expect(plan.rigidIds).toEqual([]);
    expect(updated(plan, "a")).toMatchObject({ rotation: 90 });
  });

  // ja: 部品を左右反転すると配線の端は反転後のピンに乗り、すべての区間は水平か垂直のままになる
  it("keeps the wire on the mirrored pin with only horizontal and vertical segments", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20], [40, 30]));
    const plan = planTransform(sheet, resolve, ["a"], { kind: "mirror_x", pivot }, follow);
    const points = updated(plan, "w")!.points;
    expect(points[0]).toEqual({ x: 15, y: 20 });
    expect(points[points.length - 1]).toEqual({ x: 40, y: 30 });
    expect(orthogonal(points)).toBe(true);
  });

  // ja: 両端が同じ部品につながる配線は、部品と一緒に回転する
  it("rotates a wire whose both ends are on the selected part", () => {
    const sheet = sheetOf(a, wire("w", [15, 20], [15, 10], [25, 10], [25, 20]));
    const plan = planTransform(sheet, resolve, ["a"], { kind: "rotate", pivot }, follow);
    expect(updated(plan, "w")?.points).toEqual(pts([20, 15], [30, 15], [30, 25], [20, 25]));
  });
});

describe("following wires never touch another pin of the turned part", () => {
  const touches = (ps: Point[], q: Point) =>
    ps.slice(1).some((b, i) => {
      const a = ps[i];
      const inX = q.x >= Math.min(a.x, b.x) - 1e-6 && q.x <= Math.max(a.x, b.x) + 1e-6;
      const inY = q.y >= Math.min(a.y, b.y) - 1e-6 && q.y <= Math.max(a.y, b.y) + 1e-6;
      return inX && inY && (Math.abs(a.x - b.x) < 1e-6 || Math.abs(a.y - b.y) < 1e-6);
    });

  // ja: 部品を左右に反転すると、左のピンにつながっていた配線は部品をよけて反対側へ回り込む (もう一方のピンには触れないので、部品が短絡しない)
  it("routes the wire around the part when a mirror moves its pin to the far side, without touching the other pin", () => {
    const sheet = sheetOf(sym("a", 20, 20), wire("w", [0, 20], [15, 20]));
    const plan = planTransform(sheet, resolve, ["a"], { kind: "mirror_x", pivot: { x: 20, y: 20 } }, follow);
    const w = updated(plan, "w")!;
    // 反転後: ピン1は (25,20)、ピン2は (15,20)
    expect(w.points[w.points.length - 1]).toEqual({ x: 25, y: 20 });
    expect(w.points[0]).toEqual({ x: 0, y: 20 });
    expect(touches(w.points, { x: 15, y: 20 })).toBe(false);
    expect(orthogonal(w.points)).toBe(true);
  });

  // ja: 部品を90度回しても、追従した配線はもう一方のピンに触れない
  it("keeps the following wire off the other pin after a 90 degree turn", () => {
    const sheet = sheetOf(sym("a", 20, 20), wire("w", [20, 0], [15, 0], [15, 20]));
    const plan = planTransform(sheet, resolve, ["a"], { kind: "rotate", pivot: { x: 20, y: 20 } }, follow);
    const w = updated(plan, "w")!;
    // 回転後: ピン1は (20,15)、ピン2は (20,25)
    expect(w.points[w.points.length - 1]).toEqual({ x: 20, y: 15 });
    expect(touches(w.points, { x: 20, y: 25 })).toBe(false);
    expect(orthogonal(w.points)).toBe(true);
  });

  // ja: 配線が別のピンに触れない普通の移動では、回り込まずに最短の形のまま追従する
  it("keeps the plain shortest shape when no other pin is in the way", () => {
    const sheet = sheetOf(sym("a", 20, 20), wire("w", [0, 20], [15, 20]));
    const plan = planTransform(sheet, resolve, ["a"], move(5, 0), follow);
    expect(updated(plan, "w")!.points).toEqual(pts([0, 20], [20, 20]));
  });
});

describe("following wires keep what was connected along them", () => {
  const junction = (id: string, x: number, y: number) => ({ kind: "junction", id, at: { x, y } }) as Entity;
  const label = (id: string, x: number, y: number) =>
    ({ kind: "net_label", id, at: { x, y }, rotation: 0, name: "P24" }) as unknown as Entity;
  const on = (ps: Point[], q: Point) =>
    ps.slice(1).some((b, i) => {
      const a = ps[i];
      const inX = q.x >= Math.min(a.x, b.x) - 1e-6 && q.x <= Math.max(a.x, b.x) + 1e-6;
      const inY = q.y >= Math.min(a.y, b.y) - 1e-6 && q.y <= Math.max(a.y, b.y) + 1e-6;
      return inX && inY && (Math.abs(a.x - b.x) < 1e-6 || Math.abs(a.y - b.y) < 1e-6);
    });

  // ja: 配線の途中に別の配線が接続点でつながっているとき、部品を動かしても追従した配線はその接続点を通ったままになる (分岐が外れない)
  it("still passes through a junction on its middle after the part moves", () => {
    const sheet = sheetOf(
      sym("a", 45, 20),
      wire("w", [0, 0], [0, 20], [40, 20]),
      wire("b", [20, 40], [20, 20]),
      junction("j", 20, 20),
    );
    const w = updated(planTransform(sheet, resolve, ["a"], move(0, 2.5), follow), "w")!;
    expect(w.points[w.points.length - 1]).toEqual({ x: 40, y: 22.5 });
    expect(on(w.points, { x: 20, y: 20 })).toBe(true);
    expect(orthogonal(w.points)).toBe(true);
  });

  // ja: 配線の途中に置いたネットラベルも、部品を動かしたあと配線の上に残る (ネット名が消えない)
  it("still passes under a net label placed on its middle", () => {
    const sheet = sheetOf(sym("a", 45, 20), wire("w", [0, 0], [0, 20], [40, 20]), label("n", 20, 20));
    const w = updated(planTransform(sheet, resolve, ["a"], move(0, 2.5), follow), "w")!;
    expect(w.points[w.points.length - 1]).toEqual({ x: 40, y: 22.5 });
    expect(on(w.points, { x: 20, y: 20 })).toBe(true);
  });

  // ja: 追従した配線は、近くにある別の部品のピンの上を通らない (つないでいない部品とつながらない)
  it("does not run over a pin of a neighbouring part", () => {
    const sheet = sheetOf(sym("a", 45, 20), sym("b", 30, 22.5), wire("w", [30, 20], [40, 20]));
    const w = updated(planTransform(sheet, resolve, ["a"], move(0, 2.5), follow), "w")!;
    expect(w.points[0]).toEqual({ x: 30, y: 20 });
    expect(w.points[w.points.length - 1]).toEqual({ x: 40, y: 22.5 });
    expect(on(w.points, { x: 35, y: 22.5 })).toBe(false);
    expect(on(w.points, { x: 25, y: 22.5 })).toBe(false);
  });

  // ja: 選んだ2つの部品の間の配線は形を変えずに一緒に動き、その配線から分岐した配線と接続点も付いていく
  it("carries a wire between two moved parts together with the junction and the branch on it", () => {
    const sheet = sheetOf(
      sym("a", 20, 20),
      sym("b", 40, 20),
      wire("w", [25, 20], [35, 20]),
      wire("t", [30, 20], [30, 40]),
      junction("j", 30, 20),
    );
    const plan = planTransform(sheet, resolve, ["a", "b"], move(0, 5), follow);
    expect([...plan.rigidIds].sort()).toEqual(["a", "b", "j", "w"]);
    expect(updated(plan, "t")!.points).toEqual(pts([30, 25], [30, 40]));
  });

  // ja: ピン同士が重なった位置に残っている長さの無い配線は、片方の部品を離すとその間をつなぐ配線に戻る
  it("stretches a zero-length wire between two touching pins when one part moves away", () => {
    const sheet = sheetOf(sym("a", 20, 20), sym("b", 30, 20), wire("d", [25, 20], [25, 20]));
    const plan = planTransform(sheet, resolve, ["b"], move(5, 0), follow);
    expect(plan.rigidIds).toEqual(["b"]);
    expect(updated(plan, "d")!.points).toEqual(pts([25, 20], [30, 20]));
  });
});

describe("what belongs to the moved parts and what stays", () => {
  const onPath = (p: Point, ps: Point[]) =>
    ps.slice(1).some((b, i) => {
      const a = ps[i];
      return (a.x === b.x && p.x === a.x && (p.y - a.y) * (p.y - b.y) <= 0) || (a.y === b.y && p.y === a.y && (p.x - a.x) * (p.x - b.x) <= 0);
    });
  const pathOf = (plan: { changedWires: { id: string; points: Point[] }[] }, sheet: Sheet, id: string) =>
    plan.changedWires.find((w) => w.id === id)?.points ?? (sheet.entities[id] as Wire).points;
  const junction = (id: string, x: number, y: number) => ({ kind: "junction", id, at: { x, y } }) as Entity;
  const star = () => [
    sym("a", 20, 20),
    sym("b", 40, 20),
    wire("w1", [25, 20], [25, 40], [30, 40]),
    wire("w2", [35, 20], [35, 40], [30, 40]),
    wire("w3", [45, 20], [45, 50], [30, 50], [30, 40]),
    junction("j", 30, 40),
  ];

  // ja: 動かす部品のピンだけを結ぶ分かれ目 (スター結線の中性点など) は、配線と接続点ごと一緒に動く
  it("moves a star point that joins only pins of the moved parts, with its wires and its junction", () => {
    const plan = planTransform(sheetOf(...star()), resolve, ["a", "b"], move(20, 0), follow);
    expect([...plan.rigidIds].sort()).toEqual(["a", "b", "j", "w1", "w2", "w3"]);
    expect(plan.updates).toEqual([]);
  });

  // ja: 分かれ目に動かさない部品もつながっているときは、分かれ目は元の位置に残り、配線が伸びる
  it("leaves a star point where it is when a part that stays is joined to it too", () => {
    const sheet = sheetOf(...star(), sym("c", 35, 60), wire("w4", [30, 60], [30, 50]), junction("k", 30, 50));
    const plan = planTransform(sheet, resolve, ["a", "b"], move(20, 0), follow);
    expect(plan.rigidIds).toEqual(["a", "b"]);
    expect(plan.stale).toEqual([]);
    for (const id of ["w1", "w2", "w3"]) expect(onPath({ x: 30, y: 40 }, pathOf(plan, sheet, id))).toBe(true);
  });

  // ja: 分かれ目を一緒に動かすと別の配線の端に重なるときは、分かれ目は元の位置に残る (別のネットとつながらない)
  it("leaves a star point where it is when moving it would touch another net", () => {
    const sheet = sheetOf(...star(), wire("x", [50, 40], [80, 40]));
    const plan = planTransform(sheet, resolve, ["a", "b"], move(20, 0), follow);
    expect(plan.rigidIds).toEqual(["a", "b"]);
    for (const id of ["w1", "w2", "w3"]) expect(onPath({ x: 50, y: 40 }, pathOf(plan, sheet, id))).toBe(false);
  });

  // ja: 動かす2つの部品の間の配線が、動いた先で動かない部品のピンの上を通るときは、そのピンを避けて曲がる
  it("bends a wire between two moved parts around a pin of a part that stays", () => {
    const sheet = sheetOf(sym("a", 20, 20), sym("b", 80, 20), wire("w", [25, 20], [75, 20]), sym("c", 55, 40), wire("x", [60, 40], [60, 60]));
    const path = pathOf(planTransform(sheet, resolve, ["a", "b"], move(0, 20), follow), sheet, "w");
    expect([path[0], path[path.length - 1]]).toEqual(pts([25, 40], [75, 40]));
    expect(orthogonal(path)).toBe(true);
    expect([onPath({ x: 50, y: 40 }, path), onPath({ x: 60, y: 40 }, path)]).toEqual([false, false]);
  });

  // ja: 部品と一緒に選んだ配線でも、動かない部品につながっている端は外れない。配線を選んでいないときと同じ形になる
  it("keeps a selected wire on the pin of a part that stays", () => {
    const sheet = sheetOf(sym("a", 20, 20), sym("b", 80, 20), wire("w", [25, 20], [75, 20]));
    const plan = planTransform(sheet, resolve, ["a", "w"], move(0, 10), follow);
    expect(plan.rigidIds).toEqual(["a"]);
    expect(plan.changedWires).toEqual(planTransform(sheet, resolve, ["a"], move(0, 10), follow).changedWires);
    const path = pathOf(plan, sheet, "w");
    expect([path[0], path[path.length - 1]]).toEqual(pts([25, 30], [75, 20]));
  });

  // ja: 配線を追従させない移動 (Alt) と、配線だけを選んだ移動では、選んだ配線はそのままの形で動く
  it("moves a selected wire as it is without following or without a part", () => {
    const sheet = sheetOf(sym("a", 20, 20), sym("b", 80, 20), wire("w", [25, 20], [75, 20]));
    expect(planTransform(sheet, resolve, ["a", "w"], move(0, 10), { follow: false }).rigidIds).toEqual(["a", "w"]);
    expect(planTransform(sheet, resolve, ["w"], move(0, 10), follow).rigidIds).toEqual(["w"]);
  });

  // ja: ピンに直接置いたネットラベルは、部品と一緒に動く。同じピンに配線もあるときは、ラベルは配線の上に残る
  it("moves a net label placed directly on a pin with the part, unless a wire holds it", () => {
    const label = { kind: "net_label", id: "n", at: { x: 25, y: 20 }, name: "P24", rotation: 0 } as unknown as Entity;
    const alone = sheetOf(sym("a", 20, 20), label);
    expect(planTransform(alone, resolve, ["a"], move(10, 0), follow).rigidIds).toEqual(["a", "n"]);
    expect(planTransform(alone, resolve, ["a"], move(10, 0), { follow: false }).rigidIds).toEqual(["a"]);
    const wired = sheetOf(sym("a", 20, 20), label, wire("w", [25, 20], [25, 60]));
    const plan = planTransform(wired, resolve, ["a"], move(10, 0), follow);
    expect(plan.rigidIds).toEqual(["a"]);
    expect(onPath({ x: 25, y: 20 }, pathOf(plan, wired, "w"))).toBe(true);
  });

  // ja: 動かす2つの部品の間の配線の途中に、動かない部品のピン (コネクタの接点など) が載っているときは、そのピンとの接続が残る
  it("keeps a pin that stays on the middle of a wire between two moved parts connected", () => {
    const sheet = sheetOf(sym("a", 20, 20), sym("b", 80, 20), wire("w", [25, 20], [75, 20]), sym("c", 55, 20));
    const plan = planTransform(sheet, resolve, ["a", "b"], move(0, 10), follow);
    const path = pathOf(plan, sheet, "w");
    expect(onPath({ x: 50, y: 20 }, path)).toBe(true);
    expect([path[0], path[path.length - 1]]).toEqual(pts([25, 30], [75, 30]));
  });
});

describe("the sheet after a plan", () => {
  // ja: 計画を当てたあとのシートでは、一緒に動かしたものは新しい位置に、形を変えた配線は新しい形になっている (元のシートは変わらない)
  it("shows moved entities at their new place and reshaped wires in their new shape without changing the original", () => {
    const j = { kind: "junction", id: "j", at: { x: 15, y: 20 } } as Entity;
    const sheet = sheetOf(sym("a", 20, 20), wire("w", [0, 20], [15, 20]), j);
    const t = move(0, 5);
    const plan = planTransform(sheet, resolve, ["a", "j"], t, follow);
    const after = applyPlan(sheet, plan, t);
    expect((after.entities.a as Entity & SymbolInstance).at).toEqual({ x: 20, y: 25 });
    expect((after.entities.j as { at: Point }).at).toEqual({ x: 15, y: 25 });
    expect((after.entities.w as Entity & Wire).points).toEqual(updated(plan, "w")!.points);
    expect((sheet.entities.j as { at: Point }).at).toEqual({ x: 15, y: 20 });
  });
});

describe("the result of a plan", () => {
  const a = sym("a", 20, 20);
  const b = sym("b", 60, 20);

  // ja: 変更後のピン位置には、動いた部品と動かない部品の両方のピンが含まれる
  it("reports the pin places of every part after the edit", () => {
    const plan = planTransform(sheetOf(a, b), resolve, ["a"], move(0, 10), follow);
    expect(plan.pinsAfter).toEqual(pts([15, 30], [25, 30], [55, 20], [65, 20]));
  });

  // ja: 定義が見つからない部品のピンは数えない
  it("skips the pins of a part whose definition is unknown", () => {
    const plan = planTransform(sheetOf(a), () => undefined, ["a"], move(0, 10), follow);
    expect(plan.pinsAfter).toEqual([]);
  });

  // ja: 計画を立てても元の図面は書き換わらない
  it("does not modify the sheet", () => {
    const sheet = sheetOf(a, wire("w", [25, 20], [40, 20]));
    const snapshot = structuredClone(sheet);
    planTransform(sheet, resolve, ["a"], move(5, 10), follow);
    planTransform(sheet, resolve, ["a", "w"], { kind: "rotate", pivot: { x: 0, y: 0 } }, follow);
    expect(sheet).toEqual(snapshot);
  });

  // ja: 移動の命令は、まとめて移動する命令の後に配線の書き換えが続く
  it("emits one move command followed by the wire updates", () => {
    const plan = planTransform(sheetOf(a, wire("w", [25, 20], [40, 20])), resolve, ["a"], move(5, 0), follow);
    expect(planCommands("s", plan, move(5, 0))).toEqual([
      { type: "move_entities", sheet_id: "s", ids: ["a"], dx: 5, dy: 0 },
      { type: "update_entity", sheet_id: "s", entity: plan.updates[0] },
    ]);
  });

  // ja: 回転の命令は書き換えだけで、移動の命令は出ない
  it("emits only update commands for a rotation", () => {
    const t: Transform = { kind: "rotate", pivot: { x: 20, y: 20 } };
    const plan = planTransform(sheetOf(a), resolve, ["a"], t, follow);
    expect(planCommands("s", plan, t)).toEqual([{ type: "update_entity", sheet_id: "s", entity: plan.updates[0] }]);
  });
});

describe("a bundle of wires following a part", () => {
  type Side = "up" | "down" | "left" | "right";
  const out = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] } as const;
  /** `side`側に5mm間隔で`count`本のピンが並ぶ部品。 */
  const comb = (count: number, side: Side): SymbolDef => {
    const [ox, oy] = out[side];
    const pins = Array.from({ length: count }, (_, i) => ({
      number: String(i),
      name: "",
      at: { x: ox * 10 + Math.abs(oy) * i * 5, y: oy * 10 + Math.abs(ox) * i * 5 },
      dir: side,
    }));
    return { ...def, pins };
  };
  /** 部品 S (100,100) と、ピンから外へ`length`だけ伸びる配線。 */
  const bundle = (d: SymbolDef, length: number) =>
    d.pins.map((pin, i) => {
      const [ox, oy] = out[pin.dir as Side];
      const [x, y] = [100 + pin.at.x, 100 + pin.at.y];
      return wire(`w${String(i).padStart(3, "0")}`, [x, y], [x + ox * length, y + oy * length]);
    });
  /** 2本の線が触れているか、グリッド1つ分より近くに並んでいるか。 */
  const meets = (a: Point[], b: Point[]) => {
    const segs = (ps: Point[]) => ps.slice(1).map((q, i) => [ps[i], q] as const);
    return segs(a).some(([p, q]) =>
      segs(b).some(([r, s]) => {
        const gap = (axis: "x" | "y") =>
          Math.max(Math.min(p[axis], q[axis]), Math.min(r[axis], s[axis])) - Math.min(Math.max(p[axis], q[axis]), Math.max(r[axis], s[axis]));
        return Math.max(gap("x"), gap("y")) < 2.49;
      }),
    );
  };
  const separate = (paths: Point[][]) => {
    paths.forEach((a, i) => {
      expect(orthogonal(a)).toBe(true);
      for (const b of paths.slice(i + 1)) expect(meets(a, b)).toBe(false);
    });
  };

  // ja: 部品から並んで出ている配線は、部品を横へ動かすと1本ずつ違う位置で曲がり、互いに重ならず、交差もしない。上下左右のどの側でも同じ
  it("turns the wires of a bundle at different places on all four sides, without overlaps or crossings", () => {
    for (const side of ["up", "down", "left", "right"] as const) {
      const d = comb(3, side);
      const sheet = sheetOf(sym("S", 100, 100), ...bundle(d, 60));
      for (const by of [22.5, -22.5, 5, -7.5]) {
        const vertical = side === "up" || side === "down";
        const plan = planTransform(sheet, () => d, ["S"], vertical ? move(by, 0) : move(0, by), follow);
        const paths = plan.changedWires.map((w) => w.points);
        expect(paths.map((p) => p.length)).toEqual([4, 4, 4]);
        separate(paths);
      }
    }
  });

  // ja: 向きをそろえる操作で2つの部品がそれぞれの位置で回っても、つながった配線は互いに重ならない
  it("keeps the wires apart when two parts are each turned in place", () => {
    const d = comb(3, "down");
    const sheet = sheetOf(
      sym("A", 100, 100),
      sym("B", 100, 200, 180),
      ...[0, 1, 2].map((i) => wire(`w${i}`, [100 + i * 5, 110], [100 + i * 5, 150], [100 - i * 5, 150], [100 - i * 5, 190])),
    );
    const turns = new Map<string, Transform>([
      ["A", { kind: "rotate", pivot: { x: 100, y: 100 }, turns: 1 }],
      ["B", { kind: "rotate", pivot: { x: 100, y: 200 }, turns: 3 }],
    ]);
    const plan = planTransform(sheet, () => d, ["A", "B"], turns, follow);
    expect(plan.changedWires).toHaveLength(3);
    for (const { id, points } of plan.changedWires) {
      const i = Number(id.slice(1));
      expect(points[0]).toEqual(transformPoint({ x: 100 + i * 5, y: 110 }, turns.get("A")!));
      expect(points[points.length - 1]).toEqual(transformPoint({ x: 100 - i * 5, y: 190 }, turns.get("B")!));
      expect(orthogonal(points)).toBe(true);
    }
  });

  // ja: 40本のピンを持つ部品を、1,000本の配線がある図面で動かしても、追従する40本は重ならない
  it("keeps forty following wires apart on a sheet with a thousand wires", () => {
    const d = comb(40, "down");
    const others = Array.from({ length: 1000 }, (_, i) => {
      const [x, y] = [400 + (i % 50) * 10, 100 + Math.floor(i / 50) * 20];
      return wire(`x${String(i).padStart(4, "0")}`, [x, y], [x, y + 10]);
    });
    const sheet = sheetOf(sym("S", 100, 100), ...bundle(d, 150), ...others);
    const plan = planTransform(sheet, (inst) => (inst.id === "S" ? d : undefined), ["S"], move(-30, 0), follow);
    expect(plan.changedWires).toHaveLength(40);
    separate(plan.changedWires.map((w) => w.points));
  });

  // ja: 配線の途中に載っていたピンを離すと、元の位置からピンまでの配線が足され、つながったままになる
  it("adds a wire from the old place when a pin leaves the middle of a wire", () => {
    const sheet = sheetOf(sym("R", 100, 100), { ...wire("w", [95, 80], [95, 120]), length_m: 2 } as Entity);
    const plan = planTransform(sheet, resolve, ["R"], move(0, 0), follow);
    expect(plan.links).toEqual([]);
    const moved = planTransform(sheet, resolve, ["R"], move(-20, 10), follow);
    expect(moved.changedWires).toEqual([]);
    expect(moved.links).toHaveLength(1);
    const { points, length_m } = moved.links[0];
    expect(orthogonal(points)).toBe(true);
    expect(points[points.length - 1]).toEqual({ x: 75, y: 110 });
    expect(points[0].x).toBe(95);
    expect(length_m).toBeNull();
    // 配線に沿って動かしただけなら、足さない
    expect(planTransform(sheet, resolve, ["R"], move(0, 10), follow).links).toEqual([]);
  });
});
