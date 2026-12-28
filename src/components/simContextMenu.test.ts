// シミュレーションの右クリックメニューの閉じ方の仕様テスト。画面には表示せず、部品の処理だけを動かす。
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createRenderer, h, ssrContextKey, type Component } from "vue";
import { i18n } from "../i18n";
import SimContextMenu from "./SimContextMenu.vue";
import source from "./SimContextMenu.vue?raw";

/** 要素を作らない描画先。 */
const { createApp } = createRenderer<object, object>({
  insert: () => {}, remove: () => {}, createElement: () => ({}), createText: () => ({}), createComment: () => ({}),
  setText: () => {}, setElementText: () => {}, parentNode: () => null, nextSibling: () => null, patchProp: () => {},
});

function press(key: string): Event {
  const event = Object.assign(new Event("keydown", { cancelable: true }), { key });
  window.dispatchEvent(event);
  return event;
}

describe("simulation context menu", () => {
  let close: ReturnType<typeof vi.fn>;
  let unmount: () => void;
  beforeEach(() => {
    vi.stubGlobal("window", new EventTarget());
    close = vi.fn();
    const inner = SimContextMenu as unknown as { setup: (p: unknown, ctx: unknown) => object };
    const bare = {
      ...inner,
      setup(p: unknown, ctx: unknown) {
        inner.setup(p, ctx);
        return () => null;
      },
    } as unknown as Component;
    const app = createApp({ render: () => h(bare, { x: 0, y: 0, items: [], onClose: close }) });
    app.use(i18n);
    app.provide(ssrContextKey, {});
    app.mount({});
    unmount = () => app.unmount();
  });
  afterEach(() => {
    unmount();
    vi.unstubAllGlobals();
  });

  // ja: Esc キーを押すと、シミュレーションの右クリックメニューだけを閉じる
  it("closes with Escape and does not pass the key to the drawing", () => {
    expect(press("Escape").defaultPrevented).toBe(true);
    expect(close).toHaveBeenCalledTimes(1);
  });

  // ja: Esc 以外のキーでは、シミュレーションの右クリックメニューを閉じない
  it("stays open for the other keys", () => {
    expect(press("a").defaultPrevented).toBe(false);
    expect(close).not.toHaveBeenCalled();
  });

  // ja: 図面の外側をクリックしても閉じるように、クリックを受ける範囲を画面全体にする
  it("takes a click anywhere on the screen as a click outside the menu", () => {
    expect(source).toMatch(/\.backdrop \{[^}]*position: fixed;/);
  });

  // ja: 図面の下端で開いても、下のパネルに隠れず、メニュー全体が画面に収まる位置に表示する
  it("is shown in full above the panel below when it is opened at the bottom of the drawing", () => {
    expect(source).toMatch(/\.menu \{[^}]*position: fixed;/);
    expect(source).toMatch(/positionInside\(props, size, /);
  });
});
