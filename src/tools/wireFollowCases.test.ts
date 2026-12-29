// 画面での追従の結果を、Rust側のテスト (madake-core tests/wire_follow.rs) が書いた一覧と比べる。
import { describe, expect, it } from "vitest";
import recorded from "../../src-tauri/crates/madake-core/tests/fixtures/wire_follow_cases.json";
import type { CableCore, Entity, PinDir, Point, Sheet, SymbolDef } from "../ipc";
import { changesConnections } from "./connectivity";
import { planTransform, selectionPivot, type Transform } from "./connectedTransform";

type XY = [number, number];
type Item =
  | { kind: "symbol"; id: string; at: XY; rotation: number; mirror: boolean; pins: [number, number, PinDir, string][]; block?: { symbol_id: string; jumpers: string } }
  | { kind: "wire"; id: string; points: XY[] }
  | { kind: "junction"; id: string; at: XY }
  | { kind: "net_label"; id: string; at: XY; name: string }
  | { kind: "run_cable"; id: string; run: XY[]; cores: Pick<CableCore, "end_a" | "end_b">[] }
  | { kind: "cable"; id: string; points: XY[]; cores: string[] };
interface Cases {
  sheets: Record<string, Item[]>;
  cases: {
    sheet: string;
    ids: string[];
    transform: { kind: Transform["kind"]; dx?: number; dy?: number; pivot?: Point };
    plan: { wires: Record<string, XY[]>; links: XY[][]; ties: XY[]; stale: string[]; cables?: Record<string, XY[]>; refused?: true };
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
      const symbol_id = item.block?.symbol_id ?? "part";
      defs.set(item.id, { id: symbol_id, pins } as unknown as SymbolDef);
      entities[item.id] = { ...item, symbol_id, attrs: item.block ? { jumpers: item.block.jumpers } : {}, at: point(item.at) } as unknown as Entity;
    } else if (item.kind === "wire") {
      entities[item.id] = { ...item, points: item.points.map(point) } as unknown as Entity;
    } else if (item.kind === "cable") {
      entities[item.id] = { ...item, points: item.points.map(point), cores: item.cores.map((wire) => ({ wire })) } as unknown as Entity;
    } else if (item.kind === "run_cable") {
      entities[item.id] = { ...item, kind: "cable", points: [], run: item.run.map(point) } as unknown as Entity;
    } else entities[item.id] = { ...item, at: point(item.at) } as unknown as Entity;
  }
  return { sheet: { entities } as unknown as Sheet, defs };
}

describe("the same wire shapes on the screen and in commands", () => {
  // ja: 画面で動かしたときの配線と定義線の形、接続が変わる回転・反転を断ることは、MCPやmadakeコマンドと同じになる
  it("shapes wires and cable lines and refuses joining turns the same way on the screen and through MCP or the madake command", () => {
    const built = new Map(Object.entries(sheets).map(([name, items]) => [name, build(items)]));
    const wrong: string[] = [];
    for (const [i, c] of cases.entries()) {
      const { sheet, defs } = built.get(c.sheet)!;
      const kind = c.transform.kind;
      const t = (kind === "translate" ? c.transform : { kind, pivot: c.transform.pivot ?? selectionPivot(sheet, c.ids, undefined, kind) }) as Transform;
      const plan = planTransform(sheet, (inst) => defs.get(inst.id), c.ids, t, { follow: true });
      const cables = plan.updates.flatMap((e) => (e.kind === "cable" ? [e] : []));
      const actual = {
        wires: Object.fromEntries(plan.changedWires.map((w) => [w.id, w.points.map(xy)])),
        links: plan.links.map((w) => w.points.map(xy)),
        ties: plan.ties.map(xy),
        stale: plan.stale,
        ...(cables.length ? { cables: Object.fromEntries(cables.map((e) => [e.id, e.points.map(xy)])) } : {}),
        ...(t.kind !== "translate" && changesConnections(sheet, plan, t, (inst) => defs.get(inst.id), c.ids) ? { refused: true } : {}),
      };
      const key = (v: unknown) => JSON.stringify(v, (_, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort()) : x));
      if (key(actual) !== key(c.plan)) wrong.push(`${i} ${c.sheet} ${c.ids} ${JSON.stringify(c.transform)}\n${key(actual)}\n${key(c.plan)}`);
    }
    expect(cases.length).toBeGreaterThan(50);
    expect(wrong.slice(0, 3)).toEqual([]);
  });
});
