// 回路マクロを左右反転した写し (配置中の X / Y キー) の仕様。
import { describe, expect, it } from "vitest";

import type { Command, Entity, Macro, SymbolInstance } from "../ipc";
import { transformLocal } from "../canvas/dynamicSymbol";
import { mirrorMacro } from "./macroMirror";

const add = (entity: object): Command => ({ type: "add_entity", sheet_id: "nil", entity: entity as unknown as Entity });
const entityOf = (c: Command) => (c.type === "add_entity" ? c.entity : null);

const base: Macro = {
  id: "m",
  name: "m",
  name_ja: "m",
  description: "",
  description_ja: "",
  category: "",
  base_point: { x: 0, y: 0 },
  commands: [
    add({ kind: "symbol", id: "s1", symbol_id: "res", at: { x: 10, y: 5 }, rotation: 0, mirror: false }),
    add({ kind: "wire", id: "w1", points: [{ x: 15, y: 5 }, { x: 30, y: 5 }] }),
    add({ kind: "junction", id: "j1", at: { x: 30, y: 5 } }),
    add({ kind: "net_label", id: "n1", at: { x: 30, y: 5 }, name: "P24", rotation: 0 }),
    add({ kind: "shape", id: "g1", shape: "rect", points: [{ x: 0, y: 0 }, { x: 40, y: 10 }] }),
    add({ kind: "cable", id: "c1", points: [{ x: 20, y: 0 }, { x: 25, y: 10 }], cores: [{ core: "1", color: "red", wire: "w1" }] }),
  ],
  variants: [{ key: "B", name: "B", name_ja: "B", commands: [add({ kind: "junction", id: "j2", at: { x: 5, y: 5 } })] }],
  placeholders: [{ key: "rating", label: "", label_ja: "", targets: [{ entity: "s1", field: "value" }] }],
  value_sets: [{ id: "a", label: "", label_ja: "", values: { rating: "1.5kW" } }],
};

describe("mirroring a macro", () => {
  // ja: 反転したマクロでは、部品が基準点の反対側へ移り、部品自身も左右に反転する
  it("moves each part across the base point and flips the part itself", () => {
    expect(entityOf(mirrorMacro(base).commands[0])).toMatchObject({ at: { x: -10, y: 5 }, rotation: 0, mirror: true });
  });

  // ja: 配線、接続点、図形、ケーブルの定義線も、基準点の反対側へ移る
  it("moves wires, junctions, shapes and cable lines across the base point", () => {
    const m = mirrorMacro(base);
    expect(entityOf(m.commands[1])).toMatchObject({ points: [{ x: -15, y: 5 }, { x: -30, y: 5 }] });
    expect(entityOf(m.commands[2])).toMatchObject({ at: { x: -30, y: 5 } });
    expect(entityOf(m.commands[4])).toMatchObject({ points: [{ x: 0, y: 0 }, { x: -40, y: 10 }] });
    expect(entityOf(m.commands[5])).toMatchObject({ points: [{ x: -20, y: 0 }, { x: -25, y: 10 }] });
  });

  // ja: ネットラベルは、位置が移り、向きが左右で入れ替わる
  it("turns a net label to face the other way", () => {
    expect(entityOf(mirrorMacro(base).commands[3])).toMatchObject({ at: { x: -30, y: 5 }, rotation: 180 });
  });

  // ja: 配線の両端は、反転したあとも部品のピンと同じ位置に残る (つながりは変わらない)
  it("keeps wire ends on the mirrored pins", () => {
    const m = mirrorMacro(base);
    // 部品 (10,5) の右ピンは (15,5)。反転後の部品 (-10,5) では左側の (-15,5) に来る
    const wire = entityOf(m.commands[1]) as Entity & { points: { x: number; y: number }[] };
    expect(wire.points[0]).toEqual({ x: -15, y: 5 });
    // 反転後の部品の向きから求めたピンの位置とも一致する (部品側の反転が誤っていれば食い違う)
    const part = entityOf(m.commands[0]) as Entity & { at: { x: number; y: number }; rotation: number; mirror: boolean };
    const pin = transformLocal({ x: 5, y: 0 }, part as unknown as SymbolInstance);
    expect(pin).toEqual(wire.points[0]);
  });

  // ja: 回転角を省いた部品やネットラベルを含むマクロも反転できる (回転角は0として扱う)
  it("mirrors a macro whose parts leave out the rotation", () => {
    const bare: Macro = {
      ...base,
      commands: [
        add({ kind: "symbol", id: "s1", symbol_id: "res", at: { x: 10, y: 5 }, mirror: false }),
        add({ kind: "net_label", id: "n1", at: { x: 30, y: 5 }, name: "P24" }),
      ],
      variants: [],
    };
    const m = mirrorMacro(bare);
    expect(entityOf(m.commands[0])).toMatchObject({ at: { x: -10, y: 5 }, rotation: 0, mirror: true });
    expect(entityOf(m.commands[1])).toMatchObject({ at: { x: -30, y: 5 }, rotation: 180 });
  });

  // ja: すべてのバリアントを反転する
  it("mirrors every variant", () => {
    expect(entityOf(mirrorMacro(base).variants[0].commands[0])).toMatchObject({ at: { x: -5, y: 5 } });
  });

  // ja: 要素のid、芯線の割当、プレースホルダ、値セットは変わらない
  it("keeps ids, core assignments, placeholders and value sets", () => {
    const m = mirrorMacro(base);
    expect(m.commands.map((c) => entityOf(c)?.id)).toEqual(["s1", "w1", "j1", "n1", "g1", "c1"]);
    expect(entityOf(m.commands[5])).toMatchObject({ cores: [{ core: "1", wire: "w1" }] });
    expect(m.placeholders).toEqual(base.placeholders);
    expect(m.value_sets).toEqual(base.value_sets);
    expect(m.id).toBe("m");
  });

  // ja: 元のマクロは書き換えない (同じマクロを反転なしでも置ける)
  it("leaves the original macro untouched", () => {
    const before = JSON.stringify(base);
    mirrorMacro(base);
    expect(JSON.stringify(base)).toBe(before);
  });

  // ja: 2回反転すると元のマクロと同じ配置に戻る
  it("gives the original layout back when mirrored twice", () => {
    expect(mirrorMacro(mirrorMacro(base)).commands).toEqual(base.commands);
  });
});
