// 新しく引いた配線・形を変えた配線が電気的につながるために足す接続点 (junction) の位置。
//
// Rust の接続判定は、配線の端どうし・接続点と配線・ピンと配線をつなぐ。
// 配線の端が別の配線の途中に乗っただけではつながらないので、そこに接続点が要る。
// 途中どうしの交差は接続ではない。

import type { Point, Sheet } from "../ipc";
import { onSegment, samePoint } from "./wireRoute";

export interface WireShape {
  id: string;
  points: Point[];
}

const endsOf = (w: WireShape): Point[] => [w.points[0], w.points[w.points.length - 1]];

/** `p` が配線 `w` の端ではない場所 (途中の曲がり角を含む) に乗っているか。 */
function onMiddle(p: Point, w: WireShape): boolean {
  if (endsOf(w).some((end) => samePoint(end, p))) return false;
  return w.points.some((b, i) => i > 0 && onSegment(p, w.points[i - 1], b));
}

/**
 * 足すべき接続点の位置 (重複なし)。
 * `sheet` は編集前のシート、`changed` は編集後の配線 (同じ id の配線は置き換え、それ以外は追加)、
 * `pins` は編集後のすべてのシンボルピンの位置。
 */
export function missingJunctions(sheet: Sheet, changed: WireShape[], pins: Point[]): Point[] {
  const changedIds = new Set(changed.map((w) => w.id));
  const others: WireShape[] = [];
  const existing: Point[] = [...pins];
  for (const e of Object.values(sheet.entities)) {
    if (e.kind === "junction") existing.push(e.at);
    else if (e.kind === "wire" && !changedIds.has(e.id) && e.points.length >= 2) others.push(e);
  }
  const edited = changed.filter((w) => w.points.length >= 2);

  const result: Point[] = [];
  const addIfOnMiddle = (from: WireShape[], onto: WireShape[]): void => {
    for (const wire of from) {
      for (const p of endsOf(wire)) {
        if (existing.some((q) => samePoint(p, q)) || result.some((q) => samePoint(p, q))) continue;
        if (onto.some((target) => target !== wire && onMiddle(p, target))) result.push({ x: p.x, y: p.y });
      }
    }
  };
  addIfOnMiddle(edited, [...others, ...edited]);
  addIfOnMiddle(others, edited);
  return result;
}
