// 矩形選択。左から右のドラッグは窓選択 (全部入ったもの)、右から左は交差選択 (触れたものも)。

import type { Entity, Point, Sheet } from "../ipc";

export type BoxMode = "window" | "crossing";

/** 左から右 (b.x >= a.x) は窓選択、右から左は交差選択。 */
export function boxMode(a: Point, b: Point): BoxMode {
  return b.x >= a.x ? "window" : "crossing";
}

/** エンティティが占める範囲。線分と矩形の片方か両方。 */
export interface EntityGeometry {
  segments?: [Point, Point][];
  rect?: { min: Point; max: Point };
  /** 線分が閉じた多角形をなす (閉じる辺も segments に含める)。 */
  closed?: boolean;
}

/** 形状の引き当て。シンボルの外形などは呼び出し側が知っている。null は矩形選択の対象外。 */
export type GeometryOf = (e: Entity) => EntityGeometry | null;

interface Box {
  min: Point;
  max: Point;
}

function contains(box: Box, p: Point): boolean {
  return p.x >= box.min.x && p.x <= box.max.x && p.y >= box.min.y && p.y <= box.max.y;
}

function overlaps(box: Box, r: Box): boolean {
  return r.min.x <= box.max.x && r.max.x >= box.min.x && r.min.y <= box.max.y && r.max.y >= box.min.y;
}

/** 線分が矩形 (境界を含む) に触れるか (Liang-Barsky)。 */
function segmentTouches(box: Box, a: Point, b: Point): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  let t0 = 0;
  let t1 = 1;
  // 各辺について p * t <= q を満たす t の範囲に絞る
  const edges: [number, number][] = [
    [-dx, a.x - box.min.x],
    [dx, box.max.x - a.x],
    [-dy, a.y - box.min.y],
    [dy, box.max.y - a.y],
  ];
  for (const [p, q] of edges) {
    if (p === 0) {
      if (q < 0) return false;
    } else if (p < 0) {
      t0 = Math.max(t0, q / p);
    } else {
      t1 = Math.min(t1, q / p);
    }
  }
  return t0 <= t1;
}

function selects(box: Box, g: EntityGeometry, mode: BoxMode): boolean {
  const segments = g.segments ?? [];
  if (mode === "crossing") {
    if (g.rect && overlaps(box, g.rect)) return true;
    return segments.some(([p, q]) => segmentTouches(box, p, q));
  }
  if (!g.rect && segments.length === 0) return false;
  if (g.rect && !(contains(box, g.rect.min) && contains(box, g.rect.max))) return false;
  return segments.every(([p, q]) => contains(box, p) && contains(box, q));
}

/** 対角の2点 a, b の枠で選ばれるエンティティのid。 */
export function boxSelect(sheet: Sheet, geometryOf: GeometryOf, a: Point, b: Point, mode: BoxMode): string[] {
  const box: Box = {
    min: { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y) },
    max: { x: Math.max(a.x, b.x), y: Math.max(a.y, b.y) },
  };
  const ids: string[] = [];
  for (const [id, e] of Object.entries(sheet.entities)) {
    const g = geometryOf(e);
    if (g && selects(box, g, mode)) ids.push(id);
  }
  return ids;
}

const spot = (p: Point): EntityGeometry => ({ rect: { min: { ...p }, max: { ...p } } });

function path(points: Point[], closed: boolean): EntityGeometry | null {
  if (points.length === 0) return null;
  if (points.length === 1) return spot(points[0]);
  const segments = points.slice(1).map((p, i): [Point, Point] => [points[i], p]);
  if (!closed) return { segments };
  segments.push([points[points.length - 1], points[0]]);
  return { segments, closed: true };
}

/** 円周を近似する分割数。4の倍数なので上下左右の端がちょうど頂点になる。 */
const CIRCLE_STEPS = 32;

/** 外部の情報が要らない種類の形状。それ以外は呼び出し側がこれを包んで補う。 */
export function defaultGeometry(e: Entity): EntityGeometry | null {
  if (e.kind === "wire") return path(e.points, false);
  if (e.kind === "harness") return path(e.points, true);
  if (e.kind === "shape") {
    // rect は対角の2点、circle は中心と円周上の1点なので、見えている輪郭に直す
    const [a, b] = e.points;
    if (a && b && e.shape === "rect") {
      return path([a, { x: b.x, y: a.y }, b, { x: a.x, y: b.y }], true);
    }
    if (a && b && e.shape === "circle") {
      const r = Math.hypot(b.x - a.x, b.y - a.y);
      const ring = Array.from({ length: CIRCLE_STEPS }, (_, i) => {
        const t = (i / CIRCLE_STEPS) * 2 * Math.PI;
        return { x: a.x + r * Math.cos(t), y: a.y + r * Math.sin(t) };
      });
      return path(ring, true);
    }
    return path(e.points, false);
  }
  // 寸法線の at は数値なので、点のときだけ使う
  const at = (e as { at?: unknown }).at;
  return typeof at === "object" && at !== null ? spot(at as Point) : null;
}
