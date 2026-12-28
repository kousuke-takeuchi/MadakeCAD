// 画面での追従の結果を、Rust側のテスト (madake-core tests/wire_follow.rs) が書いた一覧と比べる。
import { describe, expect, it } from "vitest";
import recorded from "../../src-tauri/crates/madake-core/tests/fixtures/wire_follow_cases.json";
import type { Entity, PinDir, Point, Sheet, SymbolDef } from "../ipc";
import { planTransform, selectionPivot, type Transform } from "./connectedTransform";

type XY = [number, number];
type Item =
  | { kind: "symbol"; id: string; at: XY; rotation: number; mirror: boolean; pins: [number, number, PinDir, string][] }
  | { kind: "wire"; id: string; points: XY[] }
  | { kind: "junction" | "net_label"; id: string; at: XY };
interface Cases {
  sheets: Record<string, Item[]>;
  cases: {
    sheet: string;
    ids: string[];
    transform: { kind: Transform["kind"]; dx?: number; dy?: number; pivot?: Point };
    plan: { wires: Record<string, XY[]>; links: XY[][]; ties: XY[]; stale: string[] };
  }[];
}

const { sheets, cases } = recorded as unknown as Cases;

const point = ([x, y]: XY): Point => ({ x, y });
const xy = (p: Point): XY => [p.x, p.y].map((v) => Math.round(v * 1e6) / 1e6 + 0) as XY;

/** 図面と、部品ごとの定義。 */
function build(items: Item[]) {
  const defs = new Map<string, SymbolDef>();
  const entities: Record<string, Entity> = {};
  for (const item of items) {
    if (item.kind === "symbol") {
      const pins = item.pins.map(([x, y, dir, number]) => ({ number, name: "", at: { x, y }, dir }));
      defs.set(item.id, { pins } as unknown as SymbolDef);
      entities[item.id] = { ...item, at: point(item.at) } as unknown as Entity;
    } else if (item.kind === "wire") {
      entities[item.id] = { ...item, points: item.points.map(point) } as unknown as Entity;
    } else entities[item.id] = { ...item, at: point(item.at) } as unknown as Entity;
  }
  return { sheet: { entities } as unknown as Sheet, defs };
}

describe("the same wire shapes on the screen and in commands", () => {
  // ja: 画面で部品を動かしたときの配線の形は、MCPやmadakeコマンドで動かしたときと同じになる
  it("gives wires the same shape when a part is moved on the screen and through MCP or the madake command", () => {
    const built = new Map(Object.entries(sheets).map(([name, items]) => [name, build(items)]));
    const wrong: string[] = [];
    for (const [i, c] of cases.entries()) {
      const { sheet, defs } = built.get(c.sheet)!;
      const kind = c.transform.kind;
      const t = (kind === "translate" ? c.transform : { kind, pivot: c.transform.pivot ?? selectionPivot(sheet, c.ids, undefined, kind) }) as Transform;
      const plan = planTransform(sheet, (inst) => defs.get(inst.id), c.ids, t, { follow: true });
      const actual = {
        wires: Object.fromEntries(plan.changedWires.map((w) => [w.id, w.points.map(xy)])),
        links: plan.links.map((w) => w.points.map(xy)),
        ties: plan.ties.map(xy),
        stale: plan.stale,
      };
      const key = (v: unknown) => JSON.stringify(v, (_, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort()) : x));
      if (key(actual) !== key(c.plan)) wrong.push(`${i} ${c.sheet} ${c.ids} ${JSON.stringify(c.transform)}\n${key(actual)}\n${key(c.plan)}`);
    }
    expect(cases.length).toBeGreaterThan(50);
    expect(wrong.slice(0, 3)).toEqual([]);
  });
});
