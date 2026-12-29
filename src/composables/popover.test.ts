// ポップアップの開閉と位置の仕様。
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { effectScope, nextTick, ref, type EffectScope } from "vue";
import { resetModals, useModal } from "../components/modalRegistry";
import { anchoredPosition, positionInside, usePopover, vKeepInside, type PopoverOptions } from "./popover";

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

describe("position of a menu opened at the pointer", () => {
  const menu = { width: 200, height: 70 };
  const screen = { width: 1200, height: 800 };

  // ja: 右クリックのメニューは、画面に収まる場所ではポインタの位置に表示する
  it("opens at the pointer when it fits", () => {
    expect(positionInside({ x: 100, y: 90 }, menu, screen)).toEqual({ x: 100, y: 90 });
  });

  // ja: 画面の右端や下端の近くでは、メニュー全体が画面に収まる位置へ寄せる
  it("moves inside near the right and bottom edges", () => {
    expect(positionInside({ x: 1190, y: 790 }, menu, screen)).toEqual({ x: 996, y: 726 });
  });

  // ja: メニューより小さい画面では、画面の左上にそろえる
  it("stays at the top left when the screen is smaller than the menu", () => {
    expect(positionInside({ x: 50, y: 50 }, menu, { width: 150, height: 60 })).toEqual({ x: 4, y: 4 });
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
    resetModals();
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

  const pressEsc = () => window.dispatchEvent(Object.assign(new Event("keydown"), { key: "Escape" }));

  // ja: ポップアップの上にメニューを開いているときのEscキーはメニューに渡し、メニューを閉じた次のEscキーでポップアップを閉じる
  it("leaves Esc to a menu opened on top and closes on the next one", async () => {
    const popover = await opened();
    const menu = ref(true);
    scope.run(() => useModal(() => menu.value, () => (menu.value = false)));
    const reached = vi.fn();
    window.addEventListener("keydown", reached);
    pressEsc();
    expect(popover.open.value).toBe(true);
    expect(reached).toHaveBeenCalledOnce();
    menu.value = false;
    pressEsc();
    expect(popover.open.value).toBe(false);
  });

  // ja: ダイアログの中で開いたポップアップは、Escキーでポップアップだけを閉じる
  it("closes only the popup when it was opened inside a dialog", async () => {
    const closeDialog = vi.fn();
    scope.run(() => useModal(() => true, closeDialog));
    const popover = await opened();
    pressEsc();
    expect(popover.open.value).toBe(false);
    expect(closeDialog).not.toHaveBeenCalled();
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

describe("keeping an open popup inside the window", () => {
  /** 本来の位置と大きさを決めた要素。ずらした量は `style.translate` に入る。 */
  function popupAt(rect: { left: number; top: number; width: number; height: number }) {
    return { style: { translate: "" }, getBoundingClientRect: () => rect } as unknown as HTMLElement;
  }
  const mounted = vKeepInside.mounted as unknown as (el: HTMLElement) => void;
  const unmounted = vKeepInside.unmounted as unknown as (el: HTMLElement) => void;
  let resized: () => void;
  const disconnect = vi.fn();

  beforeEach(() => {
    disconnect.mockClear();
    vi.stubGlobal("window", { innerWidth: 1000, innerHeight: 600, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: () => void) {
          resized = callback;
        }
        observe() {}
        disconnect = disconnect;
      },
    );
  });
  afterEach(() => vi.unstubAllGlobals());

  // ja: 画面の右端と下端からはみ出すポップアップは、全体が見える位置まで左上へずらす
  it("moves a popup that leaves the right and bottom edges back into the window", () => {
    const el = popupAt({ left: 800, top: 400, width: 420, height: 300 });
    mounted(el);
    expect(el.style.translate).toBe("-224px -104px");
  });

  // ja: 画面に収まっているポップアップは、ボタンの下の位置から動かさない
  it("leaves a popup that already fits where it opened", () => {
    const el = popupAt({ left: 100, top: 100, width: 248, height: 200 });
    mounted(el);
    expect(el.style.translate).toBe("0px 0px");
  });

  // ja: 開いたまま行が増えて高くなったポップアップも、下のボタンが見える位置へずらす
  it("moves again when the popup grows while it is open", () => {
    const rect = { left: 100, top: 350, width: 248, height: 200 };
    const el = popupAt(rect);
    mounted(el);
    expect(el.style.translate).toBe("0px 0px");
    rect.height = 300;
    resized();
    expect(el.style.translate).toBe("0px -54px");
  });

  // ja: ポップアップを閉じると、大きさの監視を終える
  it("stops watching the size when the popup closes", () => {
    const el = popupAt({ left: 0, top: 0, width: 10, height: 10 });
    mounted(el);
    unmounted(el);
    expect(disconnect).toHaveBeenCalledOnce();
    expect(window.removeEventListener).toHaveBeenCalledWith("resize", expect.any(Function));
  });
});
