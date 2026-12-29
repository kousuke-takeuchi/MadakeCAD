// 部品の移動・90度回転・反転に、ピンにつながった配線を追従させる計画を作る純関数。
// ドラッグ中のプレビューと、離したときの確定の両方がこれを使う。Rust側の
// `src-tauri/crates/madake-base/src/transform.rs` (MCP・Link API・madakeコマンド) と同じ手順で、
// 結果も同じになる (madake-coreの`tests/fixtures/wire_follow_cases.json` を両方のテストが読む)。
// 図面は書き換えず、Engine に流す Command (move_entities / update_entity) の材料を返す。
// ジャンクションの追加・削除は呼び出し側の役目。座標は用紙mm (左上原点、Y下向き)。
import { throughPinKey, transformLocal } from "../canvas/dynamicSymbol";
import { crosses, isCable, isRunCable } from "../canvas/cable";
import { shapeBounds } from "../canvas/shapes";
import type { Command, Entity, PinDef, Point, Sheet, SymbolDef, SymbolInstance, Wire } from "../ipc";
import { assign, Bodies, bodyOf, forks, fromInside, groups, Marks, untangle, ways, type Body, type Lane, type Mark, type Wall } from "./wireLanes";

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
  /** 配線の途中や角に載っていたピンへ、元の位置から足す配線。idは写した配線のもので、確定するときに決める。 */
  links: Wire[];
  /** 足す接続点の位置 (ピンが離れた元の位置で配線どうしをつなぐ所と、追従した線が自分から枝分かれする所)。 */
  ties: Point[];
  /** 枝分かれが無くなって要らなくなった接続点。 */
  stale: string[];
}

const GRID = 2.5;
/** 接続とみなす距離 (Rust側のネットリストと同じ)。 */
const CONNECT_EPS = 0.01;
/** 水平・垂直の判定誤差。 */
const AXIS_EPS = 1e-9;

const same = (a: Point, b: Point) =>
  (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y) <= CONNECT_EPS * CONNECT_EPS;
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
  // 区間の範囲の外なら、計算しなくても載っていない
  if (p.x < Math.min(a.x, b.x) - CONNECT_EPS || p.x > Math.max(a.x, b.x) + CONNECT_EPS) return false;
  if (p.y < Math.min(a.y, b.y) - CONNECT_EPS || p.y > Math.max(a.y, b.y) + CONNECT_EPS) return false;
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

  /** 動く部品の元のピンと、その部品の変換。 */
  const oldPins: OldPin[] = [];
  const stayingPins: Point[] = [];
  const pinsAfter: Point[] = [];
  /** 編集後の各ピンと、そのピンを持つ部品の位置 (ピンから外へ出る向きを決めるのに使う)。 */
  const afterPins: { at: Point; centre: Point }[] = [];
  const movingPins: MovingPin[] = [];
  const sides: PinSide[] = [];
  /** 部品の中でつながっているピンの組 (端子台の左右など)。`sides`の番号。 */
  const pinLinks: [number, number][] = [];
  /** 部品の範囲 (動く前、動いた後)。 */
  const bodiesBefore: Body[] = [];
  const bodiesAfter: Body[] = [];
  // 結果が図面の並びに左右されないよう、idの順に見る (Rust側と同じ順)
  const ordered = Object.values(sheet.entities).sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  for (const e of ordered) {
    if (e.kind !== "symbol") continue;
    const def = resolve(e);
    if (!def) continue;
    const moved = selected.has(e.id);
    const after = moved ? (transformEntity(e, transformOf(e.id)!) as Entity & SymbolInstance) : e;
    const olds = def.pins.map((pin) => transformLocal(pin.at, e));
    const news = moved ? def.pins.map((pin) => transformLocal(pin.at, after)) : olds;
    const body = bodyOf(news);
    const bodyBefore = bodyOf(olds);
    if (bodyBefore) bodiesBefore.push(bodyBefore);
    if (body) bodiesAfter.push(body);
    const through = new Map<string, number>();
    def.pins.forEach((pin, i) => {
      const key = throughPinKey(e, def, pin.number);
      const first = through.get(key);
      if (first === undefined) through.set(key, sides.length);
      else pinLinks.push([first, sides.length]);
      if (moved) {
        oldPins.push({ at: olds[i], by: transformOf(e.id)! });
        movingPins.push({ from: olds[i], to: news[i], centre: after.at });
      } else stayingPins.push(olds[i]);
      sides.push({ moved, at: olds[i], after: news[i], old: outwardOf(pin, e), out: outwardOf(pin, after), body });
      pinsAfter.push(news[i]);
      afterPins.push({ at: news[i], centre: after.at });
    });
  }

  const plan: TransformPlan = { rigidIds, updates, changedWires, pinsAfter, links: [], ties: [], stale: [] };
  if (!opts.follow) {
    selected.forEach((id) => applyRigid(id, transformOf(id)!));
    return plan;
  }

  const everyWire = ordered.filter((e): e is WireEntity => e.kind === "wire" && e.points.length >= 2);
  const isDot = (w: WireEntity) => w.points.every((p) => same(p, w.points[0]));
  const marksOf = ordered.filter((e) => e.kind === "junction" || e.kind === "net_label");

  // 1) 両端とも同じ変換で動くものにつながった配線は、形を変えずに一緒に運ぶ。運ぶ配線の上に端がある配線も同じ
  //    (長さの無い配線が動かないピンの上にある場合は、ピン同士をつないでいた配線なので引き伸ばす側に回す。
  //    途中に動かないピンが載っている配線も、運ぶとそのピンから離れるので引き伸ばす)。
  const carried = new Map<string, Transform>();
  const carriedWires: { id: string; points: Point[]; by: Transform }[] = [];
  const taken = new Set<string>();
  /** 部品と一緒に選んで動かす接続点とネットラベル。 */
  const movingDots: OldPin[] = [];
  const carry = (w: WireEntity, by: Transform) => {
    if (taken.has(w.id)) return;
    taken.add(w.id);
    carriedWires.push({ id: w.id, points: w.points, by });
    if (!selected.has(w.id)) carried.set(w.id, by);
  };
  /** 位置`p`にある端を動かす変換 (動かなければundefined)。 */
  const ridingBy = (p: Point): Transform | undefined =>
    (oldPins.find((o) => same(o.at, p)) ?? carriedWires.find((w) => onPath(p, w.points)) ?? movingDots.find((d) => same(d.at, p)))?.by;
  const riding = (p: Point) => !!ridingBy(p);
  /** 同じ位置にある、`by`とは別に動く部品の変換 (長さの無い配線がつなぐ相手)。 */
  const otherAt = (p: Point, by: Transform) => oldPins.find((o) => o.by !== by && same(o.at, p))?.by;
  const carryAll = () => {
    for (let grew = true; grew; ) {
      grew = false;
      for (const w of everyWire) {
        if (taken.has(w.id)) continue;
        const by = ridingBy(w.points[0]);
        if (!by || ridingBy(w.points[w.points.length - 1]) !== by || (selected.has(w.id) && transformOf(w.id) !== by)) continue;
        if (stayingPins.some((q) => onMiddle(q, w.points))) continue;
        if (isDot(w) && (stayingPins.some((q) => same(q, w.points[0])) || otherAt(w.points[0], by))) continue;
        carry(w, by);
        grew = true;
      }
    }
  };
  carryAll();
  // 動く部品のピンだけを結ぶ配線の集まり (スターの中性点など) は、ピンの無い分かれ目も含めて丸ごと運ぶ
  for (const { members, by } of islands(everyWire, marksOf.map((e) => e.at), oldPins, stayingPins)) {
    if (members.some((w) => selected.has(w.id) && transformOf(w.id) !== by)) continue;
    if (landsOnOthers(members, by, everyWire, marksOf, stayingPins, (p) => oldPins.some((o) => same(o.at, p)))) continue;
    for (const w of members) carry(w, by);
  }
  // 部品と一緒に選んだ配線・接続点・ラベルのうち、動かないものにつながっているものは、選んでいないときと同じに
  // 扱う (動く側の端だけが付いてくる)。残りは選んだとおりに動かし、つながっている配線の端を連れていく
  if (oldPins.length) {
    for (const id of heldBack(everyWire, marksOf, selected, taken, oldPins, stayingPins)) {
      const e = sheet.entities[id];
      const [by, at] = [transformOf(id)!, e.kind === "junction" || e.kind === "net_label" ? e.at : null];
      // その場で向きだけを変えるラベルは、つながりが変わらない
      if (!at || !same(transformPoint(at, by), at)) selected.delete(id);
    }
    for (const w of everyWire) if (selected.has(w.id)) carry(w, transformOf(w.id)!);
    for (const e of marksOf) if (selected.has(e.id)) movingDots.push({ at: e.at, by: transformOf(e.id)! });
    carryAll();
  }
  const wires = everyWire.filter((w) => !selected.has(w.id));
  selected.forEach((id) => applyRigid(id, transformOf(id)!));
  carried.forEach((by, id) => applyRigid(id, by));
  // 運ぶ配線の上の接続点とネットラベルも一緒に運ぶ。ピンに直接置いたネットラベルも、ほかにつながるものが
  // 無ければ運ぶ (残すとピンの線番や行き先が無くなる)
  const onlyOnPin = (e: Entity & { at: Point }) =>
    e.kind === "net_label" && !stayingPins.some((q) => same(q, e.at)) && !everyWire.some((w) => !taken.has(w.id) && onPath(e.at, w.points));
  for (const e of marksOf) {
    if (selected.has(e.id)) continue;
    const under = carriedWires.find((w) => onPath(e.at, w.points)) ?? (onlyOnPin(e) ? oldPins.find((o) => same(o.at, e.at)) : undefined);
    if (under) {
      carried.set(e.id, under.by);
      applyRigid(e.id, under.by);
    }
  }

  // 2) 動かない側のもの (接続点・ネットラベル・ほかの配線の端・動かない部品のピン)
  const resting = wires.filter((w) => !carried.has(w.id));
  const fixedMarks: Point[] = [...stayingPins];
  for (const e of marksOf) if (!selected.has(e.id) && !carried.has(e.id)) fixedMarks.push(e.at);
  /** 動かない配線の端と、その持ち主。 */
  const restingEnds = resting
    .flatMap((w) => [w.points[0], w.points[w.points.length - 1]].map((at) => ({ owner: w.id, at })))
    .filter((end) => !riding(end.at));
  const joints = jointsOf(ordered, (id) => transformOf(id) ?? carried.get(id), selected, carried, changedWires, sides.map((s) => s.at), pinLinks);
  // 追従する配線が触れてはいけない印: 編集後のピン、動かないもの、一緒に運んだもの
  // (動かしたピンと一緒に運んだものは、元から同じつながりなら触れてもつながりは変わらない)
  const marks = new Marks([
    ...[...fixedMarks, ...restingEnds.map((end) => end.at)].map((at) => ({ at, net: null })),
    ...pinsAfter.map((at, i) => ({ at, net: joints.pins[i] })),
    ...joints.moved,
  ]);

  const before = new Bodies(bodiesBefore);
  const lanes: Lane[] = [];
  const laneWires: { wire: WireEntity; reversed: boolean }[] = [];
  // 一緒に運ぶ配線が、動いた先で別のネットのピンや接続点の上を通るなら、両端はそのままで形だけを変える
  const strangers = new Marks([
    ...pinsAfter.map((at, i) => ({ at, net: joints.pins[i] })),
    ...joints.still,
    ...restingEnds.map((end) => ({ at: end.at, net: joints.netOf(end.owner) })),
  ]);
  for (const w of everyWire) {
    if (!taken.has(w.id)) continue;
    const by = transformOf(w.id) ?? carried.get(w.id)!;
    const path = w.points.map((p) => transformPoint(p, by));
    const ends = [path[0], path[path.length - 1]];
    if (strangers.touched(path, joints.netOf(w.id), ends) === 0) continue;
    // 途中でつながっているもの (動く先で必ず通る場所)
    const riders = [
      ...marksOf.map((e) => e.at),
      ...movingPins.map((m) => m.from),
      ...everyWire.filter((o) => o.id !== w.id).flatMap((o) => [o.points[0], o.points[o.points.length - 1]]),
    ].filter((p) => onMiddle(p, w.points)).map((p) => transformPoint(p, by));
    const outOf = (end: Point, next: Point) => {
      const side = sides.find((s) => s.moved && same(s.at, end));
      return side && !(side.old && fromInside(next, end, side.old)) ? side : undefined;
    };
    const owner = outOf(w.points[w.points.length - 1], w.points[w.points.length - 2]);
    lanes.push({
      net: joints.netOf(w.id),
      options: [path],
      must: riders.map((p) => [p]),
      free: [...ends, ...riders],
      before: w.points,
      outward: owner?.out ?? null,
      farOutward: outOf(w.points[0], w.points[1])?.out ?? null,
      body: owner?.body ?? null,
      overBefore: before.over(w.points),
    });
    laneWires.push({ wire: w, reversed: false });
  }
  if (lanes.length) {
    const bent = new Set(laneWires.map((l) => l.wire.id));
    plan.rigidIds = rigidIds.filter((id) => !bent.has(id));
    plan.updates = updates.filter((e) => !bent.has(e.id));
    plan.changedWires = changedWires.filter((w) => !bent.has(w.id));
  }

  const restingBoxes = resting.map((w) => boxOf(w.points));
  /** 共有された位置から、すでに線を足した配線があるか (足すのは1本だけ)。 */
  const extendedFrom: Point[] = [];
  /**
   * 配線`w`の末尾の端を`by`で動かすときの、形の候補と条件 (動かさなければnull)。
   * `path`は末尾が動く端になる向きの点列で、`pulled`なら反対側の端はすでに引いてある。
   */
  const laneOf = (w: WireEntity, path: Point[], by: Transform, pulled: boolean): Lane | null => {
    const end = path[path.length - 1];
    const to = transformPoint(end, by);
    if (same(to, end)) return null;
    // 元の配線に乗っていたもの
    // 線を囲む矩形の外にあるものは、1区間ずつ調べない
    const box = boxOf(path);
    const onIt: Point[] = [];
    for (const q of fixedMarks) if (inBox(q, box) && onPath(q, path)) onIt.push(q);
    for (const e of restingEnds) if (e.owner !== w.id && inBox(e.at, box) && onPath(e.at, path)) onIt.push(e.at);
    // 動く端と同じ位置でつながっていれば端を引き剥がさず、元の位置を通ったままピンまで線を足す
    const through = resting.filter((o, k) => o.id !== w.id && inBox(end, restingBoxes[k]) && onPath(end, o.points));
    const shared = !isDot(w) && (through.length > 0 || onIt.some((q) => same(q, end)));
    if (shared) {
      // ピンが、ここでつながっている配線 (形の変わらないもの) の上を滑っただけなら、線を足さなくてもつながっている
      const rests = (o: WireEntity) =>
        [o.points[0], o.points[o.points.length - 1]].every((p) => same(p, end) || !riding(p));
      const slid = resting.some((o) => rests(o) && onPath(end, o.points) && onPath(to, o.points));
      const taken = extendedFrom.some((q) => same(q, end));
      if (slid || !taken) extendedFrom.push(end);
      if (slid || taken) return null;
    }
    // 追従後の経路も必ず通す場所 (つながりを切らない)。途中に載っていた動くピンは、その元の位置か
    // 動いた後の位置を通せばよい (元の位置を通るなら `attachMiddlePins` がそこからピンまでつなぐ)
    const must: Point[][] = onIt.filter((q) => !same(q, end)).map((q) => [q]);
    for (const m of movingPins) if (onMiddle(m.from, path)) must.push([m.from, m.to]);
    if (shared) must.push([end]);
    const free = [to, path[0], ...onIt];
    const centre = afterPins.find(({ at }) => same(at, to))?.centre;
    const candidates = [
      shared ? extend(path, to) : rubberBand(path, to),
      ...(shared ? [] : detours(path.slice(0, -1), to, centre)),
      extend(path, to),
      ...detours(path, to, centre),
    ]
      .map((c) => untangle(c, must))
      .filter((c) => must.every((group) => group.some((p) => onPath(p, c))));
    const clear = candidates.filter((c) => marks.touched(c, null, free) === 0);
    const options = [...clear, ...candidates.filter((c) => !clear.includes(c))];
    if (!options.length) options.push(extend(path, to));
    // 元から部品の内側へ入っていた配線は、そのままにする
    const owner = sides.find((s) => s.moved && same(s.at, end));
    const far = sides.find((s) => s.moved === pulled && same(s.after, path[0]));
    const inward = (s: PinSide, next: Point) => !!s.old && fromInside(next, s.at, s.old);
    return {
      net: joints.netOf(w.id),
      options,
      must,
      free,
      before: path,
      outward: owner && !inward(owner, path[path.length - 2]) ? owner.out : null,
      farOutward: far && (pulled || !inward(far, path[1])) ? far.out : null,
      body: owner?.body ?? null,
      overBefore: before.over(w.points),
    };
  };
  for (const e of resting) {
    const last = ridingBy(e.points[e.points.length - 1]);
    // 長さの無い配線は片方の端だけを引く。両側の部品が別々に動くときは、もう一方の端も引く
    const first = isDot(e) && last ? otherAt(e.points[0], last) : ridingBy(e.points[0]);
    const tail = last ? laneOf(e, e.points, last, false) : null;
    // 追従する端が末尾になる向きで計算し、元の向きに戻す
    const head = first ? laneOf(e, [...(tail?.options[0] ?? e.points)].reverse(), first, !!last) : null;
    if (head && tail) {
      head.must.push(...tail.must);
      head.free.push(...tail.free);
      head.before = e.points;
      const kept = head.options.filter((c) => head.must.every((group) => group.some((p) => onPath(p, c))));
      if (kept.length) head.options = kept;
    }
    const lane = head ?? tail;
    if (!lane) continue;
    lanes.push(lane);
    laneWires.push({ wire: e, reversed: !!head });
  }
  const following = new Set(laneWires.map((l) => l.wire.id));
  const walls = joints.walls.filter((w) => !following.has(w.id)) as Wall[];
  assign(lanes, walls, marks, bodiesAfter).forEach((shape, i) => {
    const { wire, reversed } = laneWires[i];
    plan.ties.push(...forks(shape).map((p) => ({ ...p })));
    walls.push({ net: lanes[i].net, points: shape });
    const points = (reversed ? [...shape].reverse() : shape).map((p) => ({ ...p }));
    plan.updates.push({ ...wire, points });
    plan.changedWires.push({ id: wire.id, points });
  });
  attachMiddlePins(resting, movingPins, fixedMarks, joints, walls, marks, bodiesAfter, plan);
  plan.stale = spentDots(ordered, (id) => selected.has(id) || carried.has(id), plan);
  if ("kind" in t) followCableLines(ordered, t, selected, plan);
  return plan;
}

type WireEntity = Extract<Entity, { kind: "wire" }>;

/**
 * 選んでいない定義線ケーブルで、横切っていた芯の配線が定義線から外れるものは、定義線も同じ変形で動かす
 * (動かした先で全部の芯を横切るときだけ。Rustの`follow_cable_lines`と同じ)。
 */
function followCableLines(entities: Entity[], t: Transform, selected: ReadonlySet<string>, plan: TransformPlan): void {
  const changed = new Map(plan.changedWires.map((w) => [w.id, w.points]));
  const wires = new Map(entities.flatMap((e) => (e.kind === "wire" ? [[e.id, e.points] as const] : [])));
  for (const c of entities) {
    if (!isCable(c) || isRunCable(c) || selected.has(c.id) || c.points.length !== 2) continue;
    const [a, b] = c.points;
    const crossed = (c.cores ?? []).flatMap((k) => {
      const old = k.wire ? wires.get(k.wire) : undefined;
      return old && crosses(a, b, old) ? [{ id: k.wire!, old }] : [];
    });
    const crossesAll = (p: Point, q: Point) => crossed.every(({ id, old }) => crosses(p, q, changed.get(id) ?? old));
    if (crossesAll(a, b)) continue;
    const [p, q] = [transformPoint(a, t), transformPoint(b, t)];
    if (crossesAll(p, q)) plan.updates.push({ ...c, points: [p, q] });
  }
}

/** 動く部品の元のピンと、その部品の変換。 */
interface OldPin {
  at: Point;
  by: Transform;
}

/**
 * ピンを除いてつながっている配線の集まりのうち、同じ変換で動くピンだけに2か所以上で触れるもの。
 * 動かないピンに触れるものと、何にもつながらない端を持つものは含まない。ピンに1か所だけ触れるもの
 * (ラベルへの引き出し線など) は、部品との距離を変えられるように引き伸ばす。`marks`は接続点とネットラベルの位置。
 */
function islands(wires: WireEntity[], marks: Point[], oldPins: OldPin[], stayingPins: Point[]): { members: WireEntity[]; by: Transform }[] {
  const found: { members: WireEntity[]; by: Transform }[] = [];
  const atPin = (p: Point) => oldPins.some((o) => same(o.at, p));
  const boxes = wires.map((w) => boxOf(w.points));
  /** 調べた配線と、どの配線から調べ始めたか (1始まり)。 */
  const seen = new Int32Array(wires.length);
  const ends = (w: WireEntity) => [w.points[0], w.points[w.points.length - 1]];
  wires.forEach((first, n) => {
    if (seen[n] || !ends(first).some(atPin)) return;
    seen[n] = n + 1;
    const members = [n];
    const touched: OldPin[] = [];
    for (let i = 0; i < members.length; i++) {
      const w = wires[members[i]];
      const box = boxes[members[i]];
      if (stayingPins.some((p) => inBox(p, box) && onPath(p, w.points))) return;
      for (const o of oldPins) {
        if (!inBox(o.at, box) || !onPath(o.at, w.points)) continue;
        if (touched.length && touched[0].by !== o.by) return;
        if (!touched.some((q) => same(q.at, o.at))) touched.push(o);
      }
      const on = marks.filter((p) => inBox(p, box) && onPath(p, w.points) && !atPin(p));
      // ピンにも接続点にもラベルにもつながっていない端 (ほかの配線に触れていれば外す)
      const loose = ends(w).filter((p) => !atPin(p) && !on.some((q) => same(p, q)));
      const tips = ends(w).filter((p) => !atPin(p));
      for (let k = 0; k < wires.length; k++) {
        const b = boxes[k];
        if (k === members[i] || box.x > b.x1 || b.x > box.x1 || box.y > b.y1 || b.y > box.y1) continue;
        const { points } = wires[k];
        const met = tips.filter((p) => onPath(p, points));
        for (const p of met) if (loose.includes(p)) loose.splice(loose.indexOf(p), 1);
        if (seen[k] === n + 1) continue;
        if (!met.length && !on.some((p) => onPath(p, points)) && !ends(wires[k]).some((p) => onPath(p, w.points) && !atPin(p))) continue;
        // 先に調べて、運べないと分かった集まりの続き
        if (seen[k]) return;
        seen[k] = n + 1;
        members.push(k);
      }
      if (loose.length) return;
    }
    if (touched.length >= 2) found.push({ members: members.map((k) => wires[k]), by: touched[0].by });
  });
  return found;
}

/** 点列を囲む矩形 (接続とみなす距離だけ広げる)。 */
interface Reach {
  x: number;
  y: number;
  x1: number;
  y1: number;
}

function boxOf(points: Point[]): Reach {
  const box = { x: Infinity, y: Infinity, x1: -Infinity, y1: -Infinity };
  for (const p of points) {
    box.x = Math.min(box.x, p.x - CONNECT_EPS);
    box.y = Math.min(box.y, p.y - CONNECT_EPS);
    box.x1 = Math.max(box.x1, p.x + CONNECT_EPS);
    box.y1 = Math.max(box.y1, p.y + CONNECT_EPS);
  }
  return box;
}

const inBox = (p: Point, b: Reach) => p.x >= b.x && p.x <= b.x1 && p.y >= b.y && p.y <= b.y1;

/**
 * 選んだ配線・接続点・ネットラベルのうち、動かないものにつながっているもののid。
 *
 * 配線は、端が動かないピンや、選んでいない配線 (その端か途中) に載っていれば当てはまる。途中では、動かないピンと、
 * 動かない配線の途中でもある接続点・ラベルに載っているときに当てはまる (選んでいない配線の端が途中に載っている
 * だけなら、その端が付いてくるので当てはまらない)。当てはまった配線は、途中につながるものを動かさない側になる。
 */
function heldBack(
  wires: WireEntity[],
  marks: Extract<Entity, { kind: "junction" | "net_label" }>[],
  selected: ReadonlySet<string>,
  taken: ReadonlySet<string>,
  oldPins: OldPin[],
  stayingPins: Point[],
): Set<string> {
  const held = new Set<string>();
  const still = (w: WireEntity) => held.has(w.id) || !(selected.has(w.id) || taken.has(w.id));
  const picked = marks.filter((e) => selected.has(e.id));
  const heldAt = (p: Point, end: boolean): boolean => {
    if (oldPins.some((o) => same(o.at, p))) return false;
    if (stayingPins.some((q) => same(q, p))) return true;
    const tip = end && !picked.some((e) => same(e.at, p));
    return wires.some(
      (w) =>
        still(w) &&
        (onMiddle(p, w.points) || (tip && !held.has(w.id) && (same(w.points[0], p) || same(w.points[w.points.length - 1], p)))),
    );
  };
  for (let grew = true; grew; ) {
    grew = false;
    for (const w of wires) {
      if (!selected.has(w.id) || taken.has(w.id) || held.has(w.id)) continue;
      const stays =
        heldAt(w.points[0], true) ||
        heldAt(w.points[w.points.length - 1], true) ||
        stayingPins.some((q) => onMiddle(q, w.points)) ||
        marks.some((e) => onMiddle(e.at, w.points) && heldAt(e.at, false));
      if (!stays) continue;
      held.add(w.id);
      grew = true;
    }
    for (const e of picked) {
      if (held.has(e.id) || !heldAt(e.at, false)) continue;
      held.add(e.id);
      grew = true;
    }
  }
  return held;
}

/** 集まりを丸ごと動かすと、ピンの無い分かれ目や端が、動かないピン・接続点・ラベル・ほかの配線の上に載るか。 */
function landsOnOthers(
  members: WireEntity[],
  by: Transform,
  wires: WireEntity[],
  marks: Extract<Entity, { kind: "junction" | "net_label" }>[],
  stayingPins: Point[],
  atPin: (p: Point) => boolean,
): boolean {
  const ids = new Set(members.map((w) => w.id));
  const onMembers = (p: Point) => members.some((w) => onPath(p, w.points));
  const own = marks.filter((e) => onMembers(e.at));
  const spots = [...own.map((e) => e.at), ...members.flatMap((w) => [w.points[0], w.points[w.points.length - 1]])]
    .filter((p) => !atPin(p))
    .map((p) => transformPoint(p, by));
  return spots.some(
    (p) =>
      stayingPins.some((q) => same(p, q)) ||
      marks.some((e) => !own.includes(e) && same(p, e.at)) ||
      wires.some((w) => !ids.has(w.id) && onPath(p, w.points)),
  );
}

/** 動かすピン: 元の位置、動いた後の位置、動いた後の部品の位置。 */
interface MovingPin {
  from: Point;
  to: Point;
  centre: Point;
}

/** ピンの位置と部品の外へ出る向き (動く前、動いた後)、動いた後の部品の範囲。 */
interface PinSide {
  moved: boolean;
  at: Point;
  after: Point;
  old: Point | null;
  out: Point | null;
  body: Body | null;
}

/** 点`p`が点列の上にあるか (端を含む)。 */
export const onPath = (p: Point, points: Point[]) =>
  points.some((b, i) => same(b, p) || (i > 0 && onSegment(p, points[i - 1], b)));

/** 点`p`が、点列の端ではない場所 (途中の曲がり角を含む) にあるか。 */
const onMiddle = (p: Point, points: Point[]) =>
  !same(points[0], p) && !same(points[points.length - 1], p) && onPath(p, points);

const DIRECTIONS = { up: { x: 0, y: -1 }, down: { x: 0, y: 1 }, left: { x: -1, y: 0 }, right: { x: 1, y: 0 } };

/** ピンから部品の外へ出る向き (用紙の座標)。ピンの向きが部品の基準位置の側を向いているときは、分からないとする。 */
function outwardOf(pin: PinDef, inst: SymbolInstance): Point | null {
  const d = pin.dir && DIRECTIONS[pin.dir];
  if (!d || pin.at.x * d.x + pin.at.y * d.y <= 0) return null;
  return transformLocal(d, { ...inst, at: { x: 0, y: 0 } });
}

/** 編集前の図面のつながりと、編集後の配線の位置。 */
interface Joints {
  netOf: (wireId: string) => number;
  /** 編集後の配線 (追従する配線は編集前の形)。 */
  walls: (Wall & { id: string })[];
  /** 選んだもの・一緒に運んだものの、編集後の接続点・ラベル・配線の端と、つながりの番号。 */
  moved: { at: Point; net: number }[];
  /** 動かない接続点・ラベルと、つながりの番号。 */
  still: Mark[];
  /** すべてのピンのつながりの番号 (`TransformPlan.pinsAfter`と同じ並び)。 */
  pins: number[];
}

function jointsOf(
  entities: Entity[],
  transformOf: (id: string) => Transform | undefined,
  selected: ReadonlySet<string>,
  carried: ReadonlyMap<string, Transform>,
  changedWires: TransformPlan["changedWires"],
  pins: Point[],
  pinLinks: [number, number][],
): Joints {
  const all = entities.filter((e): e is WireEntity => e.kind === "wire" && e.points.length >= 2);
  const dots = entities.filter((e) => e.kind === "junction" || e.kind === "net_label");
  const nets = groups(
    all.map((w) => w.points),
    [...dots.map((d) => d.at), ...pins],
    pinLinks.map(([a, b]) => [dots.length + a, dots.length + b]),
  );
  const moves = (id: string) => selected.has(id) || carried.has(id);
  const moved: Joints["moved"] = [];
  const still: Mark[] = [];
  dots.forEach((d, i) => {
    if (moves(d.id)) moved.push({ at: transformPoint(d.at, transformOf(d.id)!), net: nets.points[i] });
    else still.push({ at: d.at, net: nets.points[i] });
  });
  const changed = new Map(changedWires.map((w) => [w.id, w.points]));
  const walls = all.map((w, i) => ({ id: w.id, net: nets.wires[i], points: changed.get(w.id) ?? w.points }));
  for (const w of walls) {
    if (moves(w.id)) moved.push({ at: w.points[0], net: w.net }, { at: w.points[w.points.length - 1], net: w.net });
  }
  const netById = new Map(walls.map((w) => [w.id, w.net]));
  return { netOf: (id) => netById.get(id) ?? -1, walls, moved, still, pins: nets.points.slice(dots.length) };
}

/**
 * 動かしたピンが配線の途中や角に載っていたとき (ネットリストではつながっている)、離れたピンを
 * 元の位置からつなぎ直す。`resting` は一緒には運ばない配線、`fixedMarks` は動かないピン・接続点・ラベル。
 *
 * - 途中に載っていた配線がすべて動いた後のピンの上も通るなら、何もしない (配線に沿って動いただけ)
 * - 元の位置とピンの両方を通る配線があれば (その位置に端がある配線が伸びた場合)、元の位置で
 *   交わる配線どうしを接続点でつなぐ
 * - どちらでもなければ、元の位置からピンまで直角の配線を足す。曲がりは1か所まで。それではほかの
 *   ピンや配線の端に触れるときだけ、部品の外側から回り込む (`detours`)
 */
function attachMiddlePins(
  resting: WireEntity[],
  movingPins: MovingPin[],
  fixedMarks: Point[],
  joints: Joints,
  walls: Wall[],
  marks: Marks,
  bodies: Body[],
  plan: TransformPlan,
): void {
  const reshaped = new Map(plan.changedWires.map((w) => [w.id, w.points]));
  /** 編集後の点列 (`resting`と同じ並び。後ろに足した配線が続く)。 */
  const paths = resting.map((w) => reshaped.get(w.id) ?? w.points);
  const lanes: Lane[] = [];
  const models: WireEntity[] = [];
  const done: Point[] = [];
  for (const { from, to, centre } of movingPins) {
    if (same(from, to) || done.some((p) => same(p, from))) continue;
    done.push(from);
    const through = resting.flatMap((w, i) => (onMiddle(from, w.points) ? [i] : []));
    if (through.every((i) => onPath(to, paths[i]))) continue;
    if (paths.some((p) => onPath(from, p) && onPath(to, p))) {
      if (paths.filter((p) => onPath(from, p)).length >= 2) plan.ties.push({ ...from });
      // 足した配線を頼りにするなら、その配線は形を変えてもここを通す
      lanes.forEach((lane, i) => {
        const path = paths[resting.length + i];
        if (onPath(from, path) && onPath(to, path)) lane.must.push([from], [to]);
      });
      continue;
    }
    // 触れてはいけないもの: 載っていた配線の上にないピン・接続点・ラベル・配線の端
    const own = (q: Point) => through.some((i) => onPath(q, resting[i].points) || onPath(q, paths[i]));
    // 同じ配線に載っていたピンの行き先は同じネットなので、触れてもよい
    const partner = (q: Point) => movingPins.some((m) => same(m.to, q) && own(m.from));
    const avoid = [...plan.pinsAfter, ...fixedMarks, ...paths.flatMap((p) => [p[0], p[p.length - 1]])].filter(
      (q) => !same(q, to) && !same(q, from) && !own(q) && !partner(q),
    );
    const clear = (c: Point[]) => !avoid.some((q) => onPath(q, c));
    // 載っていた配線に重ねて引かない
    const apart = (c: Point[]) => {
      const half = { x: (c[0].x + c[1].x) / 2, y: (c[0].y + c[1].y) / 2 };
      return !through.some((i) => onPath(half, paths[i]));
    };
    const candidates = [
      ...[
        { x: from.x, y: to.y },
        { x: to.x, y: from.y },
      ].map((corner) => simplify([from, corner, to])),
      ...detours([from], to, centre),
    ];
    const points = candidates.find((c) => clear(c) && apart(c)) ?? candidates.find(clear) ?? candidates[0];
    paths.push(points);
    lanes.push({
      net: joints.netOf(resting[through[0]].id),
      options: [points, ...candidates.filter((c) => c !== points)],
      must: [[from]],
      free: [from, to, ...marks.all.map((m) => m.at).filter((q) => own(q) || partner(q))],
      before: [from],
      outward: null,
      farOutward: null,
      body: null,
      overBefore: 0,
    });
    models.push(resting[through[0]]);
  }
  assign(lanes, walls, marks, bodies).forEach((shape, i) => {
    const points = shape.map((p) => ({ ...p }));
    // 載っていた配線をなぞって出る分は引かず、離れる所から始める (接続点は後で打つ)
    while (points.length > 2 && lanes[i].must.length === 1) {
      const [a, b] = points;
      const traced = [a, { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 }, b];
      if (!resting.some((w, k) => joints.netOf(w.id) === lanes[i].net && traced.every((q) => onPath(q, paths[k])))) break;
      points.shift();
    }
    // 長さは写さない (元の配線が持つ。写すと部品表と電線リストで2回数えられる)
    const { kind: _, length_source: __, ...model } = models[i];
    plan.links.push({ ...model, points, length_m: null });
  });
}

/** 枝分かれの印だった接続点のうち、編集後は枝分かれでなくなり、無くてもつながりが変わらないもの。 */
function spentDots(entities: Entity[], moves: (id: string) => boolean, plan: TransformPlan): string[] {
  const reshaped = new Map(plan.changedWires.map((w) => [w.id, w.points]));
  const all = entities.filter((e): e is WireEntity => e.kind === "wire" && e.points.length >= 2);
  const touchable = all.filter((w) => reshaped.has(w.id));
  const spent: string[] = [];
  for (const e of entities) {
    if (e.kind !== "junction" || moves(e.id) || plan.ties.some((p) => same(p, e.at))) continue;
    if (!touchable.some((w) => onPath(e.at, w.points))) continue;
    const here = (paths: Point[][]) => paths.filter((p) => onPath(e.at, p));
    const before = here(all.map((w) => w.points));
    const after = here([...all.map((w) => reshaped.get(w.id) ?? w.points), ...plan.links.map((w) => w.points)]);
    const joined =
      after.length === 1 || (after.length === 2 && after.every((p) => same(p[0], e.at) || same(p[p.length - 1], e.at)));
    if (joined && ways(e.at, before) >= 3 && ways(e.at, after) <= 2) spent.push(e.id);
  }
  return spent;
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
