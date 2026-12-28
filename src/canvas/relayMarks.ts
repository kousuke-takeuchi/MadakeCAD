// リレーの注記 (接点マップ・コイル所在) を紙面のどこに置くか。
// Rust側 madake-base/src/relay_xref.rs の contact_map_origin / coil_location_at と同じ規則。

import type { PinDir, Point, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { captionLayoutOf } from "./caption";
import { captionAnchor, captionBounds, symbolBounds, transformLocal } from "./dynamicSymbol";
import { CONTACT_MAP_FONT, CONTACT_MAP_GAP } from "./relayXref";
import {
  FUNCTION_LABEL_DY,
  FUNCTION_LABEL_FONT,
  LABEL_FONT,
  REF_LABEL_DY,
  VALUE_LABEL_DY,
  functionLabelFallbackAt,
  functionLabelSlot,
  functionLabelText,
} from "./textStyle";
import { textWidthMm } from "./textWidth";
import type { LabelPlaces } from "./labelPlacement";
import type { WireNoteLabel } from "./wireNotes";

/** シンボル外形の左右の端からコイル所在テキストまでの間隔 (mm)。 */
export const COIL_LOCATION_GAP = 1.0;
/** シンボル外形の上端・下端からコイル所在テキストまでの間隔 (mm)。 */
export const COIL_LOCATION_VGAP = 1.0;
/** 機能ラベルのベースラインから接点マップ上端までの間隔 (mm)。 */
export const CONTACT_MAP_LABEL_GAP = 1.5;
/** コイル所在の文字と配線の間に空ける最小の間隔 (mm)。 */
const WIRE_CLEARANCE = 0.25;
/** 文字幅の見積り係数 (文字高さに対する1文字の平均幅)。 */
const CHAR_WIDTH_RATIO = 0.6;
/** 矩形の重なり判定の許容誤差 mm (Rust側 tidy::EPS と同じ)。 */
const RECT_EPS = 0.01;

/** 軸に平行な矩形 (用紙座標mm)。配線の区間は幅が0になる。 */
export interface PaperRect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

const DIRS: Record<PinDir, Point> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  up: { x: 0, y: -1 },
  down: { x: 0, y: 1 },
};

/** 機能ラベルの位置と文字高。機能ラベルが無ければnull。 */
export function functionLabelPlacement(inst: SymbolInstance, def: SymbolDef): { at: Point; height: number } | null {
  if (!functionLabelText(inst)) return null;
  const slot = functionLabelSlot(def);
  if (slot) return { at: transformLocal(slot.at, inst), height: slot.height };
  return { at: functionLabelFallbackAt(inst, captionBounds(inst, def)), height: FUNCTION_LABEL_FONT };
}

/**
 * コイルの接点マップの基準点 (表の中心X, 表の上端Y)。シンボル外形の下端から
 * CONTACT_MAP_GAPだけ空けてぶら下げる。機能ラベルがあれば、その下にぶら下げる。
 */
export function contactMapOrigin(
  inst: SymbolInstance,
  def: SymbolDef,
  /** 動かした文字 (labelPlacement)。機能ラベルを横へ移したコイルでは、表を外形のすぐ下に付ける。 */
  moved?: { function: Point | null } | null,
): Point {
  const top = symbolBounds(inst, def).max.y + CONTACT_MAP_GAP;
  const label = moved?.function ? null : functionLabelPlacement(inst, def);
  return { x: inst.at.x, y: label ? Math.max(top, label.at.y + CONTACT_MAP_LABEL_GAP) : top };
}

export function rectBetween(a: Point, b: Point): PaperRect {
  return { x0: Math.min(a.x, b.x), y0: Math.min(a.y, b.y), x1: Math.max(a.x, b.x), y1: Math.max(a.y, b.y) };
}

export function overlaps(a: PaperRect, b: PaperRect): boolean {
  return a.x0 < b.x1 - RECT_EPS && b.x0 < a.x1 - RECT_EPS && a.y0 < b.y1 - RECT_EPS && b.y0 < a.y1 - RECT_EPS;
}

/** ベースライン位置・幅・文字高・寄せ方から、文字の外接矩形を見積もる。 */
function textRect(at: Point, width: number, height: number, align: "left" | "center" | "right"): PaperRect {
  const x0 = align === "left" ? at.x : align === "center" ? at.x - width / 2 : at.x - width;
  return { x0, y0: at.y - height, x1: x0 + width, y1: at.y };
}

function widthAt(text: string, font: number): number {
  return font * CHAR_WIDTH_RATIO * [...text].length;
}

/** インスタンス自身の参照記号・型番・機能ラベルが紙面で占める矩形 (描かない欄は含まない)。 */
function labelRects(inst: SymbolInstance, def: SymbolDef): PaperRect[] {
  const caption = captionAnchor(inst, def);
  const layout = captionLayoutOf(inst.attrs);
  const out: PaperRect[] = [];
  const reference = inst.attrs?.hide_reference === "true" ? "" : inst.reference;
  for (const [text, dy, line] of [
    [reference, REF_LABEL_DY, layout?.ref],
    [inst.value, VALUE_LABEL_DY, layout?.value],
  ] as const) {
    if (!text || line?.hide) continue;
    if (line) {
      const font = line.h ?? LABEL_FONT;
      const align = line.anchor === "start" ? "left" : line.anchor === "end" ? "right" : "center";
      out.push(textRect({ x: inst.at.x + line.x, y: inst.at.y + line.y }, widthAt(text, font), font, align));
    } else {
      const at = { x: caption.x, y: caption.top - dy };
      out.push(textRect(at, widthAt(text, LABEL_FONT), LABEL_FONT, caption.end ? "right" : "center"));
    }
  }
  const label = functionLabelPlacement(inst, def);
  if (label) {
    const width = textWidthMm(functionLabelText(inst) ?? "", label.height);
    out.push(textRect(label.at, width, label.height, "center"));
  }
  return out;
}

/** シートの配線の区間ごとの矩形。coilLocationAtが配線を避けるために使う。 */
export function wireRects(sheet: Pick<Sheet, "entities">): PaperRect[] {
  const out: PaperRect[] = [];
  for (const e of Object.values(sheet.entities)) {
    if (e.kind !== "wire") continue;
    for (let i = 1; i < e.points.length; i += 1) out.push(rectBetween(e.points[i - 1], e.points[i]));
  }
  return out;
}

/** シンボルのピンから外へ向かう長さreachの線。 */
function pinLeadRects(inst: SymbolInstance, def: SymbolDef, reach: number): PaperRect[] {
  return def.pins.map((pin) => {
    const dir = DIRS[pin.dir ?? "right"];
    const end = { x: pin.at.x + dir.x * reach, y: pin.at.y + dir.y * reach };
    return rectBetween(transformLocal(pin.at, inst), transformLocal(end, inst));
  });
}

/**
 * 接点の脇に置くコイル所在テキストの基準点 (テキストは左揃え、G22)。
 *
 * 配線に重ならない最初の場所に置く。順に、右 (外形右端+COIL_LOCATION_GAP、シンボル中央の
 * 高さ)、上、下、機能ラベルの下、左。横向きの接点は右のピンから配線が出るので上、縦向きの
 * 接点は右が空いているので右になる。配線がまだ無くても、ピンから出る向きは配線があるものとして
 * 扱うので、配線しても文字は動かない。
 *
 * notesはそのシートの配線注記 (wireNoteLabels)、noteFontはその文字高 (wireNoteFont、注記文字高
 * (G20) で伸縮する)、wiresはそのシートの配線 (wireRects)。インスタンス自身の参照記号・型番・
 * 機能ラベルも避ける。全ての場所が塞がっていれば、配線にだけは重ならない場所、それも無ければ上に置く。
 */
export function coilLocationAt(
  inst: SymbolInstance,
  def: SymbolDef,
  text: string,
  notes: readonly WireNoteLabel[],
  noteFont: number,
  wires: readonly PaperRect[],
): Point {
  const labels = [
    ...notes.map((n) => textRect(n.at, widthAt(n.text, noteFont), noteFont, n.align)),
    ...labelRects(inst, def),
  ];
  return coilLocationClearOf(inst, def, text, labels, wires);
}

/** 置き場所を決めた後の文字 (labelPlacement) を避けるときの版。textsはcoilLocationObstacles。 */
export function coilLocationAmong(
  inst: SymbolInstance,
  def: SymbolDef,
  text: string,
  texts: readonly PaperRect[],
  /** このシンボルの文字を動かしたか (動かした先はtextsに入っている)。 */
  moved: boolean,
  wires: readonly PaperRect[],
): Point {
  return coilLocationClearOf(inst, def, text, moved ? texts : [...texts, ...labelRects(inst, def)], wires);
}

/** 避ける文字の矩形: 全ての配線注記と、動かした線番・シンボルの文字 (Rust側 coil_location_obstacles と同じ)。 */
export function coilLocationObstacles(places: LabelPlaces, noteFont: number): PaperRect[] {
  return [
    ...places.notes.map((n) =>
      n.moved
        ? n.rect
        : textRect(n.place.at, widthAt(n.text, noteFont), noteFont, n.place.anchor === "middle" ? "center" : "left"),
    ),
    ...places.numbers.filter((n) => n.moved).map((n) => n.rect),
    ...[...places.captions.values()].map((c) => c.rect),
  ];
}

function coilLocationClearOf(
  inst: SymbolInstance,
  def: SymbolDef,
  text: string,
  labels: readonly PaperRect[],
  wires: readonly PaperRect[],
): Point {
  const bounds = symbolBounds(inst, def);
  const font = CONTACT_MAP_FONT;
  const width = widthAt(text, font);
  const below = bounds.max.y + COIL_LOCATION_VGAP + font;
  const candidates: Point[] = [
    { x: bounds.max.x + COIL_LOCATION_GAP, y: inst.at.y },
    { x: bounds.min.x, y: bounds.min.y - COIL_LOCATION_VGAP },
    { x: bounds.min.x, y: below },
    { x: bounds.min.x, y: below + FUNCTION_LABEL_DY },
    { x: bounds.min.x - COIL_LOCATION_GAP - width, y: inst.at.y },
  ];
  const leads = pinLeadRects(inst, def, width + 2 * COIL_LOCATION_GAP);
  const clearOfWires = (at: Point) => {
    const r = textRect(at, width, font, "left");
    // 配線に接する位置も避ける
    const near = {
      x0: r.x0 - WIRE_CLEARANCE,
      y0: r.y0 - WIRE_CLEARANCE,
      x1: r.x1 + WIRE_CLEARANCE,
      y1: r.y1 + WIRE_CLEARANCE,
    };
    return !leads.some((w) => overlaps(near, w)) && !wires.some((w) => overlaps(near, w));
  };
  const clearOfLabels = (at: Point) => {
    const r = textRect(at, width, font, "left");
    return !labels.some((l) => overlaps(r, l));
  };
  return (
    candidates.find((at) => clearOfLabels(at) && clearOfWires(at)) ?? candidates.find(clearOfWires) ?? candidates[1]
  );
}
