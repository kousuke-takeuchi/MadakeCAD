// 確認ダイアログの表示中のキー入力の仕様テスト。
import { describe, expect, it, vi } from "vitest";
import { modalKeyGuard, nextFocusIndex } from "./modalKeyGuard";

/** ダイアログのキー処理を先に、下の画面のキー処理を後に登録したwindow役を作る。 */
function setup(open: boolean) {
  const target = new EventTarget();
  const handlers = { isOpen: () => open, cancel: vi.fn(), moveFocus: vi.fn() };
  const behind = vi.fn();
  target.addEventListener("keydown", modalKeyGuard(handlers) as (ev: Event) => void, true);
  target.addEventListener("keydown", behind, true);
  const press = (key: string, modifiers: Partial<KeyboardEvent> = {}) => {
    const ev = Object.assign(new Event("keydown", { cancelable: true }), { key, ...modifiers });
    target.dispatchEvent(ev);
    return ev;
  };
  return { ...handlers, behind, press };
}

describe("keys while the unsaved changes dialog is open", () => {
  // ja: 確認の表示中は、Delete、元に戻す、Escのどれも、後ろのダイアログには届かない
  it("keeps Delete, Undo and Escape away from the dialogs behind it", () => {
    const { behind, press } = setup(true);
    press("Delete");
    press("z", { metaKey: true });
    press("Escape");
    expect(behind).not.toHaveBeenCalled();
  });

  // ja: 確認を表示していないときは、キー入力をそのまま下の画面へ渡す
  it("leaves every key alone while the dialog is closed", () => {
    const { behind, cancel, press } = setup(false);
    expect(press("Escape").defaultPrevented).toBe(false);
    expect(behind).toHaveBeenCalledTimes(1);
    expect(cancel).not.toHaveBeenCalled();
  });

  // ja: Escを押すと、キャンセルになる
  it("cancels with Escape", () => {
    const { cancel, press } = setup(true);
    press("Escape");
    expect(cancel).toHaveBeenCalledTimes(1);
  });

  // ja: Tabは次のボタン、Shift+Tabは前のボタンへ、ダイアログの中だけでフォーカスを移す
  it("moves the focus inside the dialog with Tab and Shift+Tab", () => {
    const { moveFocus, press } = setup(true);
    expect(press("Tab", { shiftKey: false }).defaultPrevented).toBe(true);
    press("Tab", { shiftKey: true });
    expect(moveFocus.mock.calls).toEqual([[false], [true]]);
  });

  // ja: EnterとSpaceは、選んでいるボタンを押す動作のまま使える
  it("lets Enter and Space press the focused button", () => {
    const { press } = setup(true);
    expect(press("Enter").defaultPrevented).toBe(false);
    expect(press(" ").defaultPrevented).toBe(false);
  });

  // ja: フォーカスは、最後のボタンの次に最初のボタンへ、最初のボタンの前に最後のボタンへ移る
  it("wraps the focus around at both ends", () => {
    expect(nextFocusIndex(3, 4, false)).toBe(0);
    expect(nextFocusIndex(0, 4, true)).toBe(3);
    expect(nextFocusIndex(1, 4, false)).toBe(2);
  });

  // ja: ダイアログのボタン以外にフォーカスがあるときは、Tabで最初のボタンへ移る
  it("starts from the first button when the focus is outside the buttons", () => {
    expect(nextFocusIndex(-1, 4, false)).toBe(0);
  });
});
