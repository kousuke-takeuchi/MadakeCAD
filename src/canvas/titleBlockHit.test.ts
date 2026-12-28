// 表題欄の当たり判定の仕様。
import { describe, expect, it } from "vitest";
import type { Sheet } from "../ipc";
import { DEFAULT_FRAME_TEMPLATE, paperSizeMm, titleBlockOrigin } from "./frameTemplate";
import { inTitleBlock } from "./titleBlockHit";

const sheet = (extra: Partial<Sheet> = {}) => ({ size: "A3", orientation: "Landscape", ...extra }) as Sheet;
const { w, h } = paperSizeMm(sheet());
const origin = titleBlockOrigin(DEFAULT_FRAME_TEMPLATE, w, h);

describe("title block hit test", () => {
  // ja: 表題欄の内側と端は当たり、外は当たらない
  it("hits inside and on the edge of the title block only", () => {
    expect(inTitleBlock(sheet(), DEFAULT_FRAME_TEMPLATE, { x: origin.x + 1, y: origin.y + 1 })).toBe(true);
    expect(inTitleBlock(sheet(), DEFAULT_FRAME_TEMPLATE, origin)).toBe(true);
    expect(inTitleBlock(sheet(), DEFAULT_FRAME_TEMPLATE, { x: origin.x - 1, y: origin.y + 1 })).toBe(false);
  });

  // ja: 盤レイアウトシートでは、尺度の分だけ離れた座標が表題欄になる
  it("uses the drawing scale of a panel layout sheet", () => {
    const panel = sheet({ kind: "panel", scale: 5 });
    expect(inTitleBlock(panel, DEFAULT_FRAME_TEMPLATE, { x: (origin.x + 1) * 5, y: (origin.y + 1) * 5 })).toBe(true);
    expect(inTitleBlock(panel, DEFAULT_FRAME_TEMPLATE, { x: origin.x + 1, y: origin.y + 1 })).toBe(false);
  });
});
