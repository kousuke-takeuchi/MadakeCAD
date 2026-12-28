// 部品の移動・90度回転・反転に、ピンにつながった配線を追従させる計画を作る純関数。
// 図面は書き換えず、Engine に流す Command (move_entities / update_entity) の材料を返す。
// ジャンクションの追加・削除は呼び出し側の役目。座標は用紙mm (左上原点、Y下向き)。
import { transformLocal } from "../canvas/dynamicSymbol";
import { shapeBounds } from "../canvas/shapes";
import type { Command, Entity, Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";

export type Transform =
  | { kind: "translate"; dx: number; dy: number }
  | { kind: "rotate"; pivot: Point; turns?: number } // SymbolInstance.rotation += 90 と同じ向き。turnsは90度の回数 (省略は1)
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
    case "rotate": {
      let q = p;
      for (let i = 0; i < (t.turns ?? 1); i++) q = { x: t.pivot.x - (q.y - t.pivot.y), y: t.pivot.y + (q.x - t.pivot.x) };
      return q;
    }
    case "mirror_x":
      return { x: 2 * t.pivot.x - p.x, y: p.y };
    case "mirror_y":
      return { x: p.x, y: 2 * t.pivot.y - p.y };
  }
}

/** 用紙上の矩形 (左上角と幅・高さ、mm)。 */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * 図面から決まる大きさを引く口。凡例表のように、自分では大きさを持たない要素の矩形を返す
 * (分からなければnull)。渡さなければ、そうした要素は基準位置だけを変換する。
 */
export type BoxOf = (e: Entity) => Box | null;

/** 矩形を変換したあとの、軸に平行な外接矩形。回転では幅と高さが入れ替わる。 */
export function transformBox(box: Box, t: Transform): Box {
  const a = transformPoint({ x: box.x, y: box.y }, t);
  const b = transformPoint({ x: box.x + box.w, y: box.y + box.h }, t);
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  };
}

/** 向きを変えられない矩形 (表・銘板) の移動先: 中心だけを変換し、大きさと向きは保つ。 */
function recentred(box: Box, t: Transform): Point {
  const c = transformPoint({ x: box.x + box.w / 2, y: box.y + box.h / 2 }, t);
  return { x: c.x - box.w / 2, y: c.y - box.h / 2 };
}

/** フットプリントが占める矩形 (90度回転なら幅と高さが入れ替わる)。 */
function footprintBox(e: Extract<Entity, { kind: "footprint" }>): Box {
  const turned = e.rotation % 180 === 90;
  return { x: e.at.x, y: e.at.y, w: turned ? e.h : e.w, h: turned ? e.w : e.h };
}

/** 自分で大きさを持つ要素の矩形 (持たなければnull)。 */
function ownBox(e: Entity): Box | null {
  switch (e.kind) {
    case "footprint":
      return footprintBox(e);
    case "duct":
    case "panel_outline":
      return { x: e.at.x, y: e.at.y, w: e.w, h: e.h };
    case "nameplate":
      // 部品に結び付いた銘板は部品の位置から描くので、自分の位置を持たない
      return e.footprint ? null : { x: e.at.x, y: e.at.y, w: e.w, h: e.h };
    default:
      return null;
  }
}

/**
 * 変換後のエンティティ。この種類が受け付けない変換なら null (その要素は動かさない)。
 *
 * - 部品・配線・図形・ハーネス・ケーブルは、点と向きをそのまま変換する
 * - フットプリント・ダクト・盤枠は矩形として変換する (回転で縦横が入れ替わる)
 * - 凡例表と単独の銘板は、中心の位置だけを変換する (文字の向きは変えない)
 * - DINレールは水平にしか描けないので、回転は受け付けない
 * - 部品に結び付いた銘板は、部品に付いて動くので変換しない
 * - 部品に結び付いた寸法線は、その部品も一緒に変換するとき (`together` に含まれるとき) だけ
 *   回転・反転する。部品が動かないのに寸法線だけを回すと、測る向きと線の位置が食い違う
 */
export function transformEntity(
  e: Entity,
  t: Transform,
  boxOf?: BoxOf,
  together?: ReadonlySet<string>,
): Entity | null {
  if (t.kind === "rotate" && (t.turns ?? 1) > 1) {
    const once: Transform = { kind: "rotate", pivot: t.pivot };
    let next: Entity | null = e;
    for (let i = 0; i < t.turns! && next; i++) next = transformEntity(next, once, boxOf, together);
    return next;
  }
  const move = (p: Point) => transformPoint(p, t);
  const rigid = t.kind === "translate";
  switch (e.kind) {
    case "symbol": {
      const at = move(e.at);
      if (t.kind === "translate") return { ...e, at };
      const turn = e.rotation ?? 0; // 手書きのマクロは回転角を省くことがある
      if (t.kind === "rotate") return { ...e, at, rotation: (turn + 90) % 360 };
      // 反転は「ローカルXの反転 → 回転」の順で表すため、回転角も裏返る
      const base = t.kind === "mirror_x" ? 360 : 540;
      return { ...e, at, rotation: (base - turn) % 360, mirror: !e.mirror };
    }
    case "wire":
      return { ...e, points: e.points.map(move) };
    case "junction":
    case "text":
      return { ...e, at: move(e.at) };
    case "net_label": {
      let rotation = e.rotation ?? 0;
      if (t.kind === "rotate") rotation = (rotation + 90) % 360;
      else if (t.kind === "mirror_x" && rotation % 180 === 0) rotation = (rotation + 180) % 360;
      else if (t.kind === "mirror_y" && rotation % 180 === 90) rotation = (rotation + 180) % 360;
      return { ...e, at: move(e.at), rotation };
    }
    case "harness":
    case "shape":
      return { ...e, points: e.points.map(move) };
    case "cable":
    case "run_cable":
      return { ...e, points: e.points.map(move), ...(e.run ? { run: e.run.map(move) } : {}) };
    case "footprint": {
      const box = transformBox(footprintBox(e), t);
      const at = { x: box.x, y: box.y };
      // 盤の部品は0度と90度だけ (描画がこの2つしか持たない)
      return t.kind === "rotate" ? { ...e, at, rotation: e.rotation % 180 === 0 ? 90 : 0 } : { ...e, at };
    }
    case "duct":
    case "panel_outline": {
      const box = transformBox({ x: e.at.x, y: e.at.y, w: e.w, h: e.h }, t);
      return { ...e, at: { x: box.x, y: box.y }, w: box.w, h: box.h };
    }
    case "din_rail": {
      if (t.kind === "rotate") return null;
      const a = move({ x: e.x1, y: e.y });
      const b = move({ x: e.x2, y: e.y });
      return { ...e, y: a.y, x1: Math.min(a.x, b.x), x2: Math.max(a.x, b.x) };
    }
    case "nameplate": {
      const box = ownBox(e);
      if (!box) return rigid ? { ...e, at: move(e.at) } : null;
      return { ...e, at: rigid ? move(e.at) : recentred(box, t) };
    }
    case "panel_legend":
    case "wire_legend": {
      const box = rigid ? null : (boxOf?.(e) ?? null);
      return { ...e, at: box ? recentred(box, t) : move(e.at) };
    }
    case "dimension": {
      const loose = [e.a, e.b].some((a) => a.kind === "footprint" && !together?.has(a.id));
      if (!rigid && loose) return null;
      const anchor = (a: typeof e.a): typeof e.a => (a.kind === "point" ? { kind: "point", at: move(a.at) } : a);
      const next = { ...e, a: anchor(e.a), b: anchor(e.b) };
      const horizontal = e.axis === "horizontal";
      // `at`は寸法線の位置: 水平寸法ならY、垂直寸法ならX
      switch (t.kind) {
        case "translate":
          return { ...next, at: e.at + (horizontal ? t.dy : t.dx) };
        case "rotate":
          return horizontal
            ? { ...next, axis: "vertical", at: t.pivot.x - (e.at - t.pivot.y) }
            : { ...next, axis: "horizontal", at: t.pivot.y + (e.at - t.pivot.x) };
        case "mirror_x":
          return horizontal ? next : { ...next, at: 2 * t.pivot.x - e.at };
        case "mirror_y":
          return horizontal ? { ...next, at: 2 * t.pivot.y - e.at } : next;
      }
    }
  }
}

/** 回転・反転の基準点を決めるのに使う、要素の代表点。 */
function pivotAnchors(e: Entity, boxOf?: BoxOf): Point[] {
  switch (e.kind) {
    case "symbol":
    case "junction":
    case "net_label":
    case "text":
      return [e.at];
    case "wire":
    case "harness":
      return e.points;
    case "shape": {
      // 円は中心と円周上の1点で持つので、点ではなく外形で測る
      const b = shapeBounds(e);
      return b ? [b.min, b.max] : e.points;
    }
    case "cable":
    case "run_cable":
      return e.run?.length ? e.run : e.points;
    case "din_rail":
      return [
        { x: e.x1, y: e.y },
        { x: e.x2, y: e.y },
      ];
    case "dimension":
      return [e.a, e.b].flatMap((a) => (a.kind === "point" ? [a.at] : []));
    default: {
      // 部品に結び付いた銘板の`at`は使われない値なので、基準点に数えない
      if (e.kind === "nameplate" && e.footprint) return [];
      const box = ownBox(e) ?? boxOf?.(e) ?? null;
      if (box) {
        return [
          { x: box.x, y: box.y },
          { x: box.x + box.w, y: box.y + box.h },
        ];
      }
      return "at" in e && typeof e.at === "object" ? [e.at] : [];
    }
  }
}

/** グリッドの半分 (1.25mm) の何倍かを、誤差を吸収して返す。半分の倍数でなければnull。 */
function halfSteps(v: number): number | null {
  const n = v / (GRID / 2);
  return Math.abs(n - Math.round(n)) < 1e-6 ? Math.round(n) : null;
}

/**
 * 選択を回転・反転するときの基準点。
 *
 * - 部品1つならその基準位置
 * - 大きさが自由な矩形 (フットプリント・銘板・凡例表) 1つならその中心 (その場で回る)
 * - それ以外は選択全体の外形の中心。反転は中心そのものを使う (グリッド上の点は反転しても
 *   グリッドに乗り、2回で元へ戻る)。回転は、中心のままだと点がグリッドから外れる場合だけ
 *   横へ1.25mmずらす。ずらす向きを外形の縦長・横長で決めるので、回し続けても位置がずれていかない
 */
export function selectionPivot(
  sheet: Sheet,
  ids: string[],
  boxOf?: BoxOf,
  kind: "rotate" | "mirror_x" | "mirror_y" = "rotate",
): Point {
  const selected = ids.map((id) => sheet.entities[id]).filter((e): e is Entity => !!e);
  if (selected.length === 1) {
    const only = selected[0];
    if (only.kind === "symbol") return { ...only.at };
    const free = only.kind === "footprint" || only.kind === "nameplate";
    const box = free
      ? ownBox(only)
      : only.kind === "panel_legend" || only.kind === "wire_legend"
        ? boxOf?.(only)
        : null;
    if (box) return { x: box.x + box.w / 2, y: box.y + box.h / 2 };
  }
  const anchors = selected.flatMap((e) => pivotAnchors(e, boxOf));
  if (anchors.length === 0) return { x: 0, y: 0 };
  const xs = anchors.map((p) => p.x);
  const ys = anchors.map((p) => p.y);
  const w = Math.max(...xs) - Math.min(...xs);
  const h = Math.max(...ys) - Math.min(...ys);
  const centre = { x: Math.min(...xs) + w / 2, y: Math.min(...ys) + h / 2 };
  if (kind !== "rotate") return centre;
  // 回転後の点は (px + py - y, py - px + x)。px + py がグリッドの倍数ならグリッドに乗る
  const sum = halfSteps(centre.x + centre.y);
  if (sum === null || sum % 2 === 0) return centre;
  return { x: centre.x + (w >= h ? GRID / 2 : -GRID / 2), y: centre.y };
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

/** 回り込むときに試すずらし量 (mm)。小さい順・両側。 */
const DETOUR_OFFSETS = [5, -5, 10, -10, 15, -15, 20, -20];

/**
 * `base` の末尾から、ピン `to` へ**部品の外側から**入る経路の候補。
 * ピンから外向きにグリッド1つ分出た点を経由し、まず直角の2通り、だめなら横へずらして回り込む。
 */
function detours(base: Point[], to: Point, centre: Point | undefined): Point[][] {
  const n = base[base.length - 1];
  const dx = centre ? to.x - centre.x : 0;
  const dy = centre ? to.y - centre.y : 0;
  if (Math.abs(dx) <= AXIS_EPS && Math.abs(dy) <= AXIS_EPS) return [];
  const horizontal = Math.abs(dx) >= Math.abs(dy);
  const stub = horizontal ? { x: to.x + Math.sign(dx) * GRID, y: to.y } : { x: to.x, y: to.y + Math.sign(dy) * GRID };
  const out: Point[][] = [
    [...base, { x: stub.x, y: n.y }, stub, to],
    [...base, { x: n.x, y: stub.y }, stub, to],
  ];
  for (const o of DETOUR_OFFSETS) {
    out.push(
      horizontal
        ? [...base, { x: n.x, y: stub.y + o }, { x: stub.x, y: stub.y + o }, stub, to]
        : [...base, { x: stub.x + o, y: n.y }, { x: stub.x + o, y: stub.y }, stub, to],
    );
  }
  return out.map(simplify);
}

/**
 * `t`は全部に共通の変換か、要素ごとの変換 (idから引く)。要素ごとの変換も、全部を同時に動かした
 * ものとして計画する。1つずつ動かすと、途中でほかの部品のピンに重なった配線がつながってしまうため。
 */
export function planTransform(
  sheet: Sheet,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
  ids: string[],
  t: Transform | ReadonlyMap<string, Transform>,
  opts: { follow: boolean; boxOf?: BoxOf },
): TransformPlan {
  const transformOf = (id: string): Transform | undefined => ("kind" in t ? t : t.get(id));
  const selected = new Set(ids.filter((id) => sheet.entities[id] && transformOf(id)));
  const rigidIds: string[] = [];
  const updates: Entity[] = [];
  const changedWires: TransformPlan["changedWires"] = [];
  const changed = (e: Entity) => {
    if (e.kind === "wire") changedWires.push({ id: e.id, points: e.points });
  };
  /** 形を変えずにエンティティ全体を変換する。 */
  const applyRigid = (id: string, by: Transform) => {
    const next = transformEntity(sheet.entities[id], by, opts.boxOf, selected);
    if (by.kind === "translate") rigidIds.push(id);
    else if (next) updates.push(next);
    if (next) changed(next);
  };

  selected.forEach((id) => applyRigid(id, transformOf(id)!));

  /** 動く部品の元のピンと、その部品の変換。 */
  const oldPins: { at: Point; by: Transform }[] = [];
  const pinsAfter: Point[] = [];
  /** 編集後の各ピンと、そのピンを持つ部品の位置 (ピンから外へ出る向きを決めるのに使う)。 */
  const afterPins: { at: Point; centre: Point }[] = [];
  for (const [id, e] of Object.entries(sheet.entities)) {
    if (e.kind !== "symbol") continue;
    const def = resolve(e);
    if (!def) continue;
    const moved = selected.has(id);
    const after = moved ? (transformEntity(e, transformOf(id)!) as Entity & SymbolInstance) : e;
    for (const pin of def.pins) {
      if (moved) oldPins.push({ at: transformLocal(pin.at, e), by: transformOf(id)! });
      const at = transformLocal(pin.at, after);
      pinsAfter.push(at);
      afterPins.push({ at, centre: after.at });
    }
  }

  if (opts.follow) {
    const stayingPins: Point[] = [];
    for (const [id, e] of Object.entries(sheet.entities)) {
      if (e.kind !== "symbol" || selected.has(id)) continue;
      const def = resolve(e);
      if (def) for (const pin of def.pins) stayingPins.push(transformLocal(pin.at, e));
    }
    type WireEntity = Extract<Entity, { kind: "wire" }>;
    const wires = Object.values(sheet.entities).filter(
      (e): e is WireEntity => e.kind === "wire" && !selected.has(e.id) && e.points.length >= 2,
    );
    const onPath = (p: Point, points: Point[]) =>
      points.some((b, i) => same(b, p) || (i > 0 && onSegment(p, points[i - 1], b)));
    const isDot = (w: WireEntity) => w.points.every((p) => same(p, w.points[0]));

    // 1) 両端とも同じ変換で動くものにつながった配線は、形を変えずに一緒に運ぶ。運ぶ配線の上に端がある配線も同じ
    //    (長さの無い配線が動かないピンの上にある場合は、ピン同士をつないでいた配線なので引き伸ばす側に回す)
    const carried = new Map<string, Transform>();
    /** 位置`p`にある端を動かす変換 (動かなければundefined)。 */
    const ridingBy = (p: Point): Transform | undefined => {
      const pin = oldPins.find((o) => same(o.at, p));
      if (pin) return pin.by;
      const under = wires.find((w) => carried.has(w.id) && onPath(p, w.points));
      return under && carried.get(under.id);
    };
    const riding = (p: Point) => !!ridingBy(p);
    /** 同じ位置にある、`by`とは別に動く部品の変換 (長さの無い配線がつなぐ相手)。 */
    const otherAt = (p: Point, by: Transform) => oldPins.find((o) => o.by !== by && same(o.at, p))?.by;
    for (let grew = true; grew; ) {
      grew = false;
      for (const w of wires) {
        if (carried.has(w.id)) continue;
        const by = ridingBy(w.points[0]);
        if (!by || ridingBy(w.points[w.points.length - 1]) !== by) continue;
        if (isDot(w) && (stayingPins.some((q) => same(q, w.points[0])) || otherAt(w.points[0], by))) continue;
        carried.set(w.id, by);
        grew = true;
      }
    }
    carried.forEach((by, id) => applyRigid(id, by));
    // 運ぶ配線の上の接続点とネットラベルも一緒に運ぶ
    for (const [id, e] of Object.entries(sheet.entities)) {
      if (selected.has(id) || (e.kind !== "junction" && e.kind !== "net_label")) continue;
      const under = wires.find((w) => carried.has(w.id) && onPath(e.at, w.points));
      if (under) {
        const by = carried.get(under.id)!;
        carried.set(id, by);
        applyRigid(id, by);
      }
    }

    // 2) 動かない側のもの (接続点・ネットラベル・ほかの配線の端・動かない部品のピン)
    const fixedMarks: Point[] = [...stayingPins];
    for (const [id, e] of Object.entries(sheet.entities)) {
      if (selected.has(id) || carried.has(id)) continue;
      if (e.kind === "junction" || e.kind === "net_label") fixedMarks.push(e.at);
    }
    const fixedEnds = (selfId: string): Point[] =>
      wires
        .filter((w) => w.id !== selfId && !carried.has(w.id))
        .flatMap((w) => [w.points[0], w.points[w.points.length - 1]])
        .filter((p) => !riding(p));
    /** 同じ位置に、ほかの動かない配線が通っているか (端でも途中でも)。 */
    const wireThrough = (p: Point, selfId: string) =>
      wires.some((w) => w.id !== selfId && !carried.has(w.id) && onPath(p, w.points));

    /** 共有された位置から、すでに線を足した配線があるか (足すのは1本だけ)。 */
    const extendedFrom: Point[] = [];
    /** 配線の末尾の端を`by`で動かした点列 (動かさなければnull)。 */
    const followEnd = (e: WireEntity, ordered: Point[], by: Transform): Point[] | null => {
      const end = ordered[ordered.length - 1];
      const to = transformPoint(end, by);
      if (same(to, end)) return null;
      const marks = [...fixedMarks, ...fixedEnds(e.id)];
      // 元の配線に乗っていたもの。追従後の経路も必ずここを通す (つながりを切らない)
      const kept = marks.filter((q) => !same(q, end) && onPath(q, ordered));
      // 動く端と同じ位置でつながっていれば端を引き剥がさず、元の位置を通ったままピンまで線を足す
      const shared = !isDot(e) && (marks.some((q) => same(q, end)) || wireThrough(end, e.id));
      if (shared && extendedFrom.some((q) => same(q, end))) return null;
      if (shared) extendedFrom.push(end);
      // 新しく触れてはいけないもの: ほかのピン、元の配線に乗っていなかった接続点・配線の端
      const far = ordered[0];
      const avoid = [
        ...afterPins.map((pin) => pin.at).filter((q) => !stayingPins.some((s) => same(s, q)) || !onPath(q, ordered)),
        ...marks.filter((q) => !onPath(q, ordered)),
      ].filter((q) => !same(q, to) && !same(q, far));
      const keeps = (c: Point[]) => kept.every((q) => onPath(q, c));
      const clear = (c: Point[]) => !avoid.some((q) => onPath(q, c));
      const centre = afterPins.find(({ at }) => same(at, to))?.centre;
      const candidates = [
        shared ? extend(ordered, to) : rubberBand(ordered, to),
        ...(shared ? [] : detours(ordered.slice(0, -1), to, centre)),
        extend(ordered, to),
        ...detours(ordered, to, centre),
      ];
      const choice =
        candidates.find((c) => keeps(c) && clear(c)) ?? candidates.find(keeps) ?? extend(ordered, to);
      return choice.map((p) => ({ ...p }));
    };
    for (const e of wires) {
      if (carried.has(e.id)) continue;
      const last = ridingBy(e.points[e.points.length - 1]);
      // 長さの無い配線は片方の端だけを引く。両側の部品が別々に動くときは、もう一方の端も引く
      const first = isDot(e) && last ? otherAt(e.points[0], last) : ridingBy(e.points[0]);
      let points = e.points;
      if (last) points = followEnd(e, points, last) ?? points;
      // 追従する端が末尾になる向きで計算し、元の向きに戻す
      if (first) points = followEnd(e, [...points].reverse(), first)?.reverse() ?? points;
      if (points === e.points) continue;
      const next: Entity = { ...e, points };
      updates.push(next);
      changed(next);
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

/** 計画を当てたあとのシート (図面は書き換えない。接続点の過不足を調べるのに使う)。 */
export function applyPlan(sheet: Sheet, plan: TransformPlan, t: Transform): Sheet {
  const entities = { ...sheet.entities };
  for (const id of plan.rigidIds) {
    const next = entities[id] && transformEntity(entities[id], t);
    if (next) entities[id] = next;
  }
  for (const e of plan.updates) entities[e.id] = e;
  return { ...sheet, entities };
}
