// シートの並べ替えのドラッグ (画面03、37)。ツリーは上下、図面タブは左右に動かす。Escで取り消す。

import { gapAt, useSheetOpsStore, type SheetPlace } from "../stores/sheetOps";
import { usePointerDrag } from "./pointerDrag";

export function useSheetDrag(where: SheetPlace) {
  const ops = useSheetOpsStore();
  const pointer = usePointerDrag();

  /** 行の`pointerdown`で呼ぶ。行は同じ親の下に`data-sheet`を付けて並べる。 */
  function start(ev: PointerEvent, id: string) {
    const row = ev.currentTarget as HTMLElement;
    const vertical = where === "tree";
    pointer.start(ev, {
      move: (e) => {
        const rows = [...(row.parentElement?.querySelectorAll<HTMLElement>("[data-sheet]") ?? [])];
        const middles = rows.map((r) => {
          const box = r.getBoundingClientRect();
          return vertical ? box.top + box.height / 2 : box.left + box.width / 2;
        });
        ops.drag = { id, where, gap: gapAt(middles, vertical ? e.clientY : e.clientX) };
      },
      drop: () => void ops.drop(),
      cancel: () => (ops.drag = null),
    });
  }

  return { start };
}
