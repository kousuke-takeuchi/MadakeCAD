// ホイール操作の判定 (マウスホイール / トラックパッド / ピンチ)
import { describe, expect, it } from "vitest";

import { WheelClassifier, type WheelInput } from "./wheel";

const ev = (over: Partial<WheelInput>): WheelInput => ({
  deltaX: 0,
  deltaY: 0,
  deltaMode: 0,
  ctrlKey: false,
  timeStamp: 1000,
  ...over,
});
const notchIn = { deltaY: -100, wheelDeltaY: 120 };

describe("deciding what a wheel event does", () => {
  // ja: マウスホイールを上に1段回すと1.15倍に拡大する
  it("one mouse wheel notch up zooms in by 1.15", () => {
    expect(new WheelClassifier().classify(ev(notchIn))).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: マウスホイールを下に1段回すと同じ割合で縮小する
  it("one mouse wheel notch down zooms out by the same ratio", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: 100, wheelDeltaY: -120 }));
    expect(a.kind).toBe("zoom");
    if (a.kind === "zoom") expect(a.factor).toBeCloseTo(1 / 1.15);
  });

  // ja: 1回の通知で3段分回すと、3段分まとめて拡大する
  it("a fast spin of three notches in one event zooms three steps", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -300, wheelDeltaY: 360 }));
    if (a.kind !== "zoom") throw new Error("not a zoom");
    expect(a.factor).toBeCloseTo(1.15 ** 3);
  });

  // ja: 非常に速く回しても、1回の拡大は2倍まで、縮小は半分までになる
  it("a single mouse wheel event never zooms more than double or half", () => {
    const c = new WheelClassifier();
    expect(c.classify(ev({ deltaY: -2000, wheelDeltaY: 2400 }))).toEqual({ kind: "zoom", factor: 2 });
    expect(c.classify(ev({ deltaY: 2000, wheelDeltaY: -2400 }))).toEqual({ kind: "zoom", factor: 0.5 });
  });

  // ja: 行単位で通知するマウスホイールは、3行を1段として拡大縮小する
  it("a line-mode wheel zooms one step per three lines", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -3, deltaMode: 1 }));
    expect(a).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: ページ単位で通知するマウスホイールは、1ページを1段として扱う
  it("a page-mode wheel zooms one step per page", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -1, deltaMode: 2 }));
    expect(a).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: トラックパッドのピンチは、指の動きの量に応じて拡大縮小する
  it("pinching on a trackpad zooms in and out in proportion to the movement", () => {
    const c = new WheelClassifier();
    const i = c.classify(ev({ deltaY: -5, ctrlKey: true }));
    const o = c.classify(ev({ deltaY: 5, ctrlKey: true }));
    if (i.kind !== "zoom" || o.kind !== "zoom") throw new Error("not a zoom");
    expect(i.factor).toBeCloseTo(Math.exp(0.05));
    expect(o.factor).toBeCloseTo(Math.exp(-0.05));
  });

  // ja: ピンチの大きな動きも、1回の拡大縮小は半分から2倍までに収まる
  it("a large pinch is limited to between half and double", () => {
    const c = new WheelClassifier();
    expect(c.classify(ev({ deltaY: -500, ctrlKey: true }))).toEqual({ kind: "zoom", factor: 2 });
    expect(c.classify(ev({ deltaY: 500, ctrlKey: true }))).toEqual({ kind: "zoom", factor: 0.5 });
  });

  // ja: Cmdキーを押しながらのホイールは拡大縮小になる
  it("wheeling with the command key zooms", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -10, ctrlKey: false, metaKey: true }));
    expect(a.kind).toBe("zoom");
  });

  // ja: 2本指スクロールは画面を指の動きに沿って移動し、拡大縮小しない
  it("a two-finger scroll pans and does not zoom", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: 4, wheelDeltaY: -12 }));
    expect(a).toEqual({ kind: "pan", dx: 0, dy: -4 });
  });

  // ja: 斜めの2本指スクロールは縦横の両方に移動する
  it("a diagonal two-finger scroll pans in both directions", () => {
    const a = new WheelClassifier().classify(ev({ deltaX: -7, deltaY: 40, wheelDeltaY: -120 }));
    expect(a).toEqual({ kind: "pan", dx: 7, dy: -40 });
  });

  // ja: トラックパッド操作の途中で120の倍数が来ても、移動のままになる
  it("a multiple of 120 inside a trackpad gesture stays a pan", () => {
    const c = new WheelClassifier();
    c.classify(ev({ deltaY: 3, wheelDeltaY: -9, timeStamp: 1000 }));
    expect(c.classify(ev({ deltaY: 40, wheelDeltaY: -120, timeStamp: 1200 })).kind).toBe("pan");
    expect(c.classify(ev({ deltaY: 40, wheelDeltaY: -120, timeStamp: 1400 })).kind).toBe("pan");
  });

  // ja: 250ミリ秒操作が無ければ、120の倍数は再びマウスホイールとして扱う
  it("after 250 ms of silence a multiple of 120 is a mouse wheel again", () => {
    const c = new WheelClassifier();
    c.classify(ev({ deltaY: 3, wheelDeltaY: -9, timeStamp: 1000 }));
    expect(c.classify(ev({ ...notchIn, timeStamp: 1250 })).kind).toBe("zoom");
  });

  // ja: ピンチ操作は、直後のマウスホイールの判定に影響しない
  it("a pinch does not turn a following mouse wheel into a pan", () => {
    const c = new WheelClassifier();
    c.classify(ev({ deltaY: -2, ctrlKey: true, timeStamp: 1000 }));
    expect(c.classify(ev({ ...notchIn, timeStamp: 1010 })).kind).toBe("zoom");
  });

  // ja: wheelDeltaYが無い環境では、大きな整数の縦移動をマウスホイールと判断する
  it("without wheelDeltaY a large whole vertical movement is a mouse wheel", () => {
    expect(new WheelClassifier().classify(ev({ deltaY: -100 }))).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: wheelDeltaYが無い環境では、小さい・小数・横を含む移動はトラックパッドと判断する
  it("without wheelDeltaY small, fractional or sideways movement is a trackpad pan", () => {
    expect(new WheelClassifier().classify(ev({ deltaY: 49 })).kind).toBe("pan");
    expect(new WheelClassifier().classify(ev({ deltaY: 80.5 })).kind).toBe("pan");
    expect(new WheelClassifier().classify(ev({ deltaX: 1, deltaY: 100 })).kind).toBe("pan");
  });

  // ja: Ctrl を押しながらマウスホイールを1段回すと、1段分だけ拡大する (一気に上限まで飛ばない)
  it("zooms by one step for one mouse wheel notch with Ctrl held", () => {
    const action = new WheelClassifier().classify({
      deltaX: 0,
      deltaY: -100,
      deltaMode: 0,
      ctrlKey: true,
      wheelDeltaY: 120,
      timeStamp: 0,
    });
    expect(action).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: macOS のマウスをゆっくり1段回したとき (細かい値で届く) も、移動ではなく1段分の拡大になる
  it("zooms by one step for a slow mouse wheel notch on macOS that arrives as a small fractional value", () => {
    const action = new WheelClassifier().classify({
      deltaX: 0,
      deltaY: -4.000244140625,
      deltaMode: 0,
      ctrlKey: false,
      wheelDeltaY: 12,
      timeStamp: 0,
    });
    expect(action).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: トラックパッドの2本指スクロール (wheelDeltaY が deltaY のちょうど -3倍) は、値が小さくても移動のまま
  it("keeps panning for a small two-finger scroll whose legacy delta is exactly minus three times the delta", () => {
    const action = new WheelClassifier().classify({
      deltaX: 0,
      deltaY: 4,
      deltaMode: 0,
      ctrlKey: false,
      wheelDeltaY: -12,
      timeStamp: 0,
    });
    expect(action).toEqual({ kind: "pan", dx: 0, dy: -4 });
  });

  // ja: Shift を押しながらのマウスホイール (macOS では横方向の移動量として届く) は、表示を横へ移動する
  it("pans sideways for a shift-wheel that arrives as a horizontal movement", () => {
    const a = new WheelClassifier().classify(ev({ deltaX: 100, deltaY: 0, wheelDeltaY: 0 }));
    expect(a).toEqual({ kind: "pan", dx: -100, dy: 0 });
  });

  // ja: Ctrl を押しながらの行単位のマウスホイールは、3行を1段として拡大縮小する
  it("zooms one step per three lines for a line-mode wheel with Ctrl held", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -3, deltaMode: 1, ctrlKey: true }));
    expect(a).toEqual({ kind: "zoom", factor: 1.15 });
  });

  // ja: ピンチ (Ctrl 付きで届く細かい移動量) は、wheelDeltaY の値に関係なく指の動きの量で拡大縮小する
  it("zooms a ctrl pinch by its movement whatever the legacy delta says", () => {
    const a = new WheelClassifier().classify(ev({ deltaY: -2.5, ctrlKey: true, wheelDeltaY: 120 }));
    if (a.kind !== "zoom") throw new Error("not a zoom");
    expect(a.factor).toBeCloseTo(Math.exp(0.025));
  });

  // ja: 移動量が数値でないイベントでは、表示を動かさない
  it("does nothing for an event whose movement is not a number", () => {
    const c = new WheelClassifier();
    expect(c.classify(ev({ deltaY: Number.NaN }))).toEqual({ kind: "pan", dx: 0, dy: 0 });
    expect(c.classify(ev({ deltaX: Number.POSITIVE_INFINITY, ctrlKey: true }))).toEqual({ kind: "pan", dx: 0, dy: 0 });
  });
});

describe("deciding what a WebKit pinch gesture does", () => {
  const start = (scale = 1, timeStamp = 0) => ({ phase: "start" as const, scale, timeStamp });
  const change = (scale: number, timeStamp = 16) => ({ phase: "change" as const, scale, timeStamp });

  // ja: 指を置いただけ (ジェスチャの開始) では拡大縮小しない
  it("does not zoom when the gesture starts", () => {
    expect(new WheelClassifier().pinch(start())).toBeNull();
  });

  // ja: 指を開くと、開いた割合だけ拡大する
  it("zooms in by how far the fingers opened", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    expect(c.pinch(change(1.2))).toBeCloseTo(1.2);
  });

  // ja: 指を閉じると、閉じた割合だけ縮小する
  it("zooms out by how far the fingers closed", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    expect(c.pinch(change(0.8))).toBeCloseTo(0.8);
  });

  // ja: 続けて届くイベントでは、前のイベントからの変化分だけ拡大する (合計が指の開き具合と同じになる)
  it("applies only the change since the previous event", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    const first = c.pinch(change(1.2, 16))!;
    const second = c.pinch(change(1.5, 32))!;
    expect(second).toBeCloseTo(1.25);
    expect(first * second).toBeCloseTo(1.5);
  });

  // ja: 1回のイベントでは、2倍・半分までしか拡大縮小しない
  it("limits one event to between half and double", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    expect(c.pinch(change(10))).toBe(2);
    c.pinch(start());
    expect(c.pinch(change(0.01))).toBe(0.5);
  });

  // ja: 指の開き具合が変わらないイベントでは何もしない
  it("does nothing when the scale did not change", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    expect(c.pinch(change(1))).toBeNull();
  });

  // ja: 新しいピンチを始めると、前のピンチの開き具合を引き継がない
  it("starts each gesture from its own scale", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    c.pinch(change(2));
    c.pinch(start(1, 1000));
    expect(c.pinch(change(1.1, 1016))).toBeCloseTo(1.1);
  });

  // ja: 同じピンチが Ctrl+ホイールでも届く環境では、ジェスチャイベントの側では拡大しない (2回拡大しない)
  it("leaves the zoom to ctrl-wheel events when the same pinch arrives both ways", () => {
    const c = new WheelClassifier();
    c.pinch(start(1, 1000));
    c.classify(ev({ deltaY: -5, ctrlKey: true, timeStamp: 1010 }));
    expect(c.pinch(change(1.05, 1016))).toBeNull();
  });

  // ja: Ctrl+ホイールの拡大から250ミリ秒たてば、ジェスチャイベントのピンチで拡大できる
  it("zooms from gesture events again 250 ms after a ctrl-wheel zoom", () => {
    const c = new WheelClassifier();
    c.classify(ev({ deltaY: -5, ctrlKey: true, timeStamp: 1000 }));
    c.pinch(start(1, 1250));
    expect(c.pinch(change(1.1, 1266))).toBeCloseTo(1.1);
  });

  // ja: 開き具合が0以下や数値でないイベントは無視する
  it("ignores a scale that is zero, negative or not a number", () => {
    const c = new WheelClassifier();
    c.pinch(start());
    expect(c.pinch(change(0))).toBeNull();
    expect(c.pinch(change(-1))).toBeNull();
    expect(c.pinch(change(Number.NaN))).toBeNull();
    // 無視したイベントは基準を変えない
    expect(c.pinch(change(1.5))).toBeCloseTo(1.5);
  });
});
