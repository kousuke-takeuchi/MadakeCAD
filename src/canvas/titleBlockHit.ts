// 表題欄の当たり判定 (ダブルクリックで「シートのプロパティ」を開く)。

import type { Sheet } from "../ipc";
import { paperSizeMm, titleBlockOrigin, type FrameTemplate } from "./frameTemplate";
import { scaleFactor } from "./sheets";

/** シート座標の点が表題欄の中か。盤レイアウトシートは尺度で用紙の座標に直す。 */
export function inTitleBlock(sheet: Sheet, frame: FrameTemplate, world: { x: number; y: number }): boolean {
  const { w, h } = paperSizeMm(sheet);
  const k = scaleFactor(sheet);
  const origin = titleBlockOrigin(frame, w, h);
  const x = world.x / k - origin.x;
  const y = world.y / k - origin.y;
  return x >= 0 && y >= 0 && x <= frame.title_block.w && y <= frame.title_block.h;
}
