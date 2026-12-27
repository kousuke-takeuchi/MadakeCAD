// 図面に書く配線の長さ。接続に長さを記録すると、配線注記と凡例は電線リストと同じ長さを書く。
// どの配線にどの長さを書くかはバックエンドが決め、画面側では接続を調べない。

import { defineStore } from "pinia";
import { computed, shallowRef, watch } from "vue";

import { ipc, type PrintedLength, type Sheet } from "../ipc";
import { useDocumentStore } from "./document";

/** 図面に書く長さに替えたシート。替える配線がなければ元のシートのまま。 */
export function withPrintedLengths(sheet: Sheet, lengths: PrintedLength[]): Sheet {
  const changed: Sheet["entities"] = {};
  for (const l of lengths) {
    const wire = sheet.entities[l.wire_id];
    if (l.sheet_id === sheet.id && wire?.kind === "wire") changed[wire.id] = { ...wire, length_m: l.length_m };
  }
  return Object.keys(changed).length ? { ...sheet, entities: { ...sheet.entities, ...changed } } : sheet;
}

export const usePrintedLengthsStore = defineStore("printedLengths", () => {
  const document = useDocumentStore();
  const lengths = shallowRef<PrintedLength[]>([]);
  // 問い合わせは同時に1件だけ。待っている間の編集は、答えのあとの1回にまとめる
  let asking = false;
  let changed = false;

  /** 接続に長さを記録した図面だけ問い合わせる。 */
  const wanted = () => (document.project?.connection_data ?? []).some((e) => e.data.length_m != null);

  async function refresh() {
    if (!wanted() && lengths.value.length) lengths.value = [];
    changed = true;
    if (asking) return;
    asking = true;
    while (changed) {
      changed = false;
      if (!wanted()) break;
      let answer: PrintedLength[] = [];
      try {
        answer = (await ipc.getConnections()).printed_lengths ?? [];
      } catch {
        // 問い合わせできないときは、配線に入力した長さを書く
      }
      if (wanted()) lengths.value = answer;
    }
    asking = false;
  }

  watch(() => document.revision, () => void refresh(), { immediate: true });

  /** 表示中のシートを、図面に書く長さにしたもの。 */
  const sheet = computed(() => {
    const active = document.activeSheet;
    return active && lengths.value.length ? withPrintedLengths(active, lengths.value) : active;
  });

  return { lengths, sheet };
});
