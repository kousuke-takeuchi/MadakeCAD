// 回転・反転で接続が変わるかの判定。Rust の `transform.rs` の `same_nets`・`pin_lands` と同じ規則で、
// 両方を `madake-core/tests/fixtures/wire_follow_cases.json` で確認する。片方だけを変えないこと。
import { throughPinKey, transformLocal } from "../canvas/dynamicSymbol";
import type { Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { applyPlan, onPath, type Transform, type TransformPlan } from "./connectedTransform";
import { missingJunctions } from "./junctions";
import { groups } from "./wireLanes";
import { samePoint } from "./wireRoute";

type Resolve = (inst: SymbolInstance) => SymbolDef | undefined;

/** 図面のつながり。`item`はピン (部品id+番号) と配線id。 */
function connections(sheet: Sheet, resolve: Resolve) {
  const wires: { id: string; points: Point[] }[] = [];
  const points: Point[] = [];
  const links: [number, number][] = [];
  const pins: { symbol: string; item: string; at: Point; point: number }[] = [];
  /** 同じ名前のラベル・ネット名の印はつながる。 */
  const named = new Map<string, number>();
  const names: { point: number; name: string }[] = [];
  const name = (point: number, value: string) => {
    if (!value) return;
    names.push({ point, name: value });
    const first = named.get(value);
    if (first === undefined) named.set(value, point);
    else links.push([first, point]);
  };
  for (const e of Object.values(sheet.entities)) {
    if (e.kind === "wire" && e.points.length >= 2) wires.push(e);
    else if (e.kind === "junction") points.push(e.at);
    else if (e.kind === "net_label") name(points.push(e.at) - 1, e.name.trim());
    else if (e.kind === "symbol") {
      const def = resolve(e);
      if (!def) continue;
      const mark = def.net?.trim() || (def.net_from_value ? (e.value ?? "").trim() : "");
      const through = new Map<string, number>();
      for (const pin of def.pins) {
        const at = transformLocal(pin.at, e);
        const point = points.push(at) - 1;
        pins.push({ symbol: e.id, item: `${e.id}\0${pin.number}`, at, point });
        const key = throughPinKey(e, def, pin.number);
        const first = through.get(key);
        if (first === undefined) through.set(key, point);
        else links.push([first, point]);
        name(point, mark);
      }
    }
  }
  const nets = groups(wires.map((w) => w.points), points, links);
  const netOf = new Map<string, number>(wires.map((w, i) => [w.id, nets.wires[i]]));
  for (const pin of pins) netOf.set(pin.item, nets.points[pin.point]);
  const labels = new Map<number, Set<string>>();
  for (const n of names) {
    const net = nets.points[n.point];
    labels.set(net, (labels.get(net) ?? new Set()).add(n.name));
  }
  return { wires, pins, netOf, labels };
}

/** つながりを比べられる形にする。配線は`ids`のものだけを数える。 */
function signature(c: ReturnType<typeof connections>, ids: ReadonlySet<string>): string {
  const wireIds = new Set(c.wires.map((w) => w.id));
  const members = new Map<number, string[]>();
  for (const [item, net] of c.netOf) {
    if (wireIds.has(item) && !ids.has(item)) continue;
    const list = members.get(net);
    if (list) list.push(item);
    else members.set(net, [item]);
  }
  return [...members]
    .map(([net, items]) => {
      const label = [...(c.labels.get(net) ?? [])].sort();
      return items.length >= 2 || label.length ? JSON.stringify([items.sort(), label]) : "";
    })
    .filter(Boolean)
    .sort()
    .join("\n");
}

/** 計画と、確定するときに足す配線・接続点まで当てた図面。 */
function edited(sheet: Sheet, plan: TransformPlan, t: Transform): Sheet {
  const next = applyPlan(sheet, plan, t);
  const entities = { ...next.entities };
  for (const id of plan.stale) delete entities[id];
  const changed = [...plan.changedWires];
  plan.links.forEach((link, i) => {
    const id = `link-${i}`;
    entities[id] = { ...link, kind: "wire", id };
    changed.push({ id, points: link.points });
  });
  const spots = [...missingJunctions({ ...next, entities }, changed, plan.pinsAfter), ...plan.ties];
  spots.forEach((at, i) => (entities[`dot-${i}`] = { kind: "junction", id: `dot-${i}`, at }));
  return { ...next, entities };
}

/**
 * 回転・反転の計画で接続が変わるか。部品のピンを別のネットのピンや配線へ重ねるのはつなぐ操作なので、
 * その場合はfalse。`ids`は追従させて動かしたもの。
 */
export function changesConnections(sheet: Sheet, plan: TransformPlan, t: Transform, resolve: Resolve, ids: string[]): boolean {
  const before = connections(sheet, resolve);
  const after = connections(edited(sheet, plan, t), resolve);
  const kept = new Set(after.wires.map((w) => w.id));
  const both = new Set(before.wires.map((w) => w.id).filter((id) => kept.has(id)));
  if (signature(before, both) === signature(after, both)) return false;
  const moved = new Set(ids);
  const others = before.pins.filter((p) => !moved.has(p.symbol));
  const lands = after.pins
    .filter((p) => moved.has(p.symbol))
    .some((p) => {
      const net = before.netOf.get(p.item);
      return (
        others.some((o) => samePoint(o.at, p.at) && before.netOf.get(o.item) !== net) ||
        before.wires.some((w) => onPath(p.at, w.points) && before.netOf.get(w.id) !== net)
      );
    });
  return !lands;
}
