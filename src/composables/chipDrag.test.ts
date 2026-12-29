// 線番の書式の要素の並べ替えの仕様。
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { effectScope, type EffectScope } from "vue";
import { gapInRows, moved, useChipDrag } from "./chipDrag";

/** 幅40の要素が、1行目に2つ、2行目に1つ並ぶ。 */
const boxes = [
  { left: 0, top: 0, width: 40, height: 20 },
  { left: 50, top: 0, width: 40, height: 20 },
  { left: 0, top: 24, width: 40, height: 20 },
];

describe("where a dragged element goes in wrapped rows", () => {
  // ja: 同じ行では、要素の中央を越えると、その要素の後ろに入る
  it("goes behind an element once the pointer passes its middle", () => {
    expect(gapInRows(boxes, 15, 10)).toBe(0);
    expect(gapInRows(boxes, 30, 10)).toBe(1);
  });

  // ja: 2行目の先頭にポインタを置くと、1行目のすべての要素の後ろに入る
  it("goes behind the whole first row at the start of the second row", () => {
    expect(gapInRows(boxes, 5, 30)).toBe(2);
  });

  // ja: すべての行より下では、最後に入る
  it("goes to the end below all rows", () => {
    expect(gapInRows(boxes, 0, 100)).toBe(3);
  });

  // ja: 要素を移しても、ほかの要素の順は変わらない
  it("keeps the order of the other elements", () => {
    expect(moved(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moved(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
  });
});

describe("dragging an element", () => {
  let scope: EffectScope;
  let chips: ReturnType<typeof useChipDrag>;
  const onMove = vi.fn();
  const parent = { querySelectorAll: () => boxes.map((b) => ({ getBoundingClientRect: () => b })) };
  const press = (from: number) =>
    chips.start({ button: 0, currentTarget: { parentElement: parent }, clientX: 60, clientY: 10 } as never, from);
  const send = (type: string, props: object = {}) =>
    window.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { buttons: 1, ...props }));
  /** `click`がウィンドウの通常の処理まで届くか。 */
  const clickArrives = () => {
    const click = new Event("click");
    const stopped = vi.spyOn(click, "stopPropagation");
    window.dispatchEvent(click);
    return stopped.mock.calls.length === 0;
  };

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("window", new EventTarget());
    onMove.mockClear();
    scope = effectScope();
    scope.run(() => (chips = useChipDrag(onMove)));
  });
  afterEach(() => {
    scope.stop();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  // ja: 要素をドラッグして離すと、示した位置へ移動する
  it("moves the element to the marked position when released", () => {
    press(1);
    send("pointermove", { clientX: 5, clientY: 10 });
    expect(chips.drag.value).toEqual({ from: 1, gap: 0 });
    send("pointerup");
    expect(onMove).toHaveBeenCalledWith(1, 0);
    expect(chips.drag.value).toBeNull();
  });

  // ja: 元の位置で離すと、書式は変わらない
  it("changes nothing when released where it was", () => {
    press(1);
    send("pointermove", { clientX: 72, clientY: 10 });
    send("pointerup");
    expect(onMove).not.toHaveBeenCalled();
  });

  // ja: ドラッグ中にEscを押すと、移動を取り消す
  it("moves nothing after Esc", () => {
    press(1);
    send("pointermove", { clientX: 5, clientY: 10 });
    send("keydown", { key: "Escape" });
    send("pointerup");
    expect(chips.drag.value).toBeNull();
    expect(onMove).not.toHaveBeenCalled();
  });

  // ja: ドラッグ中のEscはドラッグだけを取り消し、ダイアログを閉じる操作としては扱わない
  it("uses Esc only to cancel the drag, so the dialog stays open", () => {
    const closeDialog = vi.fn();
    press(1);
    window.addEventListener("keydown", (e) => !e.cancelBubble && closeDialog());
    send("pointermove", { clientX: 5, clientY: 10 });
    send("keydown", { key: "Escape" });
    expect(closeDialog).not.toHaveBeenCalled();
    send("pointerup");
    expect(clickArrives()).toBe(false);
  });

  // ja: Escで取り消したあとウィンドウの外でボタンを離しても、次のクリックは通常どおり使える
  it("does not swallow a later click when the button was released outside the window after Esc", () => {
    press(1);
    send("pointermove", { clientX: 5, clientY: 10 });
    send("keydown", { key: "Escape" });
    send("pointermove", { clientX: 5, clientY: 10, buttons: 0 });
    send("pointerup");
    expect(clickArrives()).toBe(true);
  });

  // ja: ダイアログの外でドラッグを離しても、背景のクリックとして扱わず、ダイアログは閉じない
  it("does not count the release as a click, so the dialog stays open", () => {
    press(1);
    send("pointermove", { clientX: 5, clientY: 10 });
    send("pointerup");
    expect(clickArrives()).toBe(false);
    vi.runAllTimers();
    expect(clickArrives()).toBe(true);
  });

  // ja: ドラッグせずにクリックしたときは、通常のクリックとして扱う
  it("keeps an ordinary click when the element was not dragged", () => {
    press(1);
    send("pointerup");
    expect(clickArrives()).toBe(true);
  });
});
