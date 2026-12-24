// 配線ツールの経路の組み立て。
//
// クリックした点をL字 (または直線) でつないで折れ線にし、余分な点を取り除く。
// 「同じ場所」「線分の上」の許容差は Rust の接続判定 (netlist) と同じ 0.01mm。

import type { Point } from "../ipc";

/** この距離 (mm) より近ければ同じ場所とみなす。Rust の netlist と同じ値。 */
export const CONNECT_EPS = 0.01;

/** 横並び・縦並びの判定の許容差 (浮動小数の誤差だけを吸収する)。 */
const AXIS_EPS = 1e-9;

export function samePoint(a: Point, b: Point): boolean {
  return Math.hypot(a.x - b.x, a.y - b.y) < CONNECT_EPS;
}

/**
 * `from` の後ろに足して `to` へL字で届く点の並び。最後は必ず `to` そのもの (グリッド外のピンでもずれない)。
 * `from` と `to` が同じ場所なら空。
 */
export function lRoute(from: Point, to: Point, horizontalFirst: boolean): Point[] {
  if (samePoint(from, to)) return [];
  if (Math.abs(from.x - to.x) <= AXIS_EPS || Math.abs(from.y - to.y) <= AXIS_EPS) return [to];
  const corner = horizontalFirst ? { x: to.x, y: from.y } : { x: from.x, y: to.y };
  return [corner, to];
}

/** 続けて重なる点と、まっすぐな区間の途中の点を取り除く。折り返しの先端は残す。返すのはコピー。 */
export function simplifyPolyline(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const p of points) {
    if (out.length > 0 && samePoint(out[out.length - 1], p)) continue;
    while (out.length > 1 && onSegment(out[out.length - 1], out[out.length - 2], p)) out.pop();
    out.push({ x: p.x, y: p.y });
  }
  return out;
}

/** 配線ツールでクリックした1点。`horizontalFirst` と `ortho` はこの点へ「着く」区間の引き方 (最初の点では使わない)。 */
export interface WireAnchor {
  at: Point;
  horizontalFirst: boolean;
  ortho: boolean;
}

/** クリックした点を順につないだ折れ線 (整理済み)。`ortho` が false の区間は直線。 */
export function expandAnchors(anchors: WireAnchor[]): Point[] {
  const points: Point[] = [];
  anchors.forEach((anchor, i) => {
    if (i > 0 && anchor.ortho) points.push(...lRoute(anchors[i - 1].at, anchor.at, anchor.horizontalFirst));
    else points.push(anchor.at);
  });
  return simplifyPolyline(points);
}

/** `p` が線分 ab の上 (両端を含み、距離が CONNECT_EPS 未満) にあるか。 */
export function onSegment(p: Point, a: Point, b: Point): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return samePoint(p, { x: a.x + dx * t, y: a.y + dy * t });
}
