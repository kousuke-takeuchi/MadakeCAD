// ワールド座標(用紙mm)⇔スクリーン座標(px)の変換。
// screen = world * scale + origin

export interface Pt {
  x: number;
  y: number;
}

/** グリッド/ピンピッチ (mm)。 */
export const GRID_PITCH = 2.5;

export const MIN_SCALE = 0.05;
const MAX_SCALE = 200;

export class Viewport {
  /** 1mmあたりのpx数。 */
  scale = 4;
  originX = 0;
  originY = 0;
  /** 縮小の下限 (px/mm)。盤レイアウトの尺度 1:S では 1/S まで下げる。 */
  minScale = MIN_SCALE;

  toScreen(p: Pt): Pt {
    return { x: p.x * this.scale + this.originX, y: p.y * this.scale + this.originY };
  }

  toWorld(p: Pt): Pt {
    return { x: (p.x - this.originX) / this.scale, y: (p.y - this.originY) / this.scale };
  }

  /** スクリーン上のanchor点を固定したままズームする。 */
  zoomAt(anchor: Pt, factor: number): void {
    const w = this.toWorld(anchor);
    this.scale = Math.min(MAX_SCALE, Math.max(this.minScale, this.scale * factor));
    this.originX = anchor.x - w.x * this.scale;
    this.originY = anchor.y - w.y * this.scale;
  }

  /** スクリーンpx単位でパンする。 */
  pan(dxPx: number, dyPx: number): void {
    this.originX += dxPx;
    this.originY += dyPx;
  }

  /** ワールド座標をグリッドに丸める。 */
  snap(p: Pt, pitch: number = GRID_PITCH): Pt {
    return {
      x: Math.round(p.x / pitch) * pitch,
      y: Math.round(p.y / pitch) * pitch,
    };
  }

  /** 用紙(w×h mm)がキャンバス(px)に収まるようにフィットさせる。 */
  fit(paperW: number, paperH: number, canvasW: number, canvasH: number, marginPx = 40): void {
    const sx = (canvasW - marginPx * 2) / paperW;
    const sy = (canvasH - marginPx * 2) / paperH;
    this.scale = Math.min(MAX_SCALE, Math.max(this.minScale, Math.min(sx, sy)));
    this.originX = (canvasW - paperW * this.scale) / 2;
    this.originY = (canvasH - paperH * this.scale) / 2;
  }

  /**
   * ワールド座標の矩形 [min, max] を余白つきで中央に収める。
   * 部品1つが巨大にならないよう倍率は maxScale まで。大きさの無い矩形 (1点) は maxScale で中央に置く。
   */
  fitRect(min: Pt, max: Pt, canvasW: number, canvasH: number, marginPx = 40, maxScale = 12): void {
    const w = Math.abs(max.x - min.x);
    const h = Math.abs(max.y - min.y);
    const sx = w > 0 ? (canvasW - marginPx * 2) / w : Infinity;
    const sy = h > 0 ? (canvasH - marginPx * 2) / h : Infinity;
    this.scale = Math.min(MAX_SCALE, Math.max(this.minScale, Math.min(sx, sy, maxScale)));
    this.originX = canvasW / 2 - ((min.x + max.x) / 2) * this.scale;
    this.originY = canvasH / 2 - ((min.y + max.y) / 2) * this.scale;
  }

  /** 現在の表示位置の控え。 */
  getView(): { scale: number; originX: number; originY: number } {
    return { scale: this.scale, originX: this.originX, originY: this.originY };
  }

  /** getView で控えた表示位置へ戻す。 */
  setView(v: { scale: number; originX: number; originY: number }): void {
    this.scale = v.scale;
    this.originX = v.originX;
    this.originY = v.originY;
  }
}

/**
 * キャンバスの実ピクセル数。画面上の大きさ (CSS px) にディスプレイの倍率 (devicePixelRatio) を掛ける。
 * 描画側は同じ倍率を変換に入れ、座標は画面上の大きさのまま扱う。
 */
export function backingSize(
  cssW: number,
  cssH: number,
  pixelRatio: number | undefined,
): { ratio: number; width: number; height: number } {
  const ratio = pixelRatio && pixelRatio > 0 ? pixelRatio : 1;
  return { ratio, width: Math.round(cssW * ratio), height: Math.round(cssH * ratio) };
}
