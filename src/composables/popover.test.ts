// ポップアップの開閉と位置の仕様。
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { effectScope, nextTick, type EffectScope } from "vue";
import { anchoredPosition, usePopover, type PopoverOptions } from "./popover";

describe("position of a popup fixed to the screen", () => {
  // ja: ポップアップは、押したボタンの左下にそろえて表示する
  it("opens at the bottom left of the button", () => {
    expect(anchoredPosition({ left: 100, bottom: 90 }, 190, 1200)).toEqual({ left: 100, top: 90 });
  });

  // ja: ボタンが画面の右端に近いときは、ポップアップが画面からはみ出さない位置まで左へ寄せる
  it("moves left so that it does not leave the right edge of the screen", () => {
    expect(anchoredPosition({ left: 1100, bottom: 90 }, 190, 1200)).toEqual({ left: 1006, top: 90 });
  });

  // ja: ボタンの左側が画面の外に隠れているときは、ポップアップを画面の左端に表示する
  it("stays inside the left edge when the button is partly scrolled out", () => {
    expect(anchoredPosition({ left: -30, bottom: 90 }, 190, 1200)).toEqual({ left: 4, top: 90 });
  });
});

describe("closing a popup", () => {
  let scope: EffectScope;
  beforeEach(() => {
    vi.stubGlobal("window", new EventTarget());
    scope = effectScope();
  });
  afterEach(() => {
    scope.stop();
    vi.unstubAllGlobals();
  });

  async function opened(options?: PopoverOptions) {
    const popover = scope.run(() => usePopover(options))!;
    popover.toggle();
    await nextTick();
    return popover;
  }

  // ja: Escキーを押すと、ポップアップを閉じる
  it("closes on Esc", async () => {
    const popover = await opened();
    window.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));
    expect(popover.open.value).toBe(false);
  });

  // ja: 画面の座標に固定したポップアップは、ウィンドウの大きさを変えると閉じる
  it("closes a popup fixed to the screen when the window is resized", async () => {
    const popover = await opened({ closeOnResize: true });
    window.dispatchEvent(new Event("resize"));
    expect(popover.open.value).toBe(false);
  });

  // ja: ボタンに付いて動くポップアップは、ウィンドウの大きさを変えても開いたままにする
  it("keeps a popup that moves with its button open when the window is resized", async () => {
    const popover = await opened();
    window.dispatchEvent(new Event("resize"));
    expect(popover.open.value).toBe(true);
  });
});
