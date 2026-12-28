// 端子台のシンボルを分けると、どの配線が外れ、どの端子の位置が詰まるか。Rust側
// madake-base/src/strip_split.rs の plan と同じ規則 (配置の前に知らせるための計算。断る判定の正はRust側)。

import type { Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { onSegment, samePoint } from "../tools/wireRoute";
import { transformLocal } from "./dynamicSymbol";
import type { SplitPlan } from "./stripSplit";
import { parseTerminalNo } from "./terminalNo";

/** シンボルの1行 (極) に接続しているもの。 */
export interface RowWiring {
  /** 接続点に着く配線のid。 */
  wires: Set<string>;
  /** 配線・接続点・ネットラベル・ほかのシンボルのピンのどれかがあるか。 */
  attached: boolean;
}

/** シンボル`inst`の行ごとの接続。先頭の行から。 */
export function rowWiring(
  sheet: Sheet,
  inst: SymbolInstance,
  def: SymbolDef,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
): RowWiring[] {
  const rows: RowWiring[] = [];
  const pins = def.pins.map((p) => {
    const row = parseTerminalNo(p.number)[0] - 1;
    rows[row] ??= { wires: new Set(), attached: false };
    return { row, at: transformLocal(p.at, inst) };
  });
  const touch = (at: Point) => pins.filter((p) => samePoint(p.at, at)).forEach((p) => (rows[p.row].attached = true));
  for (const e of Object.values(sheet.entities)) {
    if (e.kind === "wire") {
      for (const p of pins) {
        if (!e.points.some((b, i) => i > 0 && onSegment(p.at, e.points[i - 1], b))) continue;
        rows[p.row].attached = true;
        rows[p.row].wires.add(e.id);
      }
    } else if (e.kind === "junction" || e.kind === "net_label") {
      touch(e.at);
    } else if (e.kind === "symbol" && e.id !== inst.id) {
      for (const p of resolve(e)?.pins ?? []) touch(transformLocal(p.at, e));
    }
  }
  return rows;
}

export interface SplitWiring {
  /** 移す端子に着いていて、図面に残る配線の数。 */
  loose: number;
  /** 配線があるため詰められない端子 (極の番号)。空なら分けられる。 */
  blocked: number[];
  /** `blocked`があるとき、先に分けて元の位置に配置する端子。 */
  first: number[];
}

/** `drawn`を描くシンボルを`plan`のとおりに分けたときの配線の扱い。 */
export function splitWiring(rows: readonly RowWiring[], drawn: readonly number[], plan: SplitPlan): SplitWiring {
  const wires = new Set(plan.moved.flatMap((p) => [...(rows[drawn.indexOf(p)]?.wires ?? [])]));
  // 残る端子の行 (0始まり) と、詰めたときに上がる行数
  const kept = plan.kept.map((p) => drawn.indexOf(p));
  const shifts = kept.map((row, j) => row - j);
  const wired = (row: number) => rows[row]?.attached ?? false;
  // 配線のある端子ができるだけ元の位置に残るように、全体の位置を決める
  const score = (d: number) => {
    const staying = kept.filter((_, j) => shifts[j] === d);
    return [staying.filter(wired).length, staying.length];
  };
  let shift = shifts[0];
  for (const d of new Set(shifts)) {
    const [held, count] = score(d);
    const [bestHeld, bestCount] = score(shift);
    if (held > bestHeld || (held === bestHeld && count > bestCount)) shift = d;
  }
  const blocked = plan.kept.filter((_, j) => shifts[j] !== shift && (wired(kept[j]) || wired(j + shift)));
  if (!blocked.length) return { loose: wires.size, blocked, first: [] };
  // 最後 (最初) に残る端子のまとまりから端までを先に分ければ、どの端子も動かない
  const breaks = kept.flatMap((row, j) => (j > 0 && row !== kept[j - 1] + 1 ? [j] : []));
  const last = breaks[breaks.length - 1];
  const first = shifts[last] !== shift ? drawn.slice(kept[last]) : drawn.slice(0, kept[breaks[0] - 1] + 1);
  return { loose: wires.size, blocked, first };
}
