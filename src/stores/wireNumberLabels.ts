// 表示中のシートの線番のまとまり。どの配線が1つのまとまりかはバックエンドが決める
// (画面側で接続を調べない)。図面が変わるたびに、必要なときだけ問い合わせる。

import { defineStore } from "pinia";
import { ref, watch } from "vue";

import { needsWireNumberGroups } from "../canvas/wireNumbers";
import { ipc, type WireNumberGroup } from "../ipc";
import { useDocumentStore } from "./document";

export const useWireNumberLabelsStore = defineStore("wireNumberLabels", () => {
  const document = useDocumentStore();
  const groups = ref<WireNumberGroup[]>([]);
  let sheetId: string | null = null;
  // 問い合わせは同時に1件だけ。待っている間の編集は、答えのあとの1回にまとめる
  let asking = false;
  let changed = false;

  /** 問い合わせの要るシート。要らなければnull。 */
  function wanted(): string | null {
    const sheet = document.activeSheet;
    const project = document.project;
    // 番号の無い配線が、別のシートの番号か電源・接地の名前を借りることがある図面
    const named = Object.values(sheet?.entities ?? {}).some((e) => e.kind === "net_label" || e.kind === "symbol");
    const mayBorrow = ((project?.sheets.length ?? 0) > 1 || named) && Object.keys(project?.wire_numbers ?? {}).length > 0;
    // 接続ごとの番号は配線に書かれないので、番号があれば問い合わせる
    const perConnection = project?.wire_numbering?.scope === "connection" && Object.keys(project.wire_numbers ?? {}).length > 0;
    return sheet && (perConnection || needsWireNumberGroups(sheet, mayBorrow)) ? sheet.id : null;
  }

  async function refresh() {
    const active = document.activeSheet?.id ?? null;
    // 別のシートの答えは使わない。同じシートの前の答えは、次の答えが届くまで使う
    if (active !== sheetId || !wanted()) groups.value = [];
    sheetId = active;
    changed = true;
    if (asking) return;
    asking = true;
    while (changed) {
      changed = false;
      const id = wanted();
      if (!id) break;
      let answer: WireNumberGroup[] = [];
      try {
        answer = await ipc.getWireNumberLabels(id);
      } catch {
        // 問い合わせできないときは、同じ文字の配線を束ねて描く
      }
      // 待っている間に編集があっても、同じシートなら使う (まとまりと合わない配線は文字で束ねる)
      if (wanted() === id) groups.value = answer;
    }
    asking = false;
  }

  watch(
    () => [document.revision, document.activeSheetId],
    () => void refresh(),
    { immediate: true },
  );

  return { groups };
});
