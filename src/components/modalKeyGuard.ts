// 最前面の確認ダイアログのキー入力。下の画面 (ほかのダイアログやポップオーバーを含む) へ渡さない。

export interface ModalKeyHandlers {
  isOpen: () => boolean;
  /** Escで呼ばれる。 */
  cancel: () => void;
  /** Tab / Shift+Tabで呼ばれる。ダイアログの中でフォーカスを移す。 */
  moveFocus: (backward: boolean) => void;
}

/**
 * windowの捕捉リスナーにするキー処理。
 *
 * `stopPropagation`では、同じwindowに登録されたほかの捕捉リスナー (図枠エディタや
 * ポップオーバー) が止まらない。`stopImmediatePropagation`で止まるのは**後から登録された**
 * リスナーだけなので、開いたときではなくアプリの組み立て時に1回だけ登録しておく。
 */
export function modalKeyGuard(handlers: ModalKeyHandlers) {
  return (ev: KeyboardEvent) => {
    if (!handlers.isOpen()) return;
    ev.stopImmediatePropagation();
    if (ev.key === "Escape") {
      ev.preventDefault();
      handlers.cancel();
    } else if (ev.key === "Tab") {
      ev.preventDefault();
      handlers.moveFocus(ev.shiftKey);
    } else if (ev.metaKey || ev.ctrlKey) {
      ev.preventDefault();
    }
  };
}

/** 次にフォーカスするボタンの番号 (端で反対側へ回る)。`current`が-1なら端から始める。 */
export function nextFocusIndex(current: number, count: number, backward: boolean): number {
  if (current < 0) return backward ? count - 1 : 0;
  return (current + (backward ? count - 1 : 1)) % count;
}
