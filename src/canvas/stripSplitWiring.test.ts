// 端子台のシンボルを分ける前に知らせる配線の計算。Rust側 madake-base/src/strip_split.rs と同じ規則。
import { describe, expect, it } from "vitest";
import type { Entity, Sheet, SymbolInstance } from "../ipc";
import { resolveInstanceDef, transformLocal } from "./dynamicSymbol";
import { planSplit, type SplitPlan } from "./stripSplit";
import { rowWiring, splitWiring } from "./stripSplitWiring";

const resolve = (inst: SymbolInstance) => resolveInstanceDef(inst, new Map());
const drawn = [1, 2, 3, 4, 5, 6, 7, 8];

/** 8極の端子台と、端子`wired`の両側の配線。 */
function setup(wired: number[], placement: Partial<SymbolInstance> = {}, more: Entity[] = []) {
  const inst = {
    kind: "symbol", id: "tb", symbol_id: "terminal_block_8p", at: { x: 100, y: 100 }, rotation: 0, mirror: false,
    reference: "X1", value: "", attrs: {}, ...placement,
  } as SymbolInstance & { kind: "symbol" };
  const def = resolve(inst)!;
  const wires = def.pins.filter((p) => wired.includes(Number(p.number))).map((p, i) => ({
    kind: "wire", id: `w${i}`, color: "black", sq: 1.25,
    points: [transformLocal(p.at, inst), transformLocal({ x: p.at.x * 5, y: p.at.y }, inst)],
  }) as unknown as Entity);
  const entities = Object.fromEntries([inst as Entity, ...wires, ...more].map((e) => [e.id, e]));
  return rowWiring({ id: "s1", entities } as unknown as Sheet, inst, def, resolve);
}

const plan = (spec: string) => planSplit(spec, drawn) as SplitPlan;

describe("wiring of a split terminal strip", () => {
  // ja: どの回転と反転でも、移す端子に着く配線の数を数え、端から分けるときは詰まる端子がない
  it("counts the wires of the moved terminals in every orientation", () => {
    for (const rotation of [0, 90, 180, 270]) {
      for (const mirror of [false, true]) {
        const rows = setup(drawn, { rotation, mirror });
        expect(splitWiring(rows, drawn, plan("5-8"))).toEqual({ loose: 8, blocked: [], first: [] });
        expect(splitWiring(rows, drawn, plan("1-3"))).toEqual({ loose: 6, blocked: [], first: [] });
      }
    }
  });

  // ja: 配線した端子が詰まる分け方では、詰まる端子と、先に分ける端子を示す
  it("names the terminals that would move while wired and the ones to split off first", () => {
    const rows = setup(drawn);
    expect(splitWiring(rows, drawn, plan("5-6"))).toMatchObject({ blocked: [7, 8], first: [7, 8] });
    expect(splitWiring(rows, drawn, plan("3,6,8"))).toMatchObject({ first: [7, 8] });
    expect(splitWiring(rows, drawn, plan("3"))).toMatchObject({ blocked: [1, 2], first: [1, 2] });
  });

  // ja: 詰まる端子にも詰める先にも配線がなければ、途中の端子を分けられる
  it("allows a gap when neither the moving terminals nor their new places are wired", () => {
    expect(splitWiring(setup([1]), drawn, plan("3-4,7"))).toEqual({ loose: 0, blocked: [], first: [] });
    expect(splitWiring(setup([1, 3]), drawn, plan("3-4")).blocked).toEqual([5]);
  });

  // ja: ネットラベル、接続点、ほかのシンボルのピンだけが着く端子も、配線した端子として扱う
  it("treats a label, a junction or another symbol's pin on a terminal as wiring", () => {
    const at = { x: 97.5, y: 82.5 + 5 * 7 };
    const other = {
      kind: "symbol", id: "o", symbol_id: "terminal_block_1p", at: { x: 95, y: at.y }, rotation: 0, mirror: false,
      reference: "X9", value: "", attrs: {},
    } as unknown as Entity;
    const more: Entity[] = [
      { kind: "net_label", id: "l", at, name: "A" } as unknown as Entity,
      { kind: "junction", id: "j", at } as unknown as Entity,
      other,
    ];
    for (const e of more) {
      const rows = setup([1, 2], {}, [e]);
      expect(rows[7].attached).toBe(true);
      expect(splitWiring(rows, drawn, plan("5"))).toMatchObject({ loose: 0, blocked: [8] });
    }
  });
});
