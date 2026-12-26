// 盤が図枠に収まるかの判定 (盤レイアウトの尺度)。
//
// 盤枠の幅と高さを、そのシートの図枠の内側 × 尺度の分母 と比べる。座標はすべて実寸mm。

import type { PanelOutline, Sheet } from "../ipc";
import { frameRect, paperSizeMm, type FrameTemplate } from "./frameTemplate";
import { panelOutlines } from "./panel";
import { SHEET_SCALES, scaleFactor } from "./sheets";

const EPS = 1e-6;

/** 用紙が映すシート座標の範囲 (mm)。Rust `Sheet::paper_in_sheet_mm`。 */
export function paperInSheetMm(sheet: Sheet): { w: number; h: number } {
  const { w, h } = paperSizeMm(sheet);
  const k = scaleFactor(sheet);
  return { w: w * k, h: h * k };
}

/** 盤枠が尺度 1:`scale` で図枠の内側に収まるか。 */
export function outlineFits(sheet: Sheet, frame: FrameTemplate, outline: PanelOutline, scale: number): boolean {
  const { w, h } = paperSizeMm(sheet);
  const r = frameRect(frame, w, h);
  return outline.w <= (r.x1 - r.x0) * scale + EPS && outline.h <= (r.y1 - r.y0) * scale + EPS;
}

export interface Misfit {
  /** 収まらない盤枠の大きさ (mm)。 */
  w: number;
  h: number;
  /** すべての盤枠が収まる尺度の分母 (小さい順)。先頭がいちばん大きく描ける尺度。 */
  fitting: number[];
}

/**
 * 尺度 1:`scale` (省略=シートの尺度) で図枠に収まらない盤枠。`only`を渡すとその盤枠だけを調べる。
 * 収まっていれば、盤枠の無いシートと回路図シートはnull。
 */
export function panelMisfit(
  sheet: Sheet,
  frame: FrameTemplate,
  scale: number = scaleFactor(sheet),
  only?: PanelOutline,
): Misfit | null {
  if (sheet.kind !== "panel") return null;
  const outlines = only ? [only] : panelOutlines(sheet);
  const misfitAt = (s: number) => outlines.find((o) => !outlineFits(sheet, frame, o, s));
  if (!misfitAt(scale)) return null;
  const fitting = SHEET_SCALES.filter((s) => !misfitAt(s));
  // どの尺度でも収まらないときは、その原因の盤枠 (最大の分母でも収まらないもの) を知らせる
  const outside = misfitAt(fitting.length ? scale : Math.max(...SHEET_SCALES))!;
  return { w: outside.w, h: outside.h, fitting };
}
