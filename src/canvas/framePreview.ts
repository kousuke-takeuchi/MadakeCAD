// 図枠テンプレートのプレビューの描画 (図枠選択ダイアログの中央)。

import type { Sheet } from "../ipc";
import { bindOverlays, paperSizeMm, type BindContext, type FrameTemplate } from "./frameTemplate";
import { renderSheet } from "./renderer";
import { theme } from "./theme";
import { VIEW_CLASSES, type ViewClass } from "./viewClasses";
import { Viewport } from "./viewport";

/** 図枠以外の表示クラス (プレビューでは隠す)。 */
const HIDDEN: ReadonlySet<ViewClass> = new Set(
  VIEW_CLASSES.map((v) => v.id).filter((id) => id !== "frame"),
);

export interface FramePreview {
  template: FrameTemplate;
  sheet: Sheet;
  bind: BindContext;
  /** 描く範囲 (px)。 */
  width: number;
  height: number;
}

/** 用紙全体が収まる大きさで図枠を描き、空欄に入るバインドを青字で重ねる。 */
export function drawFramePreview(
  ctx: CanvasRenderingContext2D,
  { template, sheet, bind, width, height }: FramePreview,
  monoFont: string,
): void {
  const { w, h } = paperSizeMm(sheet);
  const vp = new Viewport();
  vp.fit(w, h, width, height, 14);
  // 図枠は用紙の座標で描く。盤レイアウトの尺度は表題欄の文字 (bind) にだけ使う
  renderSheet(ctx, { ...sheet, scale: 1 }, [], vp, {
    selection: new Set(),
    cursor: null,
    hidden: HIDDEN,
    frame: template,
    bind,
  });

  // 空欄に入るバインドを青字で重ねる (値が入っている欄には重ねない)
  ctx.fillStyle = theme.bindPlaceholder;
  for (const o of bindOverlays(sheet, template, bind)) {
    const p = vp.toScreen({ x: o.x, y: o.y });
    ctx.textAlign = o.align === "middle" ? "center" : o.align === "end" ? "right" : "left";
    ctx.font = `${Math.max(8, o.size * vp.scale)}px ${monoFont}`;
    ctx.fillText(o.text, p.x, p.y);
  }
  ctx.textAlign = "left";
}
