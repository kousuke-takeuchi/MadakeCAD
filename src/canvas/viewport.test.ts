import { describe, it, expect } from "vitest";
import { backingSize, Viewport } from "./viewport";

describe("Viewport", () => {
  // ja: ワールド⇔スクリーン変換は往復可能で、ズームはアンカー点を固定する
  it("world<->screen conversion round-trips and zoom keeps the anchor fixed", () => {
    const vp = new Viewport();
    vp.scale = 4;
    vp.originX = 10;
    vp.originY = 20; // 1mm = 4px
    const s = vp.toScreen({ x: 100, y: 50 });
    const w = vp.toWorld(s);
    expect(w.x).toBeCloseTo(100);
    expect(w.y).toBeCloseTo(50);
    const anchor = { x: 300, y: 200 };
    const before = vp.toWorld(anchor);
    vp.zoomAt(anchor, 1.25);
    expect(vp.scale).toBeCloseTo(5);
    const after = vp.toWorld(anchor);
    expect(after.x).toBeCloseTo(before.x);
    expect(after.y).toBeCloseTo(before.y);
  });

  // ja: パンはスクリーンpx単位でビューを動かす
  it("panning moves the view in screen pixels", () => {
    const vp = new Viewport();
    vp.scale = 2;
    const before = vp.toScreen({ x: 0, y: 0 });
    vp.pan(30, -10);
    const after = vp.toScreen({ x: 0, y: 0 });
    expect(after.x - before.x).toBeCloseTo(30);
    expect(after.y - before.y).toBeCloseTo(-10);
  });

  // ja: スナップは既定で2.5mmグリッドへ丸める
  it("snapping rounds to the 2.5 mm grid by default", () => {
    const vp = new Viewport();
    expect(vp.snap({ x: 101.2, y: 48.9 })).toEqual({ x: 100, y: 50 });
    expect(vp.snap({ x: 3.7, y: -1.3 }, 5)).toEqual({ x: 5, y: -0 });
  });

  // ja: ズーム倍率は妥当な範囲に制限される
  it("zoom is clamped to sane bounds", () => {
    const vp = new Viewport();
    vp.zoomAt({ x: 0, y: 0 }, 1e9);
    expect(vp.scale).toBeLessThanOrEqual(200);
    vp.zoomAt({ x: 0, y: 0 }, 1e-12);
    expect(vp.scale).toBeGreaterThanOrEqual(0.05);
  });

  // ja: 範囲を指定して合わせると、余白を残して中央に収まる
  it("fitting a rectangle centres it in the canvas and leaves the margin", () => {
    const vp = new Viewport();
    vp.fitRect({ x: 100, y: 50 }, { x: 300, y: 100 }, 880, 480, 40);
    expect(vp.scale).toBeCloseTo(4);
    const c = vp.toScreen({ x: 200, y: 75 });
    expect(c.x).toBeCloseTo(440);
    expect(c.y).toBeCloseTo(240);
    expect(vp.toScreen({ x: 100, y: 50 }).x).toBeCloseTo(40);
  });

  // ja: 部品1つのような小さい範囲は、上限の倍率より大きく拡大しない
  it("fitting a small rectangle does not enlarge beyond the maximum scale", () => {
    const vp = new Viewport();
    vp.fitRect({ x: 10, y: 10 }, { x: 12, y: 11 }, 800, 600);
    expect(vp.scale).toBe(12);
    expect(vp.toScreen({ x: 11, y: 10.5 })).toEqual({ x: 400, y: 300 });
  });

  // ja: 大きさの無い範囲(1点)は、上限の倍率でその点を中央に表示する
  it("fitting a single point centres it at the maximum scale", () => {
    const vp = new Viewport();
    vp.fitRect({ x: 50, y: 20 }, { x: 50, y: 20 }, 800, 600, 40, 8);
    expect(vp.scale).toBe(8);
    expect(vp.toScreen({ x: 50, y: 20 })).toEqual({ x: 400, y: 300 });
  });

  // ja: 幅の無い範囲(縦線)は、高さに合わせて倍率を決める
  it("fitting a vertical line chooses the scale from its height", () => {
    const vp = new Viewport();
    vp.fitRect({ x: 50, y: 0 }, { x: 50, y: 260 }, 800, 600, 40);
    expect(vp.scale).toBeCloseTo(2);
  });

  // ja: キャンバスが余白より小さくても、倍率は下限を下回らない
  it("fitting into a canvas smaller than the margins keeps the minimum scale", () => {
    const vp = new Viewport();
    vp.fitRect({ x: 0, y: 0 }, { x: 0, y: 0 }, 80, 80, 40);
    expect(vp.scale).toBe(12);
    vp.fitRect({ x: 0, y: 0 }, { x: 100, y: 100 }, 50, 50, 40);
    expect(vp.scale).toBe(0.05);
  });

  // ja: 保存した表示位置は、ビューを動かした後でも元に戻せる
  it("a saved view can be restored after the view has moved", () => {
    const vp = new Viewport();
    vp.scale = 3;
    vp.originX = 7;
    vp.originY = 9;
    const saved = vp.getView();
    vp.zoomAt({ x: 100, y: 100 }, 2);
    vp.pan(5, 5);
    expect(saved).toEqual({ scale: 3, originX: 7, originY: 9 });
    vp.setView(saved);
    expect(vp.getView()).toEqual({ scale: 3, originX: 7, originY: 9 });
  });
});

describe("the pixel size of the drawing canvas", () => {
  // ja: 高解像度ディスプレイ (倍率2) では、キャンバスの実ピクセル数を画面上の大きさの2倍にする (図面がぼやけない)
  it("doubles the pixel size on a display with a pixel ratio of 2, so the drawing stays sharp", () => {
    expect(backingSize(800, 600, 2)).toEqual({ ratio: 2, width: 1600, height: 1200 });
  });

  // ja: 普通のディスプレイ (倍率1) では、実ピクセル数は画面上の大きさと同じ
  it("keeps the pixel size equal to the on-screen size on an ordinary display", () => {
    expect(backingSize(800, 600, 1)).toEqual({ ratio: 1, width: 800, height: 600 });
  });

  // ja: 倍率が半端な値 (1.5) のときは、実ピクセル数を整数に丸める
  it("rounds the pixel size to whole pixels for a fractional pixel ratio", () => {
    expect(backingSize(333, 201, 1.5)).toEqual({ ratio: 1.5, width: 500, height: 302 });
  });

  // ja: 倍率が取れない (0や未定義) ときは倍率1として扱う
  it("treats a missing or zero pixel ratio as 1", () => {
    expect(backingSize(800, 600, 0)).toEqual({ ratio: 1, width: 800, height: 600 });
    expect(backingSize(800, 600, undefined)).toEqual({ ratio: 1, width: 800, height: 600 });
  });
});
