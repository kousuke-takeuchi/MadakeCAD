// ホイールイベントの判定。マウスホイールとピンチは拡大縮小、トラックパッドの2本指スクロールは移動。

export interface WheelInput {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  ctrlKey: boolean;
  metaKey?: boolean;
  wheelDeltaY?: number;
  timeStamp: number;
}

export type WheelAction = { kind: "zoom"; factor: number } | { kind: "pan"; dx: number; dy: number };

/** トラックパッド操作が続いているとみなす間隔 (ms)。 */
const TRACKPAD_STICKY_MS = 250;

const clampFactor = (f: number): number => Math.min(2, Math.max(0.5, f));

function looksLikeMouseWheel(ev: WheelInput): boolean {
  if (ev.deltaMode !== 0) return true;
  if (ev.deltaX !== 0) return false;
  if (ev.wheelDeltaY !== undefined) {
    if (ev.wheelDeltaY === 0) return false;
    if (ev.wheelDeltaY % 120 === 0) return true;
    // macOS のマウスはゆっくり回すと120の倍数にならない (deltaY 4.0002..., wheelDeltaY 12 など)。
    // トラックパッドは wheelDeltaY がちょうど deltaY の -3倍なので、そこで見分ける
    return ev.wheelDeltaY !== -3 * ev.deltaY;
  }
  return Math.abs(ev.deltaY) >= 50 && Number.isInteger(ev.deltaY);
}

/** ホイールの段数。上 (拡大) が正。 */
function wheelSteps(ev: WheelInput): number {
  if (ev.wheelDeltaY) {
    if (ev.wheelDeltaY % 120 === 0) return ev.wheelDeltaY / 120;
    // 120に満たない細かい値でも1回は1段として扱う (速く回したときは3段まで)
    return Math.sign(ev.wheelDeltaY) * Math.min(3, Math.max(1, Math.abs(ev.wheelDeltaY) / 120));
  }
  if (ev.deltaMode === 1) return -ev.deltaY / 3;
  if (ev.deltaMode === 2) return -ev.deltaY;
  return -ev.deltaY / 100;
}

export class WheelClassifier {
  /** 直近にトラックパッドと判定したイベントの時刻。 */
  private lastTrackpadAt = -Infinity;

  classify(ev: WheelInput): WheelAction {
    // ピンチは ctrl + wheel として届く
    if (ev.ctrlKey || ev.metaKey) {
      // Ctrl を押しながらのマウスホイールは1段ずつ (ピンチの式だと1段で上限まで飛ぶ)
      // ピンチは小さな端数で届くので、行単位か、大きな整数の値だけをマウスとみなす
      const notch = ev.deltaMode !== 0 || (ev.deltaX === 0 && Number.isInteger(ev.deltaY) && Math.abs(ev.deltaY) >= 50);
      if (notch) return { kind: "zoom", factor: clampFactor(1.15 ** wheelSteps(ev)) };
      return { kind: "zoom", factor: clampFactor(Math.exp(-ev.deltaY * 0.01)) };
    }
    // トラックパッドも途中で120の倍数を出すことがあるので、直前の判定を引き継ぐ
    const sticky = ev.timeStamp - this.lastTrackpadAt < TRACKPAD_STICKY_MS;
    if (!sticky && looksLikeMouseWheel(ev)) {
      return { kind: "zoom", factor: clampFactor(1.15 ** wheelSteps(ev)) };
    }
    this.lastTrackpadAt = ev.timeStamp;
    // 0 - x とするのは -0 を作らないため
    return { kind: "pan", dx: 0 - ev.deltaX, dy: 0 - ev.deltaY };
  }
}
