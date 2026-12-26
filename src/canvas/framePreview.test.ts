// 図枠テンプレートのプレビューの仕様テスト。
import { describe, expect, it } from "vitest";
import type { Sheet } from "../ipc";
import { drawFramePreview } from "./framePreview";
import { bindContextForSheet, DEFAULT_FRAME_TEMPLATE } from "./frameTemplate";

function panel(scale: number): Sheet {
  return {
    id: "s1",
    name: "Panel1",
    kind: "panel",
    size: "A3",
    orientation: "Landscape",
    scale,
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: {},
  };
}

/** 描いた矩形と文字を記録する。 */
function draw(sheet: Sheet, width = 560, height = 340) {
  const rects: number[][] = [];
  const texts: string[] = [];
  const target: Record<string, unknown> = {
    canvas: { width, height },
    strokeRect: (...r: number[]) => rects.push(r),
    fillText: (text: string) => texts.push(text),
    measureText: () => ({ width: 0 }),
  };
  const ctx = new Proxy(target, { get: (t, key) => (key in t ? t[key as string] : () => {}) });
  drawFramePreview(
    ctx as unknown as CanvasRenderingContext2D,
    { template: DEFAULT_FRAME_TEMPLATE, sheet, bind: bindContextForSheet(sheet), width, height },
    "monospace",
  );
  return { rects, texts };
}

describe("frame template preview", () => {
  // ja: 尺度1:5の盤レイアウトシートでも、図枠全体が1:1と同じ大きさでプレビューに収まる
  it("fits the whole frame of a 1:5 panel sheet, the same size as at 1:1", () => {
    const scaled = draw(panel(5));
    expect(scaled.rects).toEqual(draw(panel(1)).rects);
    for (const [x, y, w, h] of scaled.rects) {
      expect(x + w).toBeLessThanOrEqual(560);
      expect(y + h).toBeLessThanOrEqual(340);
    }
  });

  // ja: 表題欄には、シートの尺度を表示する
  it("shows the scale of the sheet in the title block", () => {
    // 小さい文字は描かないので、読める大きさのプレビューで確認する
    expect(draw(panel(5), 2100, 1485).texts.join(" ")).toContain("1:5");
  });
});
