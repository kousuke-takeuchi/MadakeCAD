// 回転・反転で接続が変わるかの判定。Rust の `transform.rs` の `joins_nets`・`pin_lands` と同じ規則で、
// 両方を `madake-core/tests/fixtures/wire_follow_cases.json` で確認する。片方だけを変えないこと。
import { isCable, isRunCable } from "../canvas/cable";
import { throughPinKey, transformLocal } from "../canvas/dynamicSymbol";
import { parseJumperSpec, terminalLabels, terminalNumbers, terminalNumbersOfInstance } from "../canvas/terminalJumpers";
import type { Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { applyPlan, onPath, type Transform, type TransformPlan } from "./connectedTransform";
import { missingJunctions } from "./junctions";
import { groups } from "./wireLanes";
import { samePoint } from "./wireRoute";

/** ほかのシンボルへ渡るジャンパの写し (Rust `strip::TIES_ATTR`)。`ピン番号=渡りの名前` を `;` で区切る。 */
const TIES_ATTR = "strip_ties";

type Resolve = (inst: SymbolInstance) => SymbolDef | undefined;

/** 端子台のジャンパでつながるピン番号の組 (Rust `terminal_jumper_links` と同じ)。 */
function jumperPairs(e: SymbolInstance, def: SymbolDef): [string, string][] {
  const spec = e.attrs?.jumpers;
  if (!spec || !e.symbol_id.startsWith("terminal_block_")) return [];
  const labels = terminalLabels(def, e.attrs);
  return parseJumperSpec(spec, terminalNumbersOfInstance(def, e.attrs), terminalNumbers(def)).map(([a, b]) => [labels.rawOf(a), labels.rawOf(b)]);
}

/** 図面のつながり。`item`はピン (部品id+番号)、配線id、ネットラベルid。 */
function connections(sheet: Sheet, resolve: Resolve) {
  const wires: { id: string; points: Point[] }[] = [];
  const points: Point[] = [];
  const links: [number, number][] = [];
  const pins: { symbol: string; item: string; at: Point; point: number }[] = [];
  /** 同じ名前のラベル・ネット名の印と、同じ渡りの端子はつながる。 */
  const named = new Map<string, number>();
  const name = (point: number, value: string) => {
    if (!value) return;
    const first = named.get(value);
    if (first === undefined) named.set(value, point);
    else links.push([first, point]);
  };
  const labels: { id: string; point: number }[] = [];
  for (const e of Object.values(sheet.entities)) {
    if (e.kind === "wire" && e.points.length >= 2) wires.push(e);
    else if (e.kind === "junction") points.push(e.at);
    else if (e.kind === "net_label") {
      const point = points.push(e.at) - 1;
      const value = e.name.trim();
      name(point, value);
      if (value) labels.push({ id: e.id, point });
    } else if (e.kind === "symbol") {
      const def = resolve(e);
      if (!def) continue;
      const mark = def.net?.trim() || (def.net_from_value ? (e.value ?? "").trim() : "");
      const through = new Map<string, number>();
      const byNumber = new Map<string, number>();
      for (const pin of def.pins) {
        const at = transformLocal(pin.at, e);
        const point = points.push(at) - 1;
        pins.push({ symbol: e.id, item: `${e.id}\0${pin.number}`, at, point });
        const key = throughPinKey(e, def, pin.number);
        const first = through.get(key);
        if (first === undefined) through.set(key, point);
        else links.push([first, point]);
        if (!byNumber.has(pin.number)) byNumber.set(pin.number, point);
        name(point, mark);
      }
      for (const [a, b] of jumperPairs(e, def)) {
        const [p, q] = [byNumber.get(a), byNumber.get(b)];
        if (p !== undefined && q !== undefined) links.push([p, q]);
      }
      for (const item of e.attrs?.[TIES_ATTR]?.split(";") ?? []) {
        const cut = item.indexOf("=");
        const point = byNumber.get(item.slice(0, cut));
        const tie = item.slice(cut + 1);
        // 複製したシンボルに残る、ほかの機器の名前は使わない
        if (cut > 0 && point !== undefined && e.device && tie.startsWith(e.device)) name(point, `\u0001${tie}`);
      }
    }
  }
  const nets = groups(wires.map((w) => w.points), points, links);
  const netOf = new Map<string, number>(wires.map((w, i) => [w.id, nets.wires[i]]));
  for (const pin of pins) netOf.set(pin.item, nets.points[pin.point]);
  for (const l of labels) netOf.set(l.id, nets.points[l.point]);
  joinCores(sheet, netOf);
  return { wires, pins, netOf };
}

/** 1本線のケーブルの芯の両端 (ピンか配線) のつながりをまとめる。芯の線の位置では、何ともつながらない。 */
function joinCores(sheet: Sheet, netOf: Map<string, number>): void {
  const merged = new Map<number, number>();
  const root = (n: number): number => {
    const up = merged.get(n);
    return up === undefined ? n : root(up);
  };
  for (const c of Object.values(sheet.entities)) {
    if (!isCable(c) || !isRunCable(c)) continue;
    for (const core of c.cores ?? []) {
      const [a, b] = [core.end_a, core.end_b].map((end) => end && netOf.get(end.kind === "pin" ? `${end.part}\0${end.pin}` : end.wire));
      if (typeof a === "number" && typeof b === "number" && root(a) !== root(b)) merged.set(root(a), root(b));
    }
  }
  if (merged.size) for (const [item, net] of netOf) netOf.set(item, root(net));
}

/** 編集で、別々だったネットがつながるか (離れるだけならfalse。足した配線と消した配線は比べない)。 */
function joins(before: ReadonlyMap<string, number>, after: ReadonlyMap<string, number>): boolean {
  const from = new Map<number, number>();
  for (const [item, net] of after) {
    const old = before.get(item);
    if (old === undefined) continue;
    const first = from.get(net);
    if (first === undefined) from.set(net, old);
    else if (first !== old) return true;
  }
  return false;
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
 * 回転・反転の計画で、別々だった接続がつながるか。部品のピンを別のネットのピンや配線へ重ねるのはつなぐ操作なので、
 * その場合はfalse。`ids`は追従させて動かしたもの。
 */
export function changesConnections(sheet: Sheet, plan: TransformPlan, t: Transform, resolve: Resolve, ids: string[]): boolean {
  const before = connections(sheet, resolve);
  const after = connections(edited(sheet, plan, t), resolve);
  if (!joins(before.netOf, after.netOf)) return false;
  const moved = new Set(ids);
  const now = new Map(after.wires.map((w) => [w.id, w.points]));
  const others = before.pins.filter((p) => !moved.has(p.symbol));
  const lands = after.pins
    .filter((p) => moved.has(p.symbol))
    .some((p) => {
      const net = before.netOf.get(p.item);
      return (
        others.some((o) => samePoint(o.at, p.at) && before.netOf.get(o.item) !== net) ||
        // 一緒に動いた配線の、動く前の位置は数えない
        before.wires.some((w) => onPath(p.at, w.points) && onPath(p.at, now.get(w.id) ?? []) && before.netOf.get(w.id) !== net)
      );
    });
  return !lands;
}
