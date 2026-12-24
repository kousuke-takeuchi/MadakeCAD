// 部品の移動・90度回転・反転に、ピンにつながった配線を追従させる計画を作る純関数。
// 図面は書き換えず、Engine に流す Command (move_entities / update_entity) の材料を返す。
// ジャンクションの追加・削除は呼び出し側の役目。座標は用紙mm (左上原点、Y下向き)。
import { transformLocal } from "../canvas/dynamicSymbol";
import type { Command, Entity, Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";

export type Transform =
  | { kind: "translate"; dx: number; dy: number }
  | { kind: "rotate"; pivot: Point } // SymbolInstance.rotation += 90 と同じ向き
  | { kind: "mirror_x"; pivot: Point } // 左右反転
  | { kind: "mirror_y"; pivot: Point }; // 上下反転

export interface TransformPlan {
  /** 1つの `move_entities` で動かすid (移動のみ。回転・反転では空)。 */
  rigidIds: string[];
  /** `update_entity` で書き込む変換後のエンティティ。 */
  updates: Entity[];
  /** 形が変わる全配線の編集後の点列 (ジャンクション確認・プレビュー用)。 */
  changedWires: { id: string; points: Point[] }[];
  /** 編集後のシート上の全ピン位置。 */
  pinsAfter: Point[];
}

const GRID = 2.5;
/** 接続とみなす距離 (Rust側のネットリストと同じ)。 */
const CONNECT_EPS = 0.01;
/** 水平・垂直の判定誤差。 */
const AXIS_EPS = 1e-9;

const same = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y) <= CONNECT_EPS;
const snap = (v: number) => Math.round(v / GRID) * GRID;

export function transformPoint(p: Point, t: Transform): Point {
  switch (t.kind) {
    case "translate":
      return { x: p.x + t.dx, y: p.y + t.dy };
    case "rotate":
      return { x: t.pivot.x - (p.y - t.pivot.y), y: t.pivot.y + (p.x - t.pivot.x) };
    case "mirror_x":
      return { x: 2 * t.pivot.x - p.x, y: p.y };
    case "mirror_y":
      return { x: p.x, y: 2 * t.pivot.y - p.y };
  }
}

/** 変換後のエンティティ。この種類が受け付けない変換なら null。 */
export function transformEntity(e: Entity, t: Transform): Entity | null {
  const move = (p: Point) => transformPoint(p, t);
  switch (e.kind) {
    case "symbol": {
      const at = move(e.at);
      if (t.kind === "translate") return { ...e, at };
      if (t.kind === "rotate") return { ...e, at, rotation: (e.rotation + 90) % 360 };
      // 反転は「ローカルXの反転 → 回転」の順で表すため、回転角も裏返る
      const base = t.kind === "mirror_x" ? 360 : 540;
      return { ...e, at, rotation: (base - e.rotation) % 360, mirror: !e.mirror };
    }
    case "wire":
      return { ...e, points: e.points.map(move) };
    case "junction":
    case "text":
      return { ...e, at: move(e.at) };
    case "net_label": {
      let rotation = e.rotation;
      if (t.kind === "rotate") rotation = (rotation + 90) % 360;
      else if (t.kind === "mirror_x" && rotation % 180 === 0) rotation = (rotation + 180) % 360;
      else if (t.kind === "mirror_y" && rotation % 180 === 90) rotation = (rotation + 180) % 360;
      return { ...e, at: move(e.at), rotation };
    }
    case "harness":
    case "shape":
      return t.kind === "translate" ? { ...e, points: e.points.map(move) } : null;
    default:
      return null;
  }
}

/** 選択を回転・反転するときの基準点。 */
export function selectionPivot(sheet: Sheet, ids: string[]): Point {
  const selected = ids.map((id) => sheet.entities[id]).filter((e): e is Entity => !!e);
  if (selected.length === 1 && selected[0].kind === "symbol") return { ...selected[0].at };
  const anchors = selected.flatMap((e) => {
    switch (e.kind) {
      case "symbol":
      case "junction":
      case "net_label":
      case "text":
        return [e.at];
      case "wire":
        return e.points;
      default:
        return [];
    }
  });
  if (anchors.length === 0) return { x: 0, y: 0 };
  const xs = anchors.map((p) => p.x);
  const ys = anchors.map((p) => p.y);
  return {
    x: snap((Math.min(...xs) + Math.max(...xs)) / 2),
    y: snap((Math.min(...ys) + Math.max(...ys)) / 2),
  };
}

/**
 * 末尾の区間 N-E を、端が to に移るように組み直す (N-E が水平の場合の形)。
 * 垂直の場合は呼び出し側がX/Yを入れ替えて同じ処理を使う。
 */
function rerouteHorizontal(points: Point[], to: Point): Point[] {
  const head = points.slice(0, -1);
  const n = head[head.length - 1];
  const p = head[head.length - 2];
  // 手前が垂直なら、曲がり角を滑らせる
  if (p && Math.abs(p.x - n.x) <= AXIS_EPS) return [...head.slice(0, -1), { x: n.x, y: to.y }, to];
  if (Math.abs(to.y - n.y) <= AXIS_EPS || Math.abs(to.x - n.x) <= AXIS_EPS) return [...head, to];
  const mx = snap((n.x + to.x) / 2);
  return [...head, { x: mx, y: n.y }, { x: mx, y: to.y }, to];
}

const swapXY = (p: Point): Point => ({ x: p.y, y: p.x });

/** 重なる点と、前後の点を結ぶ線分上にある中間点を取り除く。両端の点は動かさない。 */
function simplify(points: Point[]): Point[] {
  const out: Point[] = [points[0]];
  for (let i = 1; i < points.length; i++) {
    const q = points[i];
    if (same(out[out.length - 1], q)) {
      // 終点は正確な値を残す
      if (i === points.length - 1 && out.length > 1) out[out.length - 1] = q;
      continue;
    }
    while (out.length > 1 && onSegment(out[out.length - 1], out[out.length - 2], q)) out.pop();
    out.push(q);
  }
  // 1点に潰れる場合は、反対側の端と移動した端の2点を残す
  return out.length < 2 ? [points[0], points[points.length - 1]] : out;
}

function onSegment(p: Point, a: Point, b: Point): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  if (len2 === 0) return false;
  const u = ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2;
  if (u < 0 || u > 1) return false;
  return same(p, { x: a.x + u * dx, y: a.y + u * dy });
}

/** 末尾の端を to へ引き伸ばした点列。先頭の端は動かさない。 */
function rubberBand(points: Point[], to: Point): Point[] {
  const e = points[points.length - 1];
  const n = points[points.length - 2];
  let next: Point[];
  if (Math.abs(n.y - e.y) <= AXIS_EPS) next = rerouteHorizontal(points, to);
  else if (Math.abs(n.x - e.x) <= AXIS_EPS) next = rerouteHorizontal(points.map(swapXY), swapXY(to)).map(swapXY);
  else next = [...points.slice(0, -1), to];
  return simplify(next);
}

/** 末尾の端はそのまま残し、そこから to まで直角に線を足した点列 (元の線の上へ折り返さない向きに出る)。 */
function extend(points: Point[], to: Point): Point[] {
  const e = points[points.length - 1];
  const n = points[points.length - 2];
  const horizontal = Math.abs(n.y - e.y) <= AXIS_EPS;
  const corner = horizontal ? { x: e.x, y: to.y } : { x: to.x, y: e.y };
  return simplify([...points, corner, to]);
}

export function planTransform(
  sheet: Sheet,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
  ids: string[],
  t: Transform,
  opts: { follow: boolean },
): TransformPlan {
  const selected = new Set(ids.filter((id) => sheet.entities[id]));
  const rigidIds: string[] = [];
  const updates: Entity[] = [];
  const changedWires: TransformPlan["changedWires"] = [];
  const changed = (e: Entity) => {
    if (e.kind === "wire") changedWires.push({ id: e.id, points: e.points });
  };
  /** 形を変えずにエンティティ全体を変換する。 */
  const applyRigid = (id: string) => {
    const next = transformEntity(sheet.entities[id], t);
    if (t.kind === "translate") rigidIds.push(id);
    else if (next) updates.push(next);
    if (next) changed(next);
  };

  selected.forEach(applyRigid);

  const oldPins: Point[] = [];
  const pinsAfter: Point[] = [];
  for (const [id, e] of Object.entries(sheet.entities)) {
    if (e.kind !== "symbol") continue;
    const def = resolve(e);
    if (!def) continue;
    const moved = selected.has(id);
    const after = moved ? (transformEntity(e, t) as Entity & SymbolInstance) : e;
    for (const pin of def.pins) {
      if (moved) oldPins.push(transformLocal(pin.at, e));
      pinsAfter.push(transformLocal(pin.at, after));
    }
  }

  if (opts.follow) {
    const attached = (p: Point) => oldPins.some((pin) => same(pin, p));
    // 動かない側のもの (接続点・ほかの配線・動かない部品のピン) が同じ位置でつながっているか。
    // つながっていれば端を引き剥がさず、元の位置を通ったままピンまで線を足す
    const stayingPins: Point[] = [];
    for (const [id, e] of Object.entries(sheet.entities)) {
      if (e.kind !== "symbol" || selected.has(id)) continue;
      const def = resolve(e);
      if (def) for (const pin of def.pins) stayingPins.push(transformLocal(pin.at, e));
    }
    const sharedAt = (p: Point, selfId: string) =>
      stayingPins.some((q) => same(q, p)) ||
      Object.entries(sheet.entities).some(([id, o]) => {
        if (id === selfId || selected.has(id)) return false;
        if (o.kind === "junction") return same(o.at, p);
        if (o.kind !== "wire" || o.points.length < 2) return false;
        return o.points.some((b, i) => i > 0 && (same(b, p) || same(o.points[i - 1], p) || onSegment(p, o.points[i - 1], b)));
      });
    /** 共有された位置から、すでに線を足した配線があるか (足すのは1本だけ)。 */
    const extendedFrom: Point[] = [];
    for (const [id, e] of Object.entries(sheet.entities)) {
      if (e.kind !== "wire" || selected.has(id) || e.points.length < 2) continue;
      const first = attached(e.points[0]);
      const last = attached(e.points[e.points.length - 1]);
      if (first && last) {
        applyRigid(id);
      } else if (first || last) {
        // 追従する端が末尾になる向きで計算し、元の向きに戻す
        const ordered = first ? [...e.points].reverse() : e.points;
        const end = ordered[ordered.length - 1];
        const to = transformPoint(end, t);
        if (same(to, end)) continue;
        const shared = sharedAt(end, id);
        if (shared && extendedFrom.some((q) => same(q, end))) continue;
        if (shared) extendedFrom.push(end);
        const routed = (shared ? extend(ordered, to) : rubberBand(ordered, to)).map((p) => ({ ...p }));
        const next: Entity = { ...e, points: first ? routed.reverse() : routed };
        updates.push(next);
        changed(next);
      }
    }
  }

  return { rigidIds, updates, changedWires, pinsAfter };
}

/** 計画を Command の列にする (ジャンクションの命令は含まない)。 */
export function planCommands(sheetId: string, plan: TransformPlan, t: Transform): Command[] {
  const commands: Command[] = [];
  if (t.kind === "translate" && plan.rigidIds.length > 0) {
    commands.push({ type: "move_entities", sheet_id: sheetId, ids: [...plan.rigidIds], dx: t.dx, dy: t.dy });
  }
  for (const entity of plan.updates) commands.push({ type: "update_entity", sheet_id: sheetId, entity });
  return commands;
}
