// 折り返して並ぶ小さな要素 (線番の書式の要素) の並べ替えのドラッグ (画面33)。

import { ref } from "vue";
import { gapToIndex } from "../stores/sheetOps";
import { usePointerDrag } from "./pointerDrag";

export interface ChipBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** 折り返した並びの中で、ポインタの位置に挿入する場所 (0 = 先頭の前) を返す。 */
export function gapInRows(boxes: readonly ChipBox[], x: number, y: number): number {
  return boxes.filter((b) => b.top + b.height <= y || (b.top <= y && b.left + b.width / 2 < x)).length;
}

/** `from`番目を`to`番目へ移した新しい並び。 */
export function moved<T>(items: readonly T[], from: number, to: number): T[] {
  const out = [...items];
  out.splice(to, 0, ...out.splice(from, 1));
  return out;
}

/** `onMove`は、離した場所が元と違うときだけ、移動前と移動後の順番で呼ぶ。 */
export function useChipDrag(onMove: (from: number, to: number) => void) {
  const pointer = usePointerDrag();
  const drag = ref<{ from: number; gap: number } | null>(null);

  /** 要素の`pointerdown`で呼ぶ。要素は同じ親の下に`data-chip`を付けて並べる。 */
  function start(ev: PointerEvent, from: number) {
    const parent = (ev.currentTarget as HTMLElement).parentElement;
    pointer.start(ev, {
      swallowClick: true,
      move: (e) => {
        const chips = [...(parent?.querySelectorAll<HTMLElement>("[data-chip]") ?? [])];
        drag.value = { from, gap: gapInRows(chips.map((c) => c.getBoundingClientRect()), e.clientX, e.clientY) };
      },
      drop: () => {
        const gap = drag.value?.gap;
        drag.value = null;
        const to = gap === undefined ? null : gapToIndex(from, gap);
        if (to !== null) onMove(from, to);
      },
      cancel: () => (drag.value = null),
    });
  }

  return { drag, start };
}
