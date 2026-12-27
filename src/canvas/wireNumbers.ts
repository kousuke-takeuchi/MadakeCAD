// 線番テキストの配置計算 (IEC 62491)。Rust側 madake-base/src/svg.rs の
// render_wire_numbers と同一ルール: ネットごとに最も長い線分の中点へ1回だけ置き、
// 横向きの線分なら上へ、縦向きなら左へ 2.5mm (グリッドピッチ) 離す。
//
// 線番は線番の表を写した Wire::net の文字列。どの配線が1つのまとまりか (印刷で番号を
// 1回描く単位) は画面側では調べず、バックエンドの答え (WireNumberGroup) を使う。
// 答えの無い配線は、同じ文字列のものを束ねる。

import type { Point, Sheet, Wire, WireNumberGroup } from "../ipc";
import { annotationScale } from "./annotationText";

/** 線番テキストの文字高さ (mm)。svg.rsのWIRE_NO_FONTと一致させること (既定値)。 */
export const WIRE_NO_FONT = 2.5;
/** 線番テキストと配線の間隔 (mm)。svg.rsのWIRE_NO_GAPと一致させること (既定値)。 */
export const WIRE_NO_GAP = 2.5;

/** このシートで線番を描く文字高さ (mm)。シートの注記文字高 (G20) に合わせて伸縮する。 */
export function wireNumberFont(sheet: Sheet | null | undefined): number {
  return WIRE_NO_FONT * annotationScale(sheet);
}

/** 描画する線番1件。alignはテキストの揃え (横線=中央、縦線=右)。 */
export interface WireNumberLabel {
  number: string;
  /** 用紙座標 (mm) のテキスト基準点。 */
  at: Point;
  align: "center" | "right";
}

/** 線分の長さの2乗 (平方根を取らずに比較するため)。 */
function lengthSq(a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  return dx * dx + dy * dy;
}

/** 配線の線番 (前後の空白は落とす。無ければ空)。 */
function ownNumber(wire: { net?: string | null }): string {
  return (wire.net ?? "").trim();
}

/** 配線に表示する線番。自分の番号が無ければ、同じまとまりの番号 (帳票と同じ)。 */
export function shownWireNumber(wire: Wire & { id: string }, groups: readonly WireNumberGroup[]): string {
  return ownNumber(wire) || (groups.find((g) => g.borrowing_wire_ids.includes(wire.id))?.number ?? "");
}

/**
 * 文字だけではまとまりが決まらない (同じ番号の配線が複数ある・番号の無い配線が混ざる) か。
 * `mayBorrow` は、番号の無い配線が別のシートの番号を借りることがある図面 (シートが2枚以上で番号がある)。
 */
export function needsWireNumberGroups(sheet: Sheet, mayBorrow = false): boolean {
  const seen = new Set<string>();
  let repeated = false;
  let numbered = false;
  let blank = false;
  for (const entity of Object.values(sheet.entities)) {
    if (entity.kind !== "wire") continue;
    const number = ownNumber(entity);
    if (!number) blank = true;
    else {
      numbered = true;
      repeated ||= seen.has(number);
      seen.add(number);
    }
  }
  return repeated || (blank && (numbered || mayBorrow));
}

/**
 * シートの線番テキストを、線番の昇順 (辞書順) で返す。
 * 線番の無いワイヤ・空白だけの線番は、まとまりが番号を持つ場合を除き含まない。
 */
export function wireNumberLabels(
  sheet: Sheet,
  groups: readonly WireNumberGroup[] = [],
  everyWire = false,
): WireNumberLabel[] {
  // まとまりごと (まとまりに無い配線は文字ごと) の、一番長い線分
  const longest = new Map<string, { number: string; a: Point; b: Point; len: number }>();
  const groupOf = new Map<string, number>();
  groups.forEach((group, i) => group.wire_ids.forEach((id) => groupOf.set(id, i)));
  for (const entity of Object.values(sheet.entities)) {
    if (entity.kind !== "wire") continue;
    const at = groupOf.get(entity.id);
    // 番号の無い配線がまとまりの配線に入るのは、別のシートの番号を借りるとき
    const number = ownNumber(entity) || (at !== undefined ? groups[at].number : "");
    if (!number) continue;
    // 「すべての配線」の書式では、配線ごとに1か所描く
    const group = at !== undefined && groups[at].number === number ? `g${at}` : `t${number}`;
    const key = everyWire ? entity.id : group;
    for (let i = 0; i + 1 < entity.points.length; i++) {
      const a = entity.points[i];
      const b = entity.points[i + 1];
      const len = lengthSq(a, b);
      const best = longest.get(key);
      if (!best || len > best.len) longest.set(key, { number, a, b, len });
    }
  }
  // 注記文字高を下げたシートでは、配線からの逃がしも同じ比率で詰める
  const gap = WIRE_NO_GAP * annotationScale(sheet);
  return [...longest.values()]
    .sort((x, y) => (x.number < y.number ? -1 : x.number > y.number ? 1 : 0))
    .map(({ number, a, b }) => {
      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      // 横に長い線分は上へ、縦に長い線分は左へ逃がす (配線と重ねない)
      return Math.abs(b.x - a.x) >= Math.abs(b.y - a.y)
        ? { number, at: { x: mid.x, y: mid.y - gap }, align: "center" as const }
        : { number, at: { x: mid.x - gap, y: mid.y }, align: "right" as const };
    });
}
