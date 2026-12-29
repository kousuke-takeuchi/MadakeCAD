// 部品に追従して形を変える配線に、互いに重ならない通り道を割り当てる純関数。
//
// Rust側 `src-tauri/crates/madake-base/src/wire_lanes.rs` と**同じ手順・同じ数値**で、結果も同じになる
// (madake-coreの`tests/fixtures/wire_follow_cases.json` を両方のテストが読んで確認する)。片方だけを変えないこと。
//
// 規則 (docs/internal/research/2026-12-28-wire-follow.md):
// 1. 追従した形 (第1候補) が、別のつながりの線・ピン・接続点・端に触れず、束の中で新しく交差もせず、
//    部品の内側からピンに入ることもなければ、そのまま使う。すでにある曲がりは動かさない。
// 2. だめなら、途中の区間をグリッド単位で平行にずらした形、それでもだめなら端の近くで横へよける形を試し、
//    `costOf` が最も小さいものを選ぶ。束は外側へ向かって順に選ぶので、階段状に並ぶ。
// 3. 場所が足りなければ、最も害の少ない形を使う。触れること (つながってしまう) を最も重く、次に重なりを
//    重く数えるので、つなぎ替わるくらいなら重なったまま残す。重なりは検証 `erc.wire_overlap` が知らせる。
//    直角の線では必ず何かに触れるときだけ、斜めの線にする。
import type { Point } from "../ipc";

const GRID = 2.5;
/** 同じ位置とみなす距離 (ネットリストと同じ)。 */
const EPS = 0.01;
/** 1つの区間をずらして試す範囲 (グリッドの数)。 */
const REACH = 30;
/** 途中の区間を、前後の区間の外側へ出す範囲 (グリッドの数)。 */
const OUTWARD = 16;
/** 端の近くで横へよける量と、端からの距離 (グリッドの数)。 */
const ASIDE = 8;
const STUBS = 12;
/** 重なりを避けるために、第1候補より長くしてよい量 (mm)。部品の縦横の和を足す。 */
const DETOUR = 30;
/** 部品の範囲が分からないときの、縦横の和 (mm)。 */
const UNKNOWN_BODY = 20;
/** 両端が固定の1本の線でよけるときの、端からの距離 (グリッドの数)。 */
const SHORT_STUBS = 4;

/**
 * 1回の操作で試す形の数の目安。ここまで試したら、ほかの順番や回り込みは試さず、それまでの一番よい形にする
 * (別のピンなどに触れてしまう配線だけは最後まで探す)。数で決めるので、結果は計算の速さに左右されない。
 */
const ENOUGH = 40000;

/** 部品の範囲 (ピンを囲む矩形)。線がこの内側を通ると、部品の図形に重なる。 */
export interface Body {
  min: Point;
  max: Point;
}

/** 形を決める配線1本。 */
export interface Lane {
  /** つながりの番号 (編集前の図面から決める)。 */
  net: number;
  /** 使ってよい形。先頭が第1候補。最後の点が動く端。 */
  options: Point[][];
  /** 通らなければならない場所。1組につき、どれか1点を通ればよい。 */
  must: Point[][];
  /** 触れてよい印の位置 (元からこの配線の上にあったものと、両端)。 */
  free: Point[];
  /** 編集前の形 (元から交差していた配線どうしは、交差を数えない)。 */
  before: Point[];
  /** 動く端のピンから部品の外へ出る向き。部品の内側から入る形を避ける (分からなければ避けない)。 */
  outward: Point | null;
  /** 動かない端のピンから外へ出る向き。 */
  farOutward: Point | null;
  /** 動く端のピンを持つ部品の範囲。 */
  body: Body | null;
  /** 編集前に部品の上を通っていた区間の数 (増えなければ、そのままでよい)。 */
  overBefore: number;
}

/** 触れるとつながってしまう場所。`net`が同じなら触れてもよい (nullは常にだめ)。 */
export interface Mark {
  at: Point;
  net: number | null;
}

/** 形の決まっている配線。 */
export interface Wall {
  net: number;
  points: Point[];
}

const same = (a: Point, b: Point) => (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y) <= EPS * EPS;

/** ピンが2つ以上ある部品の範囲。ピンが一列なら、列の両側へグリッド1つ分広げる。 */
export function bodyOf(pins: Point[]): Body | null {
  if (pins.length < 2) return null;
  const min = { ...pins[0] };
  const max = { ...pins[0] };
  for (const p of pins) {
    min.x = Math.min(min.x, p.x);
    min.y = Math.min(min.y, p.y);
    max.x = Math.max(max.x, p.x);
    max.y = Math.max(max.y, p.y);
  }
  if (max.x - min.x < GRID) {
    min.x -= GRID;
    max.x += GRID;
  }
  if (max.y - min.y < GRID) {
    min.y -= GRID;
    max.y += GRID;
  }
  return { min, max };
}

const crossedBy = (body: Body, a: Point, b: Point) =>
  Math.max(a.x, b.x) > body.min.x + EPS &&
  Math.min(a.x, b.x) < body.max.x - EPS &&
  Math.max(a.y, b.y) > body.min.y + EPS &&
  Math.min(a.y, b.y) < body.max.y - EPS;

/** 部品の範囲をます目に分けて、近くにあるものだけを調べられるようにしたもの。 */
export class Bodies {
  private static readonly CELL = 25;
  private readonly cells = new Map<number, number[]>();
  /** 範囲ごとの、最後に調べた区間の番号 (同じ範囲を2回数えないため)。 */
  private readonly seen: Uint32Array;
  private turn = 0;

  constructor(private readonly bodies: Body[]) {
    this.seen = new Uint32Array(bodies.length);
    bodies.forEach((b, i) => {
      this.eachCell(b.min.x, b.min.y, b.max.x, b.max.y, (key) => {
        const cell = this.cells.get(key);
        if (cell) cell.push(i);
        else this.cells.set(key, [i]);
      });
    });
  }

  private eachCell(x0: number, y0: number, x1: number, y1: number, visit: (key: number) => void): void {
    const cell = (v: number) => Math.floor(v / Bodies.CELL);
    for (let x = cell(x0); x <= cell(x1); x++) for (let y = cell(y0); y <= cell(y1); y++) visit(cellKey(x, y));
  }

  /** 部品の上を通る区間の数。 */
  over(points: Point[]): number {
    let count = 0;
    for (let i = 1; i < points.length; i++) count += this.over2(points[i - 1], points[i]);
    return count;
  }

  /** 区間1つが通る部品の数。 */
  over2(a: Point, b: Point): number {
    let count = 0;
    const turn = ++this.turn;
    const x1 = Math.floor(Math.max(a.x, b.x) / Bodies.CELL);
    const y0 = Math.floor(Math.min(a.y, b.y) / Bodies.CELL);
    const y1 = Math.floor(Math.max(a.y, b.y) / Bodies.CELL);
    for (let x = Math.floor(Math.min(a.x, b.x) / Bodies.CELL); x <= x1; x++) {
      for (let y = y0; y <= y1; y++) {
        const cell = this.cells.get(cellKey(x, y));
        if (cell === undefined) continue;
        for (let k = 0; k < cell.length; k++) {
          const n = cell[k];
          if (this.seen[n] === turn) continue;
          this.seen[n] = turn;
          if (crossedBy(this.bodies[n], a, b)) count++;
        }
      }
    }
    return count;
  }
}

/** ますの番号を1つの数にまとめたもの (用紙の大きさでは重ならない)。 */
const cellKey = (x: number, y: number) => x * 67108864 + y;

/** 端`end`へ`p`から来る区間が、部品の内側 (`outward`の反対側) から入るか。 */
export const fromInside = (p: Point, end: Point, outward: Point) =>
  (p.x - end.x) * outward.x + (p.y - end.y) * outward.y < -EPS;

/** 軸に平行な区間。`c`は動かない方の座標、`lo`..`hi`は動く方の範囲。 */
interface Seg {
  c: number;
  lo: number;
  hi: number;
  net: number;
}

interface Slant {
  a: Point;
  b: Point;
  net: number;
}

/** 区間を向きごとに並べたもの。`h`はy、`v`はxの順。`min`と`max`は全体の範囲。 */
interface Segs {
  min: Point;
  max: Point;
  h: Seg[];
  v: Seg[];
  slant: Slant[];
}

const noSegs = (): Segs => ({
  min: { x: Infinity, y: Infinity },
  max: { x: -Infinity, y: -Infinity },
  h: [],
  v: [],
  slant: [],
});

function addSegs(segs: Segs, points: Point[], net: number): Segs {
  for (const p of points) {
    segs.min = { x: Math.min(segs.min.x, p.x), y: Math.min(segs.min.y, p.y) };
    segs.max = { x: Math.max(segs.max.x, p.x), y: Math.max(segs.max.y, p.y) };
  }
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    if (same(a, b)) continue;
    if (Math.abs(a.y - b.y) <= EPS) segs.h.push({ c: a.y, lo: Math.min(a.x, b.x), hi: Math.max(a.x, b.x), net });
    else if (Math.abs(a.x - b.x) <= EPS) segs.v.push({ c: a.x, lo: Math.min(a.y, b.y), hi: Math.max(a.y, b.y), net });
    else segs.slant.push({ a, b, net });
  }
  return segs;
}

function sortSegs(segs: Segs): Segs {
  segs.h.sort((a, b) => a.c - b.c);
  segs.v.sort((a, b) => a.c - b.c);
  return segs;
}

/** `value(i) >= from` になる最初の位置 (昇順の列)。 */
function lowerBound(length: number, value: (i: number) => number, from: number): number {
  let lo = 0;
  let hi = length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (value(mid) < from) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * つながりの番号を決める。配線は端どうし、`points` (ピン・接続点・ラベル) は配線の途中も含めて、
 * 位置が合えば同じつながり。`links`は部品の中でつながっている`points`の組 (端子台の左右など)。
 * 同じ名前のラベルどうしのつながりは見ない。
 */
export function groups(wires: Point[][], points: Point[], links: [number, number][]): { wires: number[]; points: number[] } {
  const parent = Array.from({ length: wires.length + points.length }, (_, i) => i);
  const find = (i: number): number => {
    while (parent[i] !== i) {
      parent[i] = parent[parent[i]];
      i = parent[i];
    }
    return i;
  };
  const join = (a: number, b: number) => {
    const p = find(a);
    const q = find(b);
    parent[Math.max(p, q)] = Math.min(p, q);
  };
  for (const [a, b] of links) join(wires.length + a, wires.length + b);
  // 位置が同じもの: 許容差の2倍のます目で、まわりの9ますを見る
  const cells = new Map<number, { i: number; p: Point }[]>();
  const place = (i: number, p: Point) => {
    const cx = Math.round(p.x / (2 * EPS));
    const cy = Math.round(p.y / (2 * EPS));
    for (let x = cx - 1; x <= cx + 1; x++) {
      for (let y = cy - 1; y <= cy + 1; y++) {
        for (const o of cells.get(cellKey(x, y)) ?? []) if (same(p, o.p)) join(i, o.i);
      }
    }
    const key = cellKey(cx, cy);
    const cell = cells.get(key);
    if (cell) cell.push({ i, p });
    else cells.set(key, [{ i, p }]);
  };
  wires.forEach((w, i) => {
    place(i, w[0]);
    place(i, w[w.length - 1]);
  });
  points.forEach((p, i) => place(wires.length + i, p));
  const segs = noSegs();
  wires.forEach((w, i) => addSegs(segs, w, i));
  sortSegs(segs);
  points.forEach((p, i) => {
    const on = (list: Seg[], c: number, along: number) => {
      for (let k = lowerBound(list.length, (n) => list[n].c, c - EPS); k < list.length && list[k].c <= c + EPS; k++) {
        if (along >= list[k].lo - EPS && along <= list[k].hi + EPS) join(wires.length + i, list[k].net);
      }
    };
    on(segs.h, p.y, p.x);
    on(segs.v, p.x, p.y);
    for (const s of segs.slant) if (nearLine(p, s.a, s.b)) join(wires.length + i, s.net);
  });
  const all = parent.map((_, i) => find(i));
  return { wires: all.slice(0, wires.length), points: all.slice(wires.length) };
}

/** 点`at`から線が出ていく向きの数 (同じ向きに重なる線は1つに数える)。 */
export function ways(at: Point, paths: Point[][]): number {
  const found = new Set<string>();
  const sign = (d: number) => (Math.abs(d) <= EPS ? 0 : Math.sign(d));
  for (const path of paths) {
    for (let i = 1; i < path.length; i++) {
      if (!nearLine(at, path[i - 1], path[i])) continue;
      for (const q of [path[i - 1], path[i]]) {
        const [x, y] = [sign(q.x - at.x), sign(q.y - at.y)];
        if (x !== 0 || y !== 0) found.add(`${x},${y}`);
      }
    }
  }
  return found.size;
}

/** 自分の線から枝分かれする場所 (なぞって戻った線が離れる角)。点を打たないと、枝分かれに見えない。 */
export function forks(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const v of points.slice(1, -1)) {
    if (ways(v, [points]) >= 3 && !out.some((p) => same(p, v))) out.push(v);
  }
  return out;
}

/** 必ず通る場所を、すべて通るか。 */
const keepsAll = (points: Point[], must: Point[][]) =>
  points.length >= 2 && must.every((group) => group.some((p) => passes(p, points)));

/** 自分の線へ戻ってくる輪と、行って戻るだけの出っ張りを取り除く (`must`の場所を通らなくなる場合は残す)。 */
export function untangle(points: Point[], must: Point[][]): Point[] {
  const shorter = (path: Point[]): Point[] | null => {
    for (let j = 2; j < path.length; j++) {
      for (let i = 1; i < j; i++) {
        // 頂点jが、それより前の区間 (i-1, i) の上にある: 間の寄り道を飛ばす
        if (!nearLine(path[j], path[i - 1], path[i])) continue;
        const next = tidy([...path.slice(0, i), ...path.slice(j)]);
        if (keepsAll(next, must)) return next;
      }
      for (let i = 0; i < j - 1; i++) {
        // 頂点iが、それより後の区間 (j-1, j) の上にある
        if (!nearLine(path[i], path[j - 1], path[j])) continue;
        const next = tidy([...path.slice(0, i + 1), ...path.slice(j)]);
        if (keepsAll(next, must)) return next;
      }
    }
    return null;
  };
  let path = points;
  for (;;) {
    const next = shorter(path);
    if (!next || next.length >= path.length) return path;
    path = next;
  }
}

/** 同じ直線に載る印。`along`の順。 */
interface MarkRow {
  c: number;
  marks: { along: number; mark: Mark }[];
}

function markRows(marks: Mark[], place: (p: Point) => [c: number, along: number]): MarkRow[] {
  const rows: MarkRow[] = [];
  const sorted = marks.map((mark) => ({ mark, at: place(mark.at) })).sort((a, b) => a.at[0] - b.at[0] || a.at[1] - b.at[1]);
  for (const { mark, at } of sorted) {
    const row = rows[rows.length - 1];
    if (row && row.c === at[0]) row.marks.push({ along: at[1], mark });
    else rows.push({ c: at[0], marks: [{ along: at[1], mark }] });
  }
  return rows;
}

/** 印を、縦に並ぶものと横に並ぶものごとに引けるようにしたもの。 */
export class Marks {
  private readonly columns: MarkRow[];
  private readonly rows: MarkRow[];

  constructor(readonly all: Mark[]) {
    this.columns = markRows(all, (p) => [p.x, p.y]);
    this.rows = markRows(all, (p) => [p.y, p.x]);
  }

  /** 形が触れてはいけない印に触れる数。 */
  touched(points: Point[], net: number | null, free: Point[]): number {
    let count = 0;
    for (let i = 1; i < points.length; i++) count += this.touched2(points[i - 1], points[i], net, free);
    return count;
  }

  /** 区間1つが触れる数。 */
  touched2(a: Point, b: Point, net: number | null, free: Point[]): number {
    if (Math.abs(a.y - b.y) <= EPS) return scan(this.rows, a.y, a.x, b.x, net, free);
    if (Math.abs(a.x - b.x) <= EPS) return scan(this.columns, a.x, a.y, b.y, net, free);
    let count = 0;
    for (const m of this.all) if (nearLine(m.at, a, b) && forbidden(m, net, free)) count++;
    return count;
  }
}

function forbidden(m: Mark, net: number | null, free: Point[]): boolean {
  if (m.net !== null && m.net === net) return false;
  for (let i = 0; i < free.length; i++) if (same(free[i], m.at)) return false;
  return true;
}

/** 1本の直線上の区間に触れてはいけない印の数。 */
function scan(list: MarkRow[], c: number, from: number, to: number, net: number | null, free: Point[]): number {
  const lo = Math.min(from, to) - EPS;
  const hi = Math.max(from, to) + EPS;
  let count = 0;
  let r = 0;
  for (let top = list.length; r < top; ) {
    const mid = (r + top) >> 1;
    if (list[mid].c < c - EPS) r = mid + 1;
    else top = mid;
  }
  for (; r < list.length && list[r].c <= c + EPS; r++) {
    const { marks } = list[r];
    let k = 0;
    for (let top = marks.length; k < top; ) {
      const mid = (k + top) >> 1;
      if (marks[mid].along < lo) k = mid + 1;
      else top = mid;
    }
    for (; k < marks.length && marks[k].along <= hi; k++) if (forbidden(marks[k].mark, net, free)) count++;
  }
  return count;
}

/** `p`が線分abの上にあるか (両端を含む)。 */
function nearLine(p: Point, a: Point, b: Point): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  if (len2 === 0) return same(p, a);
  const u = Math.min(1, Math.max(0, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  const ex = p.x - a.x - u * dx;
  const ey = p.y - a.y - u * dy;
  return ex * ex + ey * ey <= EPS * EPS;
}

function passes(p: Point, points: Point[]): boolean {
  for (let i = 1; i < points.length; i++) if (nearLine(p, points[i - 1], points[i])) return true;
  return false;
}

/** 1つの形の良し悪し (意味はRust側の`Score`と同じ)。 */
interface Score {
  touch: number;
  overlap: number;
  corner: number;
  tight: number;
  tangle: number;
  cross: number;
  inside: number;
  over: number;
  along: number;
  retrace: number;
  bends: number;
  length: number;
}

const isClean = (s: Score) => s.touch + s.overlap + s.corner + s.tight + s.tangle + s.inside + s.over === 0;

const costOf = (s: Score) =>
  s.touch * 1e9 +
  s.overlap * 1e6 +
  s.corner * 1e5 +
  s.tight * 2000 +
  s.tangle * 1000 +
  s.inside * 2500 +
  s.over * 2500 +
  s.along * 150 +
  s.retrace * 200 +
  s.cross * 30 +
  s.bends * 20 +
  s.length * 0.1;

const zeroScore = (): Score => ({
  touch: 0, overlap: 0, corner: 0, tight: 0, tangle: 0, cross: 0, inside: 0, over: 0, along: 0, retrace: 0, bends: 0, length: 0,
});

/** 向きが同じ区間を、同じ直線に載るものごとに並べたもの (数の多い動かない配線を速く引くため)。 */
interface Row {
  c: number;
  segs: Seg[];
  longest: number;
}

function rowsOf(segs: Seg[]): Row[] {
  const rows: Row[] = [];
  for (const s of [...segs].sort((a, b) => a.c - b.c || a.lo - b.lo)) {
    let row = rows[rows.length - 1];
    if (!row || row.c !== s.c) rows.push((row = { c: s.c, segs: [], longest: 0 }));
    row.segs.push(s);
    row.longest = Math.max(row.longest, s.hi - s.lo);
  }
  return rows;
}

/** 形の決まっている配線。 */
interface Walls {
  h: Row[];
  v: Row[];
  slant: Slant[];
}

/** 向きが同じ区間どうしの重なりを数える。 */
function beside(c: number, lo: number, hi: number, net: number, o: Seg, score: Score): void {
  const gap = Math.abs(o.c - c);
  if (gap >= GRID - EPS || Math.min(hi, o.hi) - Math.max(lo, o.lo) <= EPS) return;
  if (o.net === net) {
    if (gap <= EPS) score.along++;
  } else if (gap <= EPS) score.overlap++;
  else score.tight++;
}

/** 直交する区間どうしの接触を数える。交差していれば1を返す。 */
function across(c: number, lo: number, hi: number, net: number, horizontal: boolean, first: Point, last: Point, o: Seg, score: Score): number {
  if (o.net === net || o.c < lo - EPS || o.c > hi + EPS || c < o.lo - EPS || c > o.hi + EPS) return 0;
  if (o.c > lo + EPS && o.c < hi - EPS && c > o.lo + EPS && c < o.hi - EPS) return 1;
  const x = horizontal ? o.c : c;
  const y = horizontal ? c : o.c;
  if ((first.x - x) * (first.x - x) + (first.y - y) * (first.y - y) <= EPS * EPS) return 0;
  if ((last.x - x) * (last.x - x) + (last.y - y) * (last.y - y) <= EPS * EPS) return 0;
  score.corner++;
  return 0;
}

/** `c`が`from`以上になる最初の並び。 */
function firstRow(rows: Row[], from: number): number {
  let lo = 0;
  let hi = rows.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (rows[mid].c < from) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** 始点が`from`以上になる最初の区間。 */
function firstSeg(segs: Seg[], from: number): number {
  let lo = 0;
  let hi = segs.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (segs[mid].lo < from) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** 区間と、向きが同じ区間・直交する区間との関係を数える。`first`と`last`は自分の両端 (端での接触は数えない)。 */
function compare(c: number, lo: number, hi: number, net: number, horizontal: boolean, first: Point, last: Point, other: Segs | Walls, score: Score): number {
  let crossings = 0;
  const parallel = horizontal ? other.h : other.v;
  const square = horizontal ? other.v : other.h;
  if ("min" in other) {
    for (let i = 0; i < parallel.length; i++) beside(c, lo, hi, net, parallel[i] as Seg, score);
    for (let i = 0; i < square.length; i++) crossings += across(c, lo, hi, net, horizontal, first, last, square[i] as Seg, score);
    return crossings;
  }
  let rows = parallel as Row[];
  for (let i = firstRow(rows, c - GRID); i < rows.length && rows[i].c <= c + GRID; i++) {
    const { segs, longest } = rows[i];
    for (let k = firstSeg(segs, lo - longest); k < segs.length && segs[k].lo <= hi; k++) beside(c, lo, hi, net, segs[k], score);
  }
  rows = square as Row[];
  for (let i = firstRow(rows, lo - EPS); i < rows.length && rows[i].c <= hi + EPS; i++) {
    const { segs, longest } = rows[i];
    for (let k = firstSeg(segs, c - EPS - longest); k < segs.length && segs[k].lo <= c + EPS; k++) {
      crossings += across(c, lo, hi, net, horizontal, first, last, segs[k], score);
    }
  }
  return crossings;
}

/** 斜めの線を含む2つの区間の関係。交差していれば1を返す。 */
function compareSlant(a: Point, b: Point, c: Point, d: Point, tips: Point[], score: Score): number {
  const hits: Point[] = [];
  if (nearLine(a, c, d)) hits.push(a);
  if (nearLine(b, c, d)) hits.push(b);
  if (nearLine(c, a, b)) hits.push(c);
  if (nearLine(d, a, b)) hits.push(d);
  if (hits.length) {
    if (hits.some((p) => !same(p, hits[0]))) score.overlap++;
    else if (!tips.some((t) => same(t, hits[0]))) score.corner++;
    return 0;
  }
  const side = (p: Point, q: Point, r: Point) => (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
  return side(a, b, c) > 0 !== side(a, b, d) > 0 && side(c, d, a) > 0 !== side(c, d, b) > 0 ? 1 : 0;
}

/** 形と、ほかの配線の区間を比べる。交差の数を返す。 */
function against(points: Point[], net: number, other: Segs | Walls, score: Score, tips = [points[0], points[points.length - 1]]): number {
  let total = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    if (same(a, b)) continue;
    if (Math.abs(a.y - b.y) <= EPS) {
      total += compare(a.y, Math.min(a.x, b.x), Math.max(a.x, b.x), net, true, tips[0], tips[1], other, score);
    } else if (Math.abs(a.x - b.x) <= EPS) {
      total += compare(a.x, Math.min(a.y, b.y), Math.max(a.y, b.y), net, false, tips[0], tips[1], other, score);
    } else {
      const { h, v } = "min" in other ? other : { h: other.h.flatMap((r) => r.segs), v: other.v.flatMap((r) => r.segs) };
      for (const o of h) {
        if (o.net !== net) total += compareSlant(a, b, { x: o.lo, y: o.c }, { x: o.hi, y: o.c }, tips, score);
      }
      for (const o of v) {
        if (o.net !== net) total += compareSlant(a, b, { x: o.c, y: o.lo }, { x: o.c, y: o.hi }, tips, score);
      }
    }
    for (const o of other.slant) if (o.net !== net) total += compareSlant(a, b, o.a, o.b, tips, score);
  }
  return total;
}

/** 2つの形が交差する数 (編集前の交差を調べるのに使う)。 */
const crossings = (a: Point[], b: Point[]) => against(a, 0, addSegs(noSegs(), b, 1), zeroScore());

/** 自分の線をなぞる区間の数。 */
function retraces(points: Point[]): number {
  let count = 0;
  for (let i = 1; i < points.length; i++) {
    for (let j = i + 1; j < points.length; j++) {
      const a = points[i - 1];
      const b = points[i];
      const c = points[j - 1];
      const d = points[j];
      const flat = Math.abs(a.y - b.y) <= EPS && Math.abs(c.y - d.y) <= EPS && Math.abs(a.y - c.y) <= EPS;
      const upright = Math.abs(a.x - b.x) <= EPS && Math.abs(c.x - d.x) <= EPS && Math.abs(a.x - c.x) <= EPS;
      const shared = flat
        ? Math.min(Math.max(a.x, b.x), Math.max(c.x, d.x)) - Math.max(Math.min(a.x, b.x), Math.min(c.x, d.x))
        : upright
          ? Math.min(Math.max(a.y, b.y), Math.max(c.y, d.y)) - Math.max(Math.min(a.y, b.y), Math.min(c.y, d.y))
          : 0;
      if (shared > EPS) count++;
    }
  }
  return count;
}

/** 重なる点とまっすぐな区間の途中の点を取り除く (折り返しの先端は残す)。 */
function tidy(points: Point[]): Point[] {
  const out: Point[] = [];
  for (const q of points) {
    if (out.length && same(out[out.length - 1], q)) continue;
    while (out.length > 1 && nearLine(out[out.length - 1], out[out.length - 2], q)) out.pop();
    out.push(q);
  }
  return out;
}

const swap = (p: Point): Point => ({ x: p.y, y: p.x });

/** 試す形と、好みの差 (小さいほどよい)。 */
interface Try {
  points: Point[];
  extra: number;
}

/** 途中の区間をグリッド単位でずらした形。`pack`なら動く端に近い位置ほどよい (束を端から詰める)。 */
function shifts(points: Point[], pack: boolean, out: Try[]): void {
  const last = points.length - 1;
  for (let s = 1; s < last - 1; s++) {
    for (const turned of [false, true]) {
      const get = (i: number) => (turned ? swap(points[i]) : points[i]);
      // 水平な区間 (turnedなら入れ替えて水平とみなす) と、前後の垂直な区間
      const [p, a, b, q] = [get(s - 1), get(s), get(s + 1), get(s + 2)];
      const square = Math.abs(a.y - b.y) <= EPS && Math.abs(p.x - a.x) <= EPS && Math.abs(q.x - b.x) <= EPS;
      if (!square || same(a, b)) continue;
      const cur = a.y;
      let lo: number;
      let hi: number;
      if (p.y < cur !== q.y < cur) [lo, hi] = [Math.min(p.y, q.y), Math.max(p.y, q.y)];
      else if (p.y < cur) [lo, hi] = [Math.max(p.y, q.y), cur + OUTWARD * GRID];
      else [lo, hi] = [cur - OUTWARD * GRID, Math.min(p.y, q.y)];
      const aim = pack ? get(last).y : cur;
      const middle = Math.floor(aim / GRID + 0.5);
      const far = (last - 1 - s) * 4;
      for (let k = middle - REACH; k <= middle + REACH; k++) {
        const y = k * GRID;
        if (y <= lo + EPS || y >= hi - EPS || Math.abs(y - cur) <= EPS) continue;
        const next = [...points];
        next[s] = turned ? { x: y, y: a.x } : { x: a.x, y };
        next[s + 1] = turned ? { x: y, y: b.x } : { x: b.x, y };
        out.push({ points: tidy(next), extra: Math.abs(y - aim) + far });
      }
    }
  }
}

/** 最後の区間の途中で横へよける形。`reversed`なら最初の区間で同じことをする。 */
function asides(points: Point[], reversed: boolean, out: Try[]): void {
  let path = reversed ? [...points].reverse() : [...points];
  const last = path.length - 1;
  const turned = Math.abs(path[last - 1].y - path[last].y) <= EPS;
  if (turned) path = path.map(swap);
  const a = path[last - 1];
  const b = path[last];
  if (Math.abs(a.x - b.x) > EPS || Math.abs(a.y - b.y) <= EPS) return;
  const up = b.y > a.y;
  const sign = up ? 1 : -1;
  // 端の手前 (グリッド上) の位置
  const rows = (from: number, forward: boolean, k: number) => {
    const r = from / GRID;
    return ((forward ? Math.floor(r + 1e-6) : Math.ceil(r - 1e-6)) + (forward ? k : -k)) * GRID;
  };
  const inside = (y: number) => (y - a.y) * sign > EPS && (b.y - y) * sign > EPS;
  const column = Math.floor(b.x / GRID + 0.5);
  const alone = last === 1;
  if (!alone && Math.abs(path[last - 2].y - a.y) > EPS) return;
  const push = (x: number, y: number, start: number | null, extra: number) => {
    let next = path.slice(0, last - 1);
    if (start === null) next.push({ x, y: a.y });
    else next.push(a, { x: a.x, y: start }, { x, y: start });
    next.push({ x, y }, { x: b.x, y }, b);
    if (turned) next = next.map(swap);
    if (reversed) next.reverse();
    out.push({ points: tidy(next), extra });
  };
  for (let o = 1; o <= ASIDE; o++) {
    for (const side of [o, -o]) {
      const x = (column + side) * GRID;
      for (let k = 1; k <= (alone ? SHORT_STUBS : STUBS); k++) {
        const y = rows(b.y, !up, k);
        if (!inside(y)) break;
        if (!alone) {
          push(x, y, null, o * GRID + k * GRID);
          continue;
        }
        for (let j = 1; j <= SHORT_STUBS; j++) {
          const y0 = rows(a.y, up, j);
          if (!inside(y0) || (y - y0) * sign <= EPS) break;
          push(x, y, y0, o * GRID + (k + j) * GRID);
        }
      }
    }
  }
}

/** 部品の外側を回って、ピンの外側から入る形。部品がピンの行き先を追い越したときと、反転したときに使う。 */
function wraps(lane: Lane, out: Try[]): void {
  const { outward, body } = lane;
  if (!outward || !body) return;
  const turned = outward.x !== 0;
  const place = (p: Point) => (turned ? swap(p) : p);
  const path = lane.options[0].map(place);
  const end = path[path.length - 1];
  const down = place(outward).y > 0 ? 1 : -1;
  // 部品の手前の側 (ピンが出ている側の反対)
  const near = down > 0 ? place(body.min).y : place(body.max).y;
  path.pop();
  // ピンの並びと同じ向きの区間が最後に来るところまで戻る
  while (path.length > 1 && Math.abs(path[path.length - 1].y - path[path.length - 2].y) > EPS) path.pop();
  const last = path[path.length - 1];
  const cell = (v: number) => Math.floor(v / GRID + 0.5);
  const rows: (number | null)[] = [null];
  for (let j = 1; j <= 6; j++) {
    const y = (cell(near) - down * j) * GRID;
    if ((y - last.y) * down > EPS && path.length === 1) rows.push(y);
  }
  for (let o = 1; o <= 12; o++) {
    for (const side of [o, -o]) {
      const x = (cell(end.x) + side) * GRID;
      for (let k = 1; k <= 6; k++) {
        const y = (cell(end.y) + down * k) * GRID;
        for (const row of rows) {
          const next = [...path];
          if (row !== null) next.push({ x: last.x, y: row }, { x, y: row });
          else {
            if (next.length > 1) next.pop();
            next.push({ x, y: last.y });
          }
          next.push({ x, y }, { x: end.x, y }, end);
          out.push({ points: tidy(next.map(place)), extra: o + k });
        }
      }
    }
  }
}

/** 真ん中から外側へ向かう順番。 */
function fromMiddle(sorted: number[], middle: number): number[] {
  const out = [sorted[middle]];
  for (let d = 1; d < sorted.length; d++) {
    if (middle >= d) out.push(sorted[middle - d]);
    if (middle + d < sorted.length) out.push(sorted[middle + d]);
  }
  return out;
}

const samePath = (a: Point[], b: Point[]) => a.length === b.length && a.every((p, i) => p.x === b[i].x && p.y === b[i].y);

const NOTHING: Readonly<Score> = Object.freeze(zeroScore());

/**
 * 区間1つ分の数え上げ。形の良し悪しのうち、区間ごとの和になるもの。1本の形を選ぶ間は、ほかの配線・印・両端が
 * 変わらないので、同じ区間は1回だけ数えればよい (試す形は同じ区間を何度も通る)。
 */
type Cache = Map<number, Map<number, Map<number, Score>>>[];

const newCache = (): Cache => [new Map(), new Map()];

class Field {
  /** これまでに試した形の数。 */
  private tried = 0;
  private readonly scratch = zeroScore();

  constructor(
    private readonly lanes: Lane[],
    private readonly walls: Walls,
    private readonly marks: Marks,
    private readonly bodies: Bodies,
    /** 元から交差していた組。 */
    private readonly crossed: boolean[][],
  ) {}

  /** 区間`a-b`の数え上げ。`first`と`last`は形の両端。何にも触れない区間は`NOTHING`。 */
  private segment(i: number, a: Point, b: Point, first: Point, last: Point, placed: (Segs | null)[]): Score {
    const { net, free } = this.lanes[i];
    const score = this.scratch;
    score.along = score.overlap = score.tight = score.corner = score.tangle = 0;
    const touch = this.marks.touched2(a, b, net, free);
    const over = this.bodies.over2(a, b);
    let cross = 0;
    let tangle = 0;
    // 向きと範囲は、比べる相手ごとに変わらないので、先に1回だけ求める
    const dot = same(a, b);
    const flat = Math.abs(a.y - b.y) <= EPS;
    const straight = flat || Math.abs(a.x - b.x) <= EPS;
    const c = flat ? a.y : a.x;
    const lo = flat ? Math.min(a.x, b.x) : Math.min(a.y, b.y);
    const hi = flat ? Math.max(a.x, b.x) : Math.max(a.y, b.y);
    const tips = straight ? undefined : [first, last];
    const count = (other: Segs | Walls): number => {
      if (dot) return 0;
      if (!straight) return against([a, b], net, other, score, tips);
      let found = compare(c, lo, hi, net, flat, first, last, other, score);
      for (let k = 0; k < other.slant.length; k++) {
        const o = other.slant[k];
        if (o.net !== net) found += compareSlant(a, b, o.a, o.b, [first, last], score);
      }
      return found;
    };
    cross = count(this.walls);
    const x0 = Math.min(a.x, b.x) - GRID;
    const x1 = Math.max(a.x, b.x) + GRID;
    const y0 = Math.min(a.y, b.y) - GRID;
    const y1 = Math.max(a.y, b.y) + GRID;
    for (let j = 0; j < placed.length; j++) {
      const other = placed[j];
      if (!other || j === i || this.lanes[j].net === net) continue;
      if (other.min.x > x1 || other.max.x < x0 || other.min.y > y1 || other.max.y < y0) continue;
      if (this.crossed[i][j]) cross += count(other);
      else tangle += count(other);
    }
    if (touch + over + cross + tangle + score.along + score.overlap + score.tight + score.corner + score.tangle === 0) return NOTHING;
    return { ...score, touch, over, cross, tangle: score.tangle + tangle };
  }

  private cached(cache: Cache, i: number, a: Point, b: Point, first: Point, last: Point, placed: (Segs | null)[]): Score {
    const flat = a.y === b.y;
    // 斜めの線はまれなので、覚えない
    if (!flat && a.x !== b.x) return this.segment(i, a, b, first, last, placed);
    const rows = cache[flat ? 0 : 1];
    const c = flat ? a.y : a.x;
    const p = flat ? a.x : a.y;
    const q = flat ? b.x : b.y;
    const lo = p < q ? p : q;
    const hi = p < q ? q : p;
    let row = rows.get(c);
    if (row === undefined) rows.set(c, (row = new Map()));
    let starts = row.get(lo);
    if (starts === undefined) row.set(lo, (starts = new Map()));
    let found = starts.get(hi);
    if (found === undefined) starts.set(hi, (found = this.segment(i, a, b, first, last, placed)));
    return found;
  }

  /**
   * 形の良し悪し。`limit`を渡すと、費用が`limit`を超えると分かった時点で打ち切ってnullを返す
   * (どの項も負にならないので、途中の費用は最後の費用を超えない)。
   */
  score(i: number, points: Point[], placed: (Segs | null)[]): Score;
  score(i: number, points: Point[], placed: (Segs | null)[], limit: number, cache: Cache): Score | null;
  score(i: number, points: Point[], placed: (Segs | null)[], limit = Infinity, cache?: Cache): Score | null {
    const lane = this.lanes[i];
    const n = points.length;
    const first = points[0];
    const last = points[n - 1];
    const score = zeroScore();
    score.bends = n - 2;
    for (let k = 1; k < n; k++) score.length += Math.abs(points[k - 1].x - points[k].x) + Math.abs(points[k - 1].y - points[k].y);
    if (lane.outward && fromInside(points[n - 2], last, lane.outward)) score.inside++;
    if (lane.farOutward && fromInside(points[1], first, lane.farOutward)) score.inside++;
    if (costOf(score) > limit) return null;
    score.retrace = retraces(points);
    if (costOf(score) > limit) return null;
    let over = 0;
    for (let k = 1; k < n; k++) {
      const a = points[k - 1];
      const b = points[k];
      const s = cache ? this.cached(cache, i, a, b, first, last, placed) : this.segment(i, a, b, first, last, placed);
      over += s.over;
      // ほとんどの区間は何にも触れない
      if (s === NOTHING) continue;
      score.touch += s.touch;
      score.along += s.along;
      score.overlap += s.overlap;
      score.tight += s.tight;
      score.corner += s.corner;
      score.cross += s.cross;
      score.tangle += s.tangle;
      score.over = Math.max(0, over - lane.overBefore);
      if (costOf(score) > limit) return null;
    }
    return score;
  }

  /** 1本の形を選ぶ。 */
  private choose(i: number, pack: boolean, placed: (Segs | null)[]): Point[] {
    const lane = this.lanes[i];
    const options = lane.options;
    let best = options[0];
    const cache = newCache();
    let score = this.score(i, best, placed);
    if (isClean(score) && !pack) return best;
    const body = lane.body;
    const longest = score.length + DETOUR + (body ? body.max.x - body.min.x + body.max.y - body.min.y : UNKNOWN_BODY);
    let cost = costOf(score) + (pack ? 1000 : 0);
    const consider = (points: Point[], extra: number) => {
      if (!keepsAll(points, lane.must)) return;
      this.tried++;
      // 長すぎる形と、長さと曲がりだけで今の形に勝てない形は、調べない (下の判定と同じ結果)
      let length = 0;
      for (let k = 1; k < points.length; k++) length += Math.abs(points[k - 1].x - points[k].x) + Math.abs(points[k - 1].y - points[k].y);
      if ((length > longest && score.touch === 0) || (points.length - 2) * 20 + length * 0.1 > cost - extra + 1e-3) return;
      const s = this.score(i, points, placed, cost - extra + 1e-3, cache);
      if (!s || (s.length > longest && score.touch === 0)) return;
      const c = costOf(s) + extra;
      if (c < cost - 1e-6) [best, score, cost] = [points, s, c];
    };
    let tries: Try[] = [];
    const drain = () => {
      const list = tries;
      tries = [];
      for (const t of list) consider(t.points, t.extra);
    };
    shifts(options[0], pack, tries);
    drain();
    if (isClean(score)) return best;
    for (let n = 1; n < options.length; n++) consider(options[n], n * 5);
    if (this.tried > ENOUGH && score.touch === 0) return best;
    if (!isClean(score)) {
      wraps(lane, tries);
      drain();
    }
    for (let round = 0; round < 3 && !isClean(score); round++) {
      const from = best;
      shifts(from, pack, tries);
      asides(from, false, tries);
      asides(from, true, tries);
      drain();
      if (samePath(best, from)) break;
    }
    // 直角の線ではどうしても別のピンなどに触れるときだけ、斜めの線でよける (つなぎ替わるよりよい)
    if (score.touch > 0) {
      for (let keep = options[0].length - 1; keep >= 1; keep--) {
        consider(tidy([...options[0].slice(0, keep), options[0][options[0].length - 1]]), 0);
      }
    }
    return best;
  }

  private segs(i: number, points: Point[]): Segs {
    return addSegs(noSegs(), points, this.lanes[i].net);
  }

  /** 1つの束を、決まった順に決める。`placed`はほかの束の結果で、この束の分も書き込む。 */
  private run(order: number[], pack: boolean, placed: (Segs | null)[]): { shapes: Point[][]; cost: number; clean: boolean } {
    for (const i of order) placed[i] = null;
    const shapes = order.map((i) => {
      const points = this.choose(i, pack, placed);
      placed[i] = this.segs(i, points);
      return points;
    });
    let cost = 0;
    let clean = true;
    order.forEach((i, n) => {
      const score = this.score(i, shapes[n], placed);
      cost += costOf(score);
      clean &&= isClean(score);
    });
    return { shapes, cost, clean };
  }

  /** 1つの束の形を、順番を変えて試し、いちばん良いものにする。 */
  settle(members: number[], placed: (Segs | null)[], paths: Point[][]): void {
    const sorted = this.sorted(members);
    const n = sorted.length;
    const passes = [
      { order: fromMiddle(sorted, n >> 1), pack: false },
      { order: fromMiddle(sorted, (n - 1) >> 1), pack: false },
      { order: sorted, pack: true },
      { order: [...sorted].reverse(), pack: true },
    ];
    let best = Infinity;
    for (const { order, pack } of passes) {
      const { shapes, cost, clean } = this.run(order, pack, placed);
      if (cost < best - 1e-6) {
        best = cost;
        order.forEach((i, k) => (paths[i] = shapes[k]));
      }
      if (clean || this.tried > ENOUGH) break;
    }
    for (const i of members) placed[i] = this.segs(i, paths[i]);
  }

  /** 束の並び: 動く端が広がっている向きの順。 */
  private sorted(members: number[]): number[] {
    const tip = (i: number) => this.lanes[i].options[0][this.lanes[i].options[0].length - 1];
    const spread = (values: number[]) => Math.max(...values) - Math.min(...values);
    const wide = spread(members.map((i) => tip(i).x)) >= spread(members.map((i) => tip(i).y));
    const key = (i: number) => (wide ? tip(i) : swap(tip(i)));
    return [...members].sort((a, b) => key(a).x - key(b).x || key(a).y - key(b).y || a - b);
  }
}

const samePoint = (a: Point | null, b: Point | null) => a === b || (!!a && !!b && a.x === b.x && a.y === b.y);
const sameBody = (a: Body | null, b: Body | null) =>
  a === b || (!!a && !!b && samePoint(a.min, b.min) && samePoint(a.max, b.max));

/** 全部の配線の形を決める (結果は`lanes`と同じ並び)。 */
export function assign(lanes: Lane[], walls: Wall[], marks: Marks, bodies: Body[]): Point[][] {
  if (!lanes.length) return [];
  const segs = noSegs();
  for (const w of walls) addSegs(segs, w.points, w.net);
  const fixed: Walls = { h: rowsOf(segs.h), v: rowsOf(segs.v), slant: segs.slant };
  const crossed = lanes.map((a) => lanes.map((b) => a.net !== b.net && crossings(a.before, b.before) > 0));
  const field = new Field(lanes, fixed, marks, new Bodies(bodies), crossed);

  // 同じ部品の同じ側から出る配線を1つの束とする
  const bundles: number[][] = [];
  lanes.forEach((lane, i) => {
    const bundle = bundles.find(
      ([first]) => samePoint(lanes[first].outward, lane.outward) && sameBody(lanes[first].body, lane.body),
    );
    if (bundle) bundle.push(i);
    else bundles.push([i]);
  });
  const paths = lanes.map((l) => l.options[0]);
  const placed: (Segs | null)[] = lanes.map(() => null);
  for (const bundle of bundles) field.settle(bundle, placed, paths);
  // 先に決めた束は、後の束を知らない。ぶつかっていれば、もう一度だけ決め直す
  if (bundles.length > 1) {
    for (const bundle of bundles) {
      if (bundle.some((i) => !isClean(field.score(i, paths[i], placed)))) field.settle(bundle, placed, paths);
    }
  }
  return paths;
}
