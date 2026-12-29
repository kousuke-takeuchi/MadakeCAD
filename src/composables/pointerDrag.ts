// 並べ替えのドラッグの共通部分。webviewのドラッグ&ドロップはファイルの投入が使うので、
// ポインタの移動で扱う。4px未満の動きはクリック、Escとウィンドウの外で離した場合は取り消し。

import { onScopeDispose } from "vue";

/** これより小さい動きはクリックとして扱う (px)。 */
const THRESHOLD = 4;

export interface DragHandlers {
  move: (ev: PointerEvent) => void;
  drop: () => void;
  cancel: () => void;
  /**
   * 離したあとの`click`を捨てる。押した要素と違う場所で離すと、`click`は共通の祖先で起こり、
   * ダイアログでは背景のクリック (閉じる) になる。
   */
  swallowClick?: boolean;
}

export function usePointerDrag() {
  let stop: (() => void) | null = null;

  function start(ev: PointerEvent, on: DragHandlers) {
    if (ev.button !== 0) return;
    stop?.();
    const from = { x: ev.clientX, y: ev.clientY };
    let dragging = false;
    // Escのあとも、ボタンを離すまでは見張る (離したときの`click`を捨てるため)
    let cancelled = false;

    const swallowClick = () => {
      if (!dragging || !on.swallowClick) return;
      const swallow = (e: Event) => e.stopPropagation();
      window.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", swallow, { capture: true }));
    };
    const move = (e: PointerEvent) => {
      // ウィンドウの外で離したときは`pointerup`が届かない
      if (e.buttons === 0) return cancel();
      if (!dragging && Math.hypot(e.clientX - from.x, e.clientY - from.y) < THRESHOLD) return;
      if (cancelled) return;
      dragging = true;
      on.move(e);
    };
    const up = () => {
      stop?.();
      if (!dragging) return;
      swallowClick();
      if (!cancelled) on.drop();
    };
    const cancel = () => {
      stop?.();
      on.cancel();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || cancelled) return;
      e.preventDefault();
      e.stopPropagation();
      cancelled = true;
      on.cancel();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", key, true);
    stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", key, true);
      stop = null;
    };
  }

  onScopeDispose(() => stop?.());
  return { start };
}
