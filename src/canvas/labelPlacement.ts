// 参照記号・型番・機能ラベル、線番、配線注記を、配線と重ならない場所へ置く規則。
// Rust側 madake-base/src/label_place.rs と同じ規則・同じ順・同じ数値 (共通の見本 label_place_cases.json)。
//
// これまでの置き場所が空いていれば、そこから動かさない。塞がっている文字だけを、決まった順の候補のうち
// 最初に空いている場所へ移す。どの候補も塞がっていれば、これまでの置き場所のまま描く。
//   - シンボルの文字: 配線が横切るときだけ、まとまりごと左、右、下の順
//   - 線番・配線注記: 同じ線分の別の点、ほかの線分、反対側、配線に沿って90度回した向きの順
//   - ケーブル・ハーネスの囲み・図形・図枠の線は、よけられる場所があるときだけよける

import type { Cable, Entity, PinDir, Point, Sheet, SymbolDef, SymbolInstance, TextAnchor, TextEntity, WireNumberGroup, WirePart } from "../ipc";
import { annotationScale } from "./annotationText";
import { CORE_LABEL, cableLabel, isRunCable, runBars, runCountAt, runFans, runLabelAt, runSlash, shieldEllipse } from "./cable";
import { captionLayoutOf } from "./caption";
import { captionAnchor, captionBounds, captionIsInside, resolveInstanceDef, symbolBounds, transformLocal } from "./dynamicSymbol";
import { frameRect, paperSizeMm, revisionLayout, titleBlockOrigin, type FrameTemplate } from "./frameTemplate";
import { HARNESS_FONT, harnessLabelAt } from "./harness";
import { JUMPER_TEXT_HEIGHT_MM, type JumperMark } from "./jumperMarks";
import { TAG_BASELINE_DY, TAG_FONT, netTag, tagDest, tagDir } from "./netTag";
import { contactMapLayout, deviceBlockBounds, type ContactMapRow, type DeviceBlock } from "./relayXref";
import { contactMapOrigin, functionLabelPlacement, overlaps, rectBetween, type PaperRect } from "./relayMarks";
import { paperInSheetMm } from "./sheetFit";
import { shapeCircle, shapeRectCorners } from "./shapes";
import { inSheetSize, scaleFactor } from "./sheets";
import { textAdvanceMm as textWidthMm } from "./strokeFont";
import { LABEL_FONT, REF_LABEL_DY, VALUE_LABEL_DY, functionLabelSlot, functionLabelText, noteTurnDeg } from "./textStyle";
import { legendRect, wireLegends } from "./wireLegend";
import { WIRE_NOTE_FONT, WIRE_NOTE_GAP, longestSegment, wireNoteText } from "./wireNotes";
import { WIRE_NO_FONT, WIRE_NO_GAP, segmentsOfWires, wireNumberSets } from "./wireNumbers";
import { hidesWireNotes, junctionDotRMm } from "./wireStyle";
import { XREF_FONT, XREF_GAP, deviceXrefAt, xrefTextAt } from "./xref";

/** 重なり判定の許容誤差 (mm)。 */
const EPS = 0.01;
/** 文字の見える高さ ÷ 文字高。塞がっているかの判定に使う。 */
const INK_RATIO = 0.75;
/** 文字の見える下端 ÷ 文字高 (下ひげと漢字の下端)。 */
const INK_DESCENT = 0.1;
/** 文字の左右の端に足す幅 ÷ 文字高 (端の字が線の真上にあるときも塞がっているとみなす)。 */
const INK_SIDE = 0.05;
/** 移した文字と、ほかのものとの最小の間隔 (mm)。 */
const CLEARANCE = 0.25;
/** ベースラインより下へ出る分 ÷ 文字高。 */
const DESCENT_RATIO = 0.2;
/** シンボルの外形と、横へ移した文字の間隔 (mm)。 */
const SIDE_GAP = 1.0;
/** 横へ移したシンボルの文字の行送り (mm)。 */
const LINE_PITCH = REF_LABEL_DY - VALUE_LABEL_DY;
/** 横へ移すとき、外形から離していく量 (mm)。 */
const SIDE_STEPS = [0, 2.5, 5];
/** 線分に沿ってずらす間隔 (mm) と、回数の上限 (片側)。 */
const SLIDE_STEP = 2.5;
const SLIDE_MAX = 24;
/** 候補にする線分の数の上限 (長い順)。 */
const SEGMENT_MAX = 8;
/** 配線に沿って回した文字・反対側の横書きの文字と配線の間隔 (mm、注記文字高が既定のとき)。 */
const NEAR_GAP = 0.65;
/** 索引の升目の大きさ (mm、尺度1:1のとき)。 */
const CELL = 10;
/** クロスリファレンスの文字幅の見積り係数。 */
const XREF_CHAR = 0.6;

type Segment = readonly [Point, Point];

/** 1行の文字の置き場所。turnedなら基準点を中心に270度 (時計回り) 回し、用紙の右から読む向きに描く。 */
export interface TextPlace {
  at: Point;
  anchor: TextAnchor;
  turned: boolean;
}

/** 動かしたシンボルの文字のまとまり。nullの行は、このまとまりに入らない。 */
export interface MovedCaption {
  anchor: TextAnchor;
  reference: Point | null;
  value: Point | null;
  function: Point | null;
  deviceXref: Point | null;
  rect: PaperRect;
}

/** 線番か配線注記1件の置き場所。 */
export interface WireText {
  /** 配線注記の元の配線 (線番では空)。 */
  wireId: string;
  text: string;
  place: TextPlace;
  moved: boolean;
  rect: PaperRect;
}

/** シート1枚の文字の置き場所。 */
export interface LabelPlaces {
  captions: Map<string, MovedCaption>;
  numbers: WireText[];
  notes: WireText[];
}

/** シート単体では分からない、図面に描かれるもの。 */
export interface DrawnItems {
  contactMaps?: ReadonlyMap<string, ContactMapRow[]>;
  deviceBlocks?: ReadonlyMap<string, DeviceBlock>;
  deviceXrefs?: ReadonlyMap<string, string>;
  labelXrefs?: ReadonlyMap<string, string>;
  numberGroups?: readonly WireNumberGroup[];
  everyWireNumber?: boolean;
  /** 図枠 (省くと、図枠・表題欄・改訂欄をよけない)。 */
  frame?: FrameTemplate;
  jumperMarks?: readonly JumperMark[];
  /** 電線品番の凡例の行数を決める品番表。 */
  wireParts?: WirePart[];
}

interface Style {
  font: number;
  gap: number;
  near: number;
  /** 横線の上・縦線の左に置くか (線番)。 */
  before: boolean;
}

interface WireTextInput {
  wireId: string;
  text: string;
  /** 先頭が代表線分。 */
  segments: Segment[];
}

/** 線分が矩形の内側を通るか (辺に触れるだけは通らない)。 */
function lineInRect(a: Point, b: Point, r: PaperRect): boolean {
  let t0 = 0;
  let t1 = 1;
  for (const [from, d, lo, hi] of [
    [a.x, b.x - a.x, r.x0 + EPS, r.x1 - EPS],
    [a.y, b.y - a.y, r.y0 + EPS, r.y1 - EPS],
  ]) {
    if (lo >= hi) return false;
    if (Math.abs(d) < 1e-9) {
      if (from <= lo || from >= hi) return false;
    } else {
      const u = (lo - from) / d;
      const v = (hi - from) / d;
      t0 = Math.max(t0, Math.min(u, v));
      t1 = Math.min(t1, Math.max(u, v));
      if (t0 >= t1) return false;
    }
  }
  return true;
}

/** 図面に描かれるものの索引。升目ごとに持ち、近くのものだけを調べる。 */
class PlaceIndex {
  private readonly cells = new Map<number, number[]>();
  private readonly items: { line: Segment | null; box: PaperRect; soft: boolean; removed: boolean }[] = [];

  constructor(readonly cell: number) {}

  private each(r: PaperRect, visit: (key: number) => boolean): boolean {
    const c = (v: number) => Math.floor(v / this.cell);
    const [x1, y1] = [c(r.x1), c(r.y1)];
    for (let x = c(r.x0); x <= x1; x += 1) {
      for (let y = c(r.y0); y <= y1; y += 1) {
        if (visit(x * 0x100000 + y)) return true;
      }
    }
    return false;
  }

  /** softは、空いている場所が無ければ横切ってよいもの (ケーブル・囲み・図形・図枠の線)。番号を返す。 */
  add(box: PaperRect, soft = false, line: Segment | null = null): number {
    const id = this.items.push({ line, box, soft, removed: false }) - 1;
    this.each(box, (key) => {
      const list = this.cells.get(key);
      if (list) list.push(id);
      else this.cells.set(key, [id]);
      return false;
    });
    return id;
  }

  setRemoved(id: number, removed: boolean): void {
    this.items[id].removed = removed;
  }

  addLine(a: Point, b: Point, soft = false): void {
    this.add(rectBetween(a, b), soft, [a, b]);
  }

  /** 矩形rに重なる、取り除いていない矩形の番号。 */
  boxesIn(r: PaperRect): Set<number> {
    const out = new Set<number>();
    this.each(r, (key) => {
      for (const id of this.cells.get(key) ?? []) {
        const { line, box, removed } = this.items[id];
        if (!removed && !line && overlaps(box, r)) out.add(id);
      }
      return false;
    });
    return out;
  }

  hit(r: PaperRect, withSoft: boolean): boolean {
    return this.each(r, (key) => {
      for (const id of this.cells.get(key) ?? []) {
        const { line, box, soft, removed } = this.items[id];
        if (removed || (soft && !withSoft)) continue;
        if (line ? lineInRect(line[0], line[1], r) : overlaps(box, r)) return true;
      }
      return false;
    });
  }
}

/** 文字の外接矩形 (ベースラインの上へup、下へdown)。 */
function textRect({ at, anchor, turned }: TextPlace, width: number, up: number, down: number): PaperRect {
  const before = anchor === "start" ? 0 : anchor === "middle" ? width / 2 : width;
  // 270度回すと、文字は下から上へ進み、字の上は左を向く
  return turned
    ? { x0: at.x - up, y0: at.y + before - width, x1: at.x + down, y1: at.y + before }
    : { x0: at.x - before, y0: at.y - up, x1: at.x - before + width, y1: at.y + down };
}

function inkRect(place: TextPlace, text: string, font: number): PaperRect {
  const r = textRect(place, textWidthMm(text, font), font * INK_RATIO, font * INK_DESCENT);
  const side = font * INK_SIDE;
  return place.turned ? grown(r, 0, side, 0, side) : grown(r, side, 0, side, 0);
}

function grown(r: PaperRect, left: number, top: number, right: number, bottom: number): PaperRect {
  return { x0: r.x0 - left, y0: r.y0 - top, x1: r.x1 + right, y1: r.y1 + bottom };
}

function inside(r: PaperRect, paper: PaperRect): boolean {
  return r.x0 >= paper.x0 && r.y0 >= paper.y0 && r.x1 <= paper.x1 && r.y1 <= paper.y1;
}

/** 矩形の4辺。 */
function outline(r: PaperRect): Segment[] {
  const [a, b, c, d] = [
    { x: r.x0, y: r.y0 },
    { x: r.x1, y: r.y0 },
    { x: r.x1, y: r.y1 },
    { x: r.x0, y: r.y1 },
  ];
  return [[a, b], [b, c], [c, d], [d, a]];
}

/** 楕円に内接する16角形の辺。angleは長軸の向き [rad]。 */
function ellipse(center: Point, rx: number, ry: number, angle: number): Segment[] {
  const at = (i: number): Point => {
    const t = (i * Math.PI) / 8;
    const [x, y] = [rx * Math.cos(t), ry * Math.sin(t)];
    return { x: center.x + x * Math.cos(angle) - y * Math.sin(angle), y: center.y + x * Math.sin(angle) + y * Math.cos(angle) };
  };
  return Array.from({ length: 16 }, (_, i): Segment => [at(i), at(i + 1)]);
}

const straight = (at: Point, anchor: TextAnchor): TextPlace => ({ at, anchor, turned: false });
const boxOf = (b: { min: Point; max: Point }): PaperRect => ({ x0: b.min.x, y0: b.min.y, x1: b.max.x, y1: b.max.y });
const midpoint = (a: Point, b: Point): Point => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
const lengthOf = ([a, b]: Segment): number => Math.hypot(b.x - a.x, b.y - a.y);
const isLevel = ([a, b]: Segment): boolean => Math.abs(b.x - a.x) >= Math.abs(b.y - a.y);
const byPosition = (a: Point, b: Point): number => a.y - b.y || a.x - b.x;
/** 文字コード順 (Rustの文字列の比較と同じ)。 */
function byText(a: string, b: string): number {
  const p = [...a];
  const q = [...b];
  for (let i = 0; i < Math.min(p.length, q.length); i += 1) {
    if (p[i] !== q[i]) return p[i].codePointAt(0)! - q[i].codePointAt(0)!;
  }
  return p.length - q.length;
}

interface CaptionRow {
  line: "reference" | "value" | "function";
  text: string;
  rect: PaperRect;
}

/** シンボルの文字の、これまでの置き場所。動かせる行 (上から読む順) と、動かせない行の見える矩形。 */
function captionOf(inst: SymbolInstance, def: SymbolDef): { movable: CaptionRow[]; fixed: PaperRect[] } {
  const layout = captionLayoutOf(inst.attrs);
  const home = captionAnchor(inst, def);
  const placedByUser = [layout?.ref, layout?.value].some((l) => l && !l.hide);
  const within = captionIsInside(inst, def);
  const out: { movable: CaptionRow[]; fixed: PaperRect[] } = { movable: [], fixed: [] };
  const push = (line: CaptionRow["line"], text: string, rect: PaperRect, fixed: boolean) =>
    fixed ? out.fixed.push(rect) : out.movable.push({ line, text, rect });
  const reference = inst.attrs?.hide_reference === "true" ? "" : inst.reference;
  for (const [line, text, dy, custom] of [
    ["reference", reference, REF_LABEL_DY, layout?.ref],
    ["value", inst.value, VALUE_LABEL_DY, layout?.value],
  ] as const) {
    if (!text || custom?.hide) continue;
    const place = custom
      ? straight({ x: inst.at.x + custom.x, y: inst.at.y + custom.y }, custom.anchor)
      : straight({ x: home.x, y: home.top - dy }, home.end ? "end" : "middle");
    push(line, text, inkRect(place, text, custom?.h ?? LABEL_FONT), placedByUser || within);
  }
  const label = functionLabelPlacement(inst, def);
  if (label) {
    const text = functionLabelText(inst) ?? "";
    push("function", text, inkRect(straight(label.at, "middle"), text, label.height), placedByUser || !!functionLabelSlot(def));
  }
  return out;
}

/** 横か下へ移したまとまり。firstは1行目のベースラインの基準点。 */
function stacked(rows: readonly CaptionRow[], anchor: TextAnchor, first: Point, xref: string | undefined): MovedCaption {
  const out: MovedCaption = {
    anchor,
    reference: null,
    value: null,
    function: null,
    deviceXref: null,
    rect: { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity },
  };
  const cover = (r: PaperRect) => {
    out.rect = {
      x0: Math.min(out.rect.x0, r.x0),
      y0: Math.min(out.rect.y0, r.y0),
      x1: Math.max(out.rect.x1, r.x1),
      y1: Math.max(out.rect.y1, r.y1),
    };
  };
  rows.forEach(({ line, text }, i) => {
    const at = { x: first.x, y: first.y + LINE_PITCH * i };
    const width = textWidthMm(text, LABEL_FONT);
    cover(textRect(straight(at, anchor), width, LABEL_FONT, 0));
    out[line] = at;
    if (line !== "reference" || xref === undefined) return;
    const w = XREF_FONT * XREF_CHAR * [...xref].length;
    const x =
      anchor === "start" ? at.x + width + XREF_GAP : anchor === "middle" ? at.x + width / 2 + XREF_GAP : at.x - width - XREF_GAP - w;
    out.deviceXref = { x, y: at.y };
    cover(textRect(straight(out.deviceXref, "start"), w, XREF_FONT, 0));
  });
  return out;
}

/** 動かしたまとまりを、部品と一緒にdだけずらす (ドラッグ中の表示用)。 */
export function shiftedCaption(c: MovedCaption, d: Point): MovedCaption {
  const by = (p: Point | null) => p && { x: p.x + d.x, y: p.y + d.y };
  return {
    anchor: c.anchor,
    reference: by(c.reference),
    value: by(c.value),
    function: by(c.function),
    deviceXref: by(c.deviceXref),
    rect: { x0: c.rect.x0 + d.x, y0: c.rect.y0 + d.y, x1: c.rect.x1 + d.x, y1: c.rect.y1 + d.y },
  };
}

const DIRS: Record<PinDir, Point> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  up: { x: 0, y: -1 },
  down: { x: 0, y: 1 },
};

/** 配線が横切るシンボルの文字のまとまりを移す場所。空いた場所が無ければnull。 */
function moveCaption(
  inst: SymbolInstance,
  def: SymbolDef,
  rows: readonly CaptionRow[],
  xref: string | undefined,
  index: PlaceIndex,
  paper: PaperRect,
): MovedCaption | null {
  const { min, max } = captionBounds(inst, def);
  const height = LINE_PITCH * (rows.length - 1) + LABEL_FONT;
  const widest = Math.max(0, ...rows.map((r) => textWidthMm(r.text, LABEL_FONT)));
  // 1行目のベースライン: 外形の中央・上端・下端にそろえる高さと、左右の辺にピンのある部品のための、角の外 (上・下)
  const baselines = [
    (min.y + max.y - height) / 2,
    min.y,
    max.y - height,
    min.y - SIDE_GAP - height,
    max.y + SIDE_GAP,
  ].map((top) => top + LABEL_FONT);
  // まだ配線の無いピンの前も空けておく (後から配線しても文字が動かない)
  const reach = widest + 2 * SIDE_GAP;
  const leads = def.pins.map((pin): Segment => {
    const d = DIRS[pin.dir ?? "right"];
    const end = { x: pin.at.x + d.x * reach, y: pin.at.y + d.y * reach };
    return [transformLocal(pin.at, inst), transformLocal(end, inst)];
  });
  const free = (anchor: TextAnchor, first: Point, avoidSoft: boolean): MovedCaption | null => {
    const c = stacked(rows, anchor, first, xref);
    const r = grown(c.rect, CLEARANCE, CLEARANCE, CLEARANCE, LABEL_FONT * DESCENT_RATIO);
    return inside(r, paper) && !leads.some(([a, b]) => lineInRect(a, b, r)) && !index.hit(r, avoidSoft) ? c : null;
  };
  // ケーブル・ハーネス境界もよけられる場所が無ければ、それらだけは横切ってよい (配線に横切られるよりは読める)
  for (const soft of [true, false]) {
    for (const step of SIDE_STEPS) {
      for (const y of baselines) {
        const c =
          free("end", { x: min.x - SIDE_GAP - step, y }, soft) ?? free("start", { x: max.x + SIDE_GAP + step, y }, soft);
        if (c) return c;
      }
    }
    const below = free("middle", { x: (min.x + max.x) / 2, y: max.y + SIDE_GAP + LABEL_FONT }, soft);
    if (below) return below;
  }
  return null;
}

/** これまでの置き場所: 代表線分の中点の脇。 */
function homePlace(seg: Segment, s: Style): TextPlace {
  const mid = midpoint(seg[0], seg[1]);
  const d = s.before ? -s.gap : s.gap;
  if (isLevel(seg)) return straight({ x: mid.x, y: mid.y + d }, "middle");
  return straight({ x: mid.x + d, y: mid.y }, s.before ? "end" : "start");
}

/** いつもの側の横書き、反対側の横書き、縦の線に沿った向き (いつもの側・反対側)。 */
type Way = "own" | "other" | "turned-own" | "turned-other";

/** 試す順。横書きを優先する。 */
const WAYS: readonly Way[] = ["own", "other", "turned-own", "turned-other"];
/**
 * 場所をゆずる文字が試す順。狭い所の横書きは、いつもの高さから外れると隣の線の文字に見えるので、
 * 線に沿った向きを優先する。反対側へは移さない (2本の線の間に両方の線番が並び、どちらの線番か分からなくなる)。
 */
const YIELD_WAYS: readonly Way[] = ["turned-own", "own"];

/** 線分の上の点pの脇の置き場所と、避ける範囲。縦の線に沿う向きは縦の線分だけ。 */
function beside(p: Point, level: boolean, way: Way, width: number, s: Style): { place: TextPlace; rect: PaperRect } | null {
  const before = s.before === (way === "own" || way === "turned-own");
  const down = s.font * DESCENT_RATIO;
  const c = CLEARANCE;
  const make = (place: TextPlace, l: number, t: number, r: number, b: number) => ({
    place,
    rect: grown(textRect(place, width, s.font, 0), l, t, r, b),
  });
  if (way === "own") {
    const d = before ? -s.gap : s.gap;
    const place = level
      ? straight({ x: p.x, y: p.y + d }, "middle")
      : straight({ x: p.x + d, y: p.y }, before ? "end" : "start");
    return make(place, c, 0, c, down);
  }
  // 反対側では、隣の線の文字に見えないように、文字の向こう側も自分の線と同じだけ空ける
  if (way === "other") {
    if (level) {
      return before
        ? make(straight({ x: p.x, y: p.y - down - s.near }, "middle"), c, s.near, c, down)
        : make(straight({ x: p.x, y: p.y + s.near + s.font }, "middle"), c, 0, c, down + s.near);
    }
    return before
      ? make(straight({ x: p.x - s.gap, y: p.y }, "end"), s.gap, c, c, down)
      : make(straight({ x: p.x + s.gap, y: p.y }, "start"), c, c, s.gap, down);
  }
  if (level) return null;
  // 線に沿った向き: 字の上が左を向く。線の左ではベースラインが、右では字の上が線の側に来る
  const x = before ? p.x - s.near : p.x + s.near + s.font;
  const place: TextPlace = { at: { x, y: p.y }, anchor: "middle", turned: true };
  return before ? make(place, s.near, c, 0, c) : make(place, 0, c, s.near, c);
}

/** 線分に沿った点を、中点から近い順に調べる。needは文字が線分の向きに占める長さ。 */
function slide<T>(seg: Segment, need: number, toEnds: boolean, visit: (p: Point) => T | null): T | null {
  const [a, b] = seg;
  const len = lengthOf(seg);
  const mid = midpoint(a, b);
  // 上・左の端から数える (配線を引いた向きによらない)
  const sign = byPosition(b, a) < 0 ? -1 : 1;
  const ux = len > 0 ? (sign * (b.x - a.x)) / len : 0;
  const uy = len > 0 ? (sign * (b.y - a.y)) / len : 0;
  const room = (len - need) / 2;
  const steps = room > 0 ? Math.min(Math.floor((room + 1e-9) / SLIDE_STEP), SLIDE_MAX) : 0;
  const at = (d: number) => visit({ x: mid.x + ux * d, y: mid.y + uy * d });
  let found = at(0);
  for (let i = 1; i <= steps && !found; i += 1) found = at(-SLIDE_STEP * i) ?? at(SLIDE_STEP * i);
  if (found) return found;
  // 最後に、線分の端にそろえた位置も調べる (短い線分では、2.5mmずつの点の間にだけ空きがあることがある)。
  // 縦の線の脇の横書き (toEndsが偽) は、折れ角の先へ伸びて次の線の文字に見えるので、端までは寄せない
  const end = room - CLEARANCE;
  return toEnds && steps < SLIDE_MAX && end > SLIDE_STEP * steps ? (at(-end) ?? at(end)) : null;
}

/** 線番・配線注記1件を移す場所。空いた場所が無ければnull。waysは順に試す置き方、avoidは順に試す避け方 (真ならケーブルなども避ける)。freeは避けた範囲。 */
function moveWireText(
  t: WireTextInput,
  s: Style,
  index: PlaceIndex,
  paper: PaperRect,
  ways: readonly Way[],
  avoid: readonly boolean[],
): { place: TextPlace; free: PaperRect } | null {
  const width = textWidthMm(t.text, s.font);
  const { segments } = t;
  const tryWay = (way: Way, avoidSoft: boolean): { place: TextPlace; free: PaperRect } | null => {
    const turned = way === "turned-own" || way === "turned-other";
    for (let i = 0; i < segments.length; i += 1) {
      const seg = segments[i];
      const level = isLevel(seg);
      const need = level || turned ? width : s.font;
      // 短い線分の文字は、どの配線のものか分からなくなる。代表線分だけは、はみ出しても中点に置ける
      if ((i > 0 || turned) && lengthOf(seg) + 2 * s.near < need) continue;
      const found = slide(seg, need, level || turned, (p) => {
        const b = beside(p, level, way, width, s);
        return b && inside(b.rect, paper) && !index.hit(b.rect, avoidSoft) ? { place: b.place, free: b.rect } : null;
      });
      if (found) return found;
    }
    return null;
  };
  for (const soft of avoid) {
    for (const way of ways) {
      const found = tryWay(way, soft);
      if (found) return found;
    }
  }
  return null;
}

/** 配線の線分を長い順 (同じ長さは上・左から) に並べたもの。先頭は代表線分。 */
function segmentsOf(wires: readonly (readonly Point[])[]): Segment[] {
  const all = segmentsOfWires(wires);
  if (all.length < 2) return all;
  const home = longestSegment(all)!;
  // 計算の誤差だけ違う長さを同じとみなすため、1/1000mmに丸めて比べる
  const sorted = all
    .map((seg) => ({ seg, len: Math.round(lengthOf(seg) * 1000), mid: midpoint(seg[0], seg[1]) }))
    .sort((p, q) => q.len - p.len || byPosition(p.mid, q.mid))
    .map((p) => p.seg);
  return [home, ...sorted.filter((s) => s !== home)].slice(0, SEGMENT_MAX);
}

/** シートの文字の置き場所を決める。 */
export function labelPlaces(sheet: Sheet, defs: Map<string, SymbolDef>, drawn: DrawnItems = {}): LabelPlaces {
  const out: LabelPlaces = { captions: new Map(), numbers: [], notes: [] };
  const entities: Entity[] = Object.values(sheet.entities).sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  if (!entities.some((e) => e.kind === "wire")) return out;
  const scale = annotationScale(sheet);
  const index = new PlaceIndex(CELL * scaleFactor(sheet));
  const size = paperInSheetMm(sheet);
  const paper: PaperRect = { x0: 0, y0: 0, x1: size.w, y1: size.h };
  for (const e of entities) {
    if (e.kind !== "wire") continue;
    for (let i = 1; i < e.points.length; i += 1) index.addLine(e.points[i - 1], e.points[i]);
  }

  // 1. 配線だけの索引で、横切られているシンボルの文字を見つける
  const crossed: { inst: SymbolInstance; def: SymbolDef; rows: CaptionRow[] }[] = [];
  const boxes: PaperRect[] = [];
  const maps: { inst: SymbolInstance; def: SymbolDef; rows: ContactMapRow[] }[] = [];
  for (const e of entities) {
    if (e.kind !== "symbol") continue;
    const def = resolveInstanceDef(e, defs);
    if (!def) continue;
    const block = drawn.deviceBlocks?.get(e.id);
    if (block) {
      boxes.push(boxOf(deviceBlockBounds(e, block)));
      continue;
    }
    boxes.push(boxOf(symbolBounds(e, def)));
    const { movable, fixed } = captionOf(e, def);
    boxes.push(...fixed);
    const rows = drawn.contactMaps?.get(e.id);
    if (rows?.length) maps.push({ inst: e, def, rows });
    if (movable.some((r) => index.hit(r.rect, false))) crossed.push({ inst: e, def, rows: movable });
    else boxes.push(...movable.map((r) => r.rect), ...homeDeviceXref(e, def, drawn));
  }
  addOtherItems(index, sheet, entities, defs, drawn, scale);
  addPageItems(index, sheet, drawn);
  for (const r of boxes) index.add(r);

  // 2. 横切られているまとまりを、上・左のシンボルから順に移す
  crossed.sort((a, b) => byPosition(a.inst.at, b.inst.at));
  const kept: PaperRect[] = [];
  for (const { inst, def, rows } of crossed) {
    const moved = moveCaption(inst, def, rows, drawn.deviceXrefs?.get(inst.id), index, paper);
    if (moved) {
      index.add(moved.rect);
      out.captions.set(inst.id, moved);
    } else kept.push(...rows.map((r) => r.rect), ...homeDeviceXref(inst, def, drawn));
  }
  for (const r of kept) index.add(r);
  for (const { inst, def, rows } of maps) {
    const top = contactMapOrigin(inst, def, out.captions.get(inst.id));
    const { width, height } = contactMapLayout(rows, 0, 0);
    index.add({ x0: top.x - width / 2, y0: top.y, x1: top.x + width / 2, y1: top.y + height });
  }

  // 3. 線番、配線注記の順に、空いているものを先に決めてから、塞がっているものを移す
  const number: Style = { font: WIRE_NO_FONT * scale, gap: WIRE_NO_GAP * scale, near: NEAR_GAP * scale, before: true };
  const note: Style = { font: WIRE_NOTE_FONT * scale, gap: WIRE_NOTE_GAP * scale, near: NEAR_GAP * scale, before: false };
  const texts: { input: WireTextInput; style: Style }[] = [];
  if (!sheet.hide_wire_numbers) {
    for (const set of wireNumberSets(entities, drawn.numberGroups, drawn.everyWireNumber)) {
      const segments = segmentsOf(set.wires);
      if (segments.length) texts.push({ input: { wireId: "", text: set.number, segments }, style: number });
    }
  }
  const numbers = texts.length;
  if (!hidesWireNotes(sheet)) {
    for (const e of entities) {
      if (e.kind !== "wire") continue;
      const text = wireNoteText(e);
      const segments = text ? segmentsOf([e.points]) : [];
      if (segments.length) texts.push({ input: { wireId: e.id, text, segments }, style: note });
    }
  }
  const placed = placeWireTexts(texts, numbers, index, paper);
  out.numbers = placed.slice(0, numbers);
  out.notes = placed.slice(numbers);
  return out;
}

/** 注記の文字の外接矩形 (Rust側 leader::text_bounds と同じ。基準点を中心に回した箱)。 */
function noteBox(note: TextEntity): PaperRect {
  const { at, height } = note;
  const r = textRect(straight(at, note.anchor ?? "start"), textWidthMm(note.text, height), height, 0);
  const deg = noteTurnDeg(note.rotation);
  const turn = (x: number, y: number): Point => {
    const [dx, dy] = [x - at.x, y - at.y];
    if (deg === 90) return { x: at.x - dy, y: at.y + dx };
    if (deg === 180) return { x: at.x - dx, y: at.y - dy };
    if (deg === 270) return { x: at.x + dy, y: at.y - dx };
    return { x, y };
  };
  return rectBetween(turn(r.x0, r.y0), turn(r.x1, r.y1));
}

/** 動かしていない参照記号の脇のデバイス単位クロスリファレンスの矩形 (無ければ空)。 */
function homeDeviceXref(inst: SymbolInstance, def: SymbolDef, drawn: DrawnItems): PaperRect[] {
  const text = drawn.deviceXrefs?.get(inst.id);
  if (text === undefined) return [];
  const at = deviceXrefAt(inst, symbolBounds(inst, def), captionBounds(inst, def).min.y, captionAnchor(inst, def));
  const width = XREF_FONT * XREF_CHAR * [...text].length;
  return [textRect(straight(at, "start"), width, XREF_FONT * INK_RATIO, XREF_FONT * INK_DESCENT)];
}

/** 図枠・表題欄・改訂欄・電線品番の凡例・端子台のジャンパを索引へ入れる。 */
function addPageItems(index: PlaceIndex, sheet: Sheet, drawn: DrawnItems): void {
  const { frame } = drawn;
  if (frame) {
    // 図枠は用紙の寸法なので、図の座標 (盤レイアウトの尺度) に直す
    const k = scaleFactor(sheet);
    const paper = paperSizeMm(sheet);
    const corners = (x0: number, y0: number, x1: number, y1: number) => rectBetween({ x: x0 * k, y: y0 * k }, { x: x1 * k, y: y1 * k });
    const f = frameRect(frame, paper.w, paper.h);
    for (const [a, b] of outline(corners(f.x0, f.y0, f.x1, f.y1))) index.addLine(a, b, true);
    const title = titleBlockOrigin(frame, paper.w, paper.h);
    const top = title.y - (revisionLayout(sheet, frame)?.h ?? 0);
    index.add(corners(title.x, top, title.x + frame.title_block.w, title.y + frame.title_block.h));
  }
  for (const legend of wireLegends(sheet)) {
    const r = legendRect(sheet, drawn.wireParts, legend);
    index.add({ x0: r.x, y0: r.y, x1: r.x + r.w, y1: r.y + r.h });
  }
  for (const mark of drawn.jumperMarks ?? []) {
    if (mark.kind === "line") index.addLine(mark.from, mark.to, true);
    else if (mark.kind === "text") {
      const place: TextPlace = { at: mark.at, anchor: mark.end ? "end" : "start", turned: mark.vertical };
      index.add(inkRect(place, mark.text, JUMPER_TEXT_HEIGHT_MM));
    }
  }
}

/** ケーブルの線・シールドの楕円は横切ってよいもの、名前・芯数・芯の呼び名は重ねないもの。 */
function addCable(index: PlaceIndex, sheet: Sheet, defs: ReadonlyMap<string, SymbolDef>, c: Cable): void {
  const lines: Segment[] = [];
  const texts: [Point | null, TextAnchor, number, string][] = [];
  for (const points of [c.points, c.run ?? []]) {
    for (let i = 1; i < points.length; i += 1) lines.push([points[i - 1], points[i]]);
  }
  if (isRunCable(c)) {
    const slash = runSlash(c);
    if (slash) lines.push(slash);
    lines.push(...runBars(sheet, c, defs));
    for (const { from, to, core } of runFans(sheet, c)) {
      lines.push([from, to]);
      texts.push([{ x: to.x, y: to.y - 0.8 }, "middle", CORE_LABEL, core]);
    }
    texts.push([runCountAt(c), "start", 2, String(c.core_count)], [runLabelAt(c), "start", 2.5, cableLabel(c)]);
  } else if (c.points.length >= 2) {
    const [a, b] = c.points;
    const top = a.y <= b.y ? a : b;
    texts.push([{ x: top.x + 1.5, y: top.y - 1.5 }, "start", 2.5, cableLabel(c)]);
  }
  // 定義線のケーブルは、シールドの設定が無くても、印刷ではいつも楕円で囲む
  const shield = c.shield || !isRunCable(c) ? shieldEllipse(c) : null;
  if (shield) lines.push(...ellipse(shield.center, shield.rx, shield.ry, shield.angle));
  for (const [a, b] of lines) index.addLine(a, b, true);
  for (const [at, anchor, font, text] of texts) if (at) index.add(inkRect(straight(at, anchor), text, font));
}

/**
 * ネットラベル・注記・接続の丸・ケーブルとハーネスの名前と、空きが無ければ横切ってよい線
 * (ケーブル・ハーネス境界・図形) を索引へ入れる。
 */
function addOtherItems(
  index: PlaceIndex,
  sheet: Sheet,
  entities: readonly Entity[],
  defs: ReadonlyMap<string, SymbolDef>,
  drawn: DrawnItems,
  scale: number,
): void {
  const r = junctionDotRMm(sheet);
  for (const e of entities) {
    if (e.kind === "junction") {
      index.add({ x0: e.at.x - r, y0: e.at.y - r, x1: e.at.x + r, y1: e.at.y + r });
    } else if (e.kind === "text" && e.text) {
      index.add(noteBox(inSheetSize(sheet, e)));
    } else if (e.kind === "net_label" && e.name) {
      const font = TAG_FONT * scale;
      const xref = drawn.labelXrefs?.get(e.id) ?? (tagDir(e) ? (tagDest(e) ?? undefined) : undefined);
      const tag = netTag(e, font, sheet.xref_style ?? "zone", xref ?? null);
      if (tag) {
        const ys = tag.points.map((p) => p.y);
        index.add({ x0: tag.left, y0: Math.min(...ys), x1: tag.right, y1: Math.max(...ys) });
      } else {
        index.add(inkRect(straight({ x: e.at.x, y: e.at.y - TAG_BASELINE_DY * scale }, "start"), e.name, font));
      }
      if (xref !== undefined && !(tag && (tag.bold || tag.destAt))) {
        const place = tag ? straight(tag.xrefAt, tag.xrefAnchor) : straight(xrefTextAt(e, font), "start");
        const size = XREF_FONT * scale;
        index.add(textRect(place, size * XREF_CHAR * [...xref].length, size * INK_RATIO, size * INK_DESCENT));
      }
    } else if (e.kind === "cable") {
      addCable(index, sheet, defs, e);
    } else if (e.kind === "harness") {
      e.points.forEach((p, i) => index.addLine(p, e.points[(i + 1) % e.points.length], true));
      const at = e.name.trim() ? harnessLabelAt(e.points) : null;
      if (at) index.add(inkRect(straight(at, "start"), e.name.trim(), HARNESS_FONT));
    } else if (e.kind === "shape" && e.points.length >= 2) {
      const corners = e.shape === "rect" ? shapeRectCorners(e.points) : null;
      const circle = e.shape === "circle" ? shapeCircle(e.points) : null;
      const sides = corners
        ? outline(boxOf(corners))
        : circle
          ? ellipse(circle.center, circle.r, circle.r, 0)
          : e.points.slice(1).map((p, i): Segment => [e.points[i], p]);
      for (const [a, b] of sides) index.addLine(a, b, true);
    }
  }
}

function placeWireTexts(
  texts: readonly { input: WireTextInput; style: Style }[],
  numbers: number,
  index: PlaceIndex,
  paper: PaperRect,
): WireText[] {
  const mids = texts.map(({ input }) => midpoint(input.segments[0][0], input.segments[0][1]));
  const out = texts.map(({ input, style }): WireText => {
    const place = homePlace(input.segments[0], style);
    return { wireId: input.wireId, text: input.text, place, moved: false, rect: inkRect(place, input.text, style.font) };
  });
  // 線番を先に、同じ種類の中では上・左から順に決める (配線のidや引いた順によらない)
  const order = out
    .map((_, i) => i)
    .sort(
      (a, b) =>
        Number(a >= numbers) - Number(b >= numbers) ||
        byPosition(mids[a], mids[b]) ||
        byText(out[a].text, out[b].text) ||
        a - b,
    );
  const blocked: number[] = [];
  const ids = new Map<number, number>();
  for (const i of order) {
    if (index.hit(out[i].rect, true)) blocked.push(i);
    else ids.set(i, index.add(out[i].rect));
  }
  const moved = (i: number, ways: readonly Way[], avoid: readonly boolean[]): PaperRect | null => {
    const { input, style } = texts[i];
    const found = moveWireText(input, style, index, paper, ways, avoid);
    if (!found) return null;
    const { place } = found;
    out[i] = { ...out[i], place, moved: true, rect: inkRect(place, input.text, style.font) };
    return found.free;
  };
  let stuck: number[] = [];
  for (const i of blocked) {
    // ケーブルなどだけに横切られる文字は、何も横切らない場所が無ければ動かさない
    const homeIsOpen = !index.hit(out[i].rect, false);
    if (moved(i, WAYS, homeIsOpen ? [true] : [true, false]) || homeIsOpen) ids.set(i, index.add(out[i].rect));
    else stuck.push(i);
  }
  // 空きの無い文字は、近くの文字を1つ別の場所へ移すと両方が空いた場所に入るなら、そうする
  const rank = new Map(order.map((i, n) => [i, n]));
  const owner = new Map([...ids].map(([i, id]) => [id, i]));
  const swapped = (i: number): boolean => {
    const { input, style } = texts[i];
    const half = textWidthMm(input.text, style.font) + style.font;
    const mid = mids[i];
    const near: PaperRect = { x0: mid.x - half, y0: mid.y - half, x1: mid.x + half, y1: mid.y + half };
    const others = [...index.boxesIn(near)].flatMap((id) => (owner.has(id) ? [{ id, j: owner.get(id)! }] : []));
    others.sort((p, q) => rank.get(p.j)! - rank.get(q.j)!);
    return others.some(({ id, j }) => {
      const [a, b] = [out[i], out[j]];
      index.setRemoved(id, true);
      const free = moved(i, WAYS, [true, false]);
      if (free) {
        // 相手は、この文字のまわりの空きも避ける
        const mine = index.add(free);
        const both = moved(j, YIELD_WAYS, [true, false]);
        index.setRemoved(mine, true);
        if (both) {
          for (const k of [i, j]) {
            const added = index.add(out[k].rect);
            ids.set(k, added);
            owner.set(added, k);
          }
          return true;
        }
      }
      index.setRemoved(id, false);
      [out[i], out[j]] = [a, b];
      return false;
    });
  };
  stuck = stuck.filter((i) => !swapped(i));
  // どこにも空きの無い文字は、いつもの場所に描く。そこに重なる文字のほうを、空いている場所へ移す
  const taken = new PlaceIndex(index.cell);
  for (const i of stuck) {
    taken.add(out[i].rect);
    index.add(out[i].rect);
  }
  for (const i of order) {
    const id = ids.get(i);
    if (id === undefined || !taken.hit(out[i].rect, false)) continue;
    index.setRemoved(id, true);
    if (moved(i, WAYS, [true, false])) index.add(out[i].rect);
    else index.setRemoved(id, false);
  }
  return out;
}
