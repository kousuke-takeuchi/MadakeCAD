// 接続点、ネットラベル、文字を置く位置の判定 (画面01、02)。判定だけを行い、図面は変えない。
// 接続の規則は Rust 側 madake-base/src/netlist.rs に合わせる: 接続点とネットラベルは、
// 乗っている配線のすべてにつながる。

import { netTag, tagDest, tagDir } from "../canvas/netTag";
import { annotationScale } from "../canvas/annotationText";
import { textWidthMm } from "../canvas/textWidth";
import { LABEL_FONT } from "../canvas/textStyle";
import { GRID_PITCH, type Pt } from "../canvas/viewport";
import type { Entity, Point, Sheet } from "../ipc";
import { samePoint } from "./wireRoute";

type Wire = Extract<Entity, { kind: "wire" }>;
type NetLabel = Extract<Entity, { kind: "net_label" }>;

export interface PlaceContext {
  sheet: Sheet;
  /** 表示中の要素だけを対象にする。 */
  visible: (e: Entity) => boolean;
  /** 配線や端子を掴む距離 (用紙mm)。 */
  tolerance: number;
  /** グリッドスナップが有効か。 */
  snap: boolean;
}

export type JunctionTarget = { at: Point } | { error: "noWire" | "exists" };
export type LabelTarget =
  | { at: Point; attached: boolean }
  | { existing: NetLabel }
  | { error: "crossing" };

const EPS = 0.01;

const wiresOf = (c: PlaceContext): Wire[] =>
  Object.values(c.sheet.entities).filter((e): e is Wire => e.kind === "wire" && c.visible(e));

const segmentsOf = (w: Wire): [Point, Point][] => w.points.slice(1).map((b, i) => [w.points[i], b]);

/** 線分 `ab` 上で `p` にいちばん近い点。 */
function nearestOn(p: Point, a: Point, b: Point): Point {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  if (len2 < 1e-12) return { x: a.x, y: a.y };
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return { x: a.x + t * dx, y: a.y + t * dy };
}

const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

/** 2本の線分が1点で交わる (端で接する場合も含む) 位置。平行なら null。 */
function crossing([a, b]: [Point, Point], [c, d]: [Point, Point]): Point | null {
  const den = (b.x - a.x) * (d.y - c.y) - (b.y - a.y) * (d.x - c.x);
  if (Math.abs(den) < 1e-9) return null;
  const t = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / den;
  const u = ((c.x - a.x) * (b.y - a.y) - (c.y - a.y) * (b.x - a.x)) / den;
  if (t < -1e-9 || t > 1 + 1e-9 || u < -1e-9 || u > 1 + 1e-9) return null;
  return { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) };
}

/** 水平と垂直の線分では、線分に沿う方向をグリッドに合わせる (線分の外へは出さない)。 */
function snapAlong(p: Point, a: Point, b: Point): Point {
  const fit = (v: number, from: number, to: number) =>
    Math.max(Math.min(from, to), Math.min(Math.max(from, to), Math.round(v / GRID_PITCH) * GRID_PITCH));
  if (Math.abs(a.y - b.y) < EPS) return { x: fit(p.x, a.x, b.x), y: a.y };
  if (Math.abs(a.x - b.x) < EPS) return { x: a.x, y: fit(p.y, a.y, b.y) };
  return p;
}

/** `world` にいちばん近い、表示中の配線。掴む距離になければ null。 */
export function wireAt(c: PlaceContext, world: Pt): Wire | null {
  let best: { w: Wire; d: number } | null = null;
  for (const w of wiresOf(c)) {
    for (const [a, b] of segmentsOf(w)) {
      const d = distance(nearestOn(world, a, b), world);
      if (d <= c.tolerance && (!best || d < best.d)) best = { w, d };
    }
  }
  return best?.w ?? null;
}

/** `world` の近くの配線の上の点。交差があれば交差を優先する。配線がなければ null。 */
function pointOnWire(c: PlaceContext, world: Pt): Point | null {
  const near = wiresOf(c).flatMap((w) =>
    segmentsOf(w)
      .map((seg) => ({ w, seg, p: nearestOn(world, seg[0], seg[1]) }))
      .filter((s) => distance(s.p, world) <= c.tolerance),
  );
  if (!near.length) return null;
  const closest = (points: Point[]) =>
    points.reduce((best, p) => (distance(p, world) < distance(best, world) ? p : best));
  const crossings = near.flatMap((a, i) =>
    near.slice(i + 1).flatMap((b) => {
      const p = a.w === b.w ? null : crossing(a.seg, b.seg);
      return p && distance(p, world) <= c.tolerance ? [p] : [];
    }),
  );
  if (crossings.length) return closest(crossings);
  const hit = near.reduce((best, s) => (distance(s.p, world) < distance(best.p, world) ? s : best));
  return c.snap ? snapAlong(hit.p, hit.seg[0], hit.seg[1]) : hit.p;
}

const junctionAt = (c: PlaceContext, at: Point) =>
  Object.values(c.sheet.entities).some((e) => e.kind === "junction" && samePoint(e.at, at));

/** 接続点を置く位置。配線の交差か配線の上だけで、同じ位置には重ねない。 */
export function junctionTarget(c: PlaceContext, world: Pt): JunctionTarget {
  const at = pointOnWire(c, world);
  if (!at) return { error: "noWire" };
  return junctionAt(c, at) ? { error: "exists" } : { at };
}

/** ネットラベルの文字 (旗があれば旗) が占める範囲の中か。文字の大きさはシートの注記文字高に従う (描画と同じ)。 */
function inLabelText(sheet: Sheet, label: NetLabel, p: Pt): boolean {
  const font = LABEL_FONT * annotationScale(sheet);
  const tag = tagDir(label) ? netTag(label, font, sheet.xref_style ?? "zone", tagDest(label)) : null;
  const xs = tag ? tag.points.map((q) => q.x) : [label.at.x, label.at.x + textWidthMm(label.name, font)];
  const ys = tag ? tag.points.map((q) => q.y) : [label.at.y - font - 0.6, label.at.y - 0.6];
  return p.x >= Math.min(...xs) && p.x <= Math.max(...xs) && p.y >= Math.min(...ys) && p.y <= Math.max(...ys);
}

/** クリックした位置のネットラベル (基準の点か、文字の上)。 */
export function netLabelAt(c: PlaceContext, world: Pt): NetLabel | null {
  const labels = Object.values(c.sheet.entities).filter((e): e is NetLabel => e.kind === "net_label" && c.visible(e));
  return labels.find((l) => distance(l.at, world) <= c.tolerance / 2) ?? labels.find((l) => inLabelText(c.sheet, l, world)) ?? null;
}

/**
 * ネットラベルを置く位置。端子、配線の端、配線の上の順に合わせ、どれも無ければその位置に置く。
 * すでにラベルがあれば、そのラベルを返す。つながっていない配線が交差する点には置かない
 * (ラベルが両方の配線を同じネットにするため)。
 */
export function labelTarget(c: PlaceContext, world: Pt, pins: Point[], free: Point): LabelTarget {
  const clicked = netLabelAt(c, world);
  if (clicked) return { existing: clicked };
  const nearest = (points: Point[]) =>
    points
      .filter((p) => distance(p, world) <= c.tolerance)
      .sort((a, b) => distance(a, world) - distance(b, world))[0];
  const wires = wiresOf(c);
  const pin = nearest(pins);
  const end = nearest(wires.flatMap((w) => [w.points[0], w.points[w.points.length - 1]]));
  const at = pin ?? end ?? pointOnWire(c, world) ?? free;
  const same = Object.values(c.sheet.entities).find((e): e is NetLabel => e.kind === "net_label" && samePoint(e.at, at));
  if (same) return { existing: same };
  // つながるかどうかは、表示していない配線も含めて判定する
  const all = Object.values(c.sheet.entities).filter((e): e is Wire => e.kind === "wire");
  const on = all.filter((w) => segmentsOf(w).some(([a, b]) => distance(nearestOn(at, a, b), at) < EPS));
  const onPin = pins.some((p) => samePoint(p, at));
  // 端子の上では、通る配線がすべて端子につながっている (接続点は要らない)
  const joined =
    onPin ||
    junctionAt(c, at) || on.every((w) => samePoint(w.points[0], at) || samePoint(w.points[w.points.length - 1], at));
  if (on.length > 1 && !joined) return { error: "crossing" };
  return { at: { x: at.x, y: at.y }, attached: on.length > 0 || onPin };
}
