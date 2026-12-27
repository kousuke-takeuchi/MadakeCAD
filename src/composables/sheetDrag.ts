// シートの並べ替えのドラッグ (画面03、37)。ツリーは上下、図面タブは左右に動かす。Escで取り消す。
// webviewのドラッグ&ドロップはファイルの投入が使うので、ポインタの移動で扱う。

import { onScopeDispose } from "vue";
import { gapAt, useSheetOpsStore, type SheetPlace } from "../stores/sheetOps";

/** これより小さい動きはクリックとして扱う (px)。 */
const THRESHOLD = 4;

export function useSheetDrag(where: SheetPlace) {
  const ops = useSheetOpsStore();
  let stop: (() => void) | null = null;

  /** 行の`pointerdown`で呼ぶ。行は同じ親の下に`data-sheet`を付けて並べる。 */
  function start(ev: PointerEvent, id: string) {
    if (ev.button !== 0) return;
    stop?.();
    const row = ev.currentTarget as HTMLElement;
    const from = { x: ev.clientX, y: ev.clientY };
    const vertical = where === "tree";

    const move = (e: PointerEvent) => {
      // ウィンドウの外で離したときは`pointerup`が届かない
      if (e.buttons === 0) return cancel();
      if (!ops.drag && Math.hypot(e.clientX - from.x, e.clientY - from.y) < THRESHOLD) return;
      const rows = [...(row.parentElement?.querySelectorAll<HTMLElement>("[data-sheet]") ?? [])];
      const middles = rows.map((r) => {
        const box = r.getBoundingClientRect();
        return vertical ? box.top + box.height / 2 : box.left + box.width / 2;
      });
      ops.drag = { id, where, gap: gapAt(middles, vertical ? e.clientY : e.clientX) };
    };
    const up = () => {
      stop?.();
      void ops.drop();
    };
    const cancel = () => {
      stop?.();
      ops.drag = null;
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      cancel();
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
