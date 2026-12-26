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
  let asked = 0;

  async function refresh() {
    const sheet = document.activeSheet;
    const mine = ++asked;
    // 別のシートの答えは使わない。同じシートの前の答えは、次の答えが届くまで使う
    if (sheet?.id !== sheetId) groups.value = [];
    sheetId = sheet?.id ?? null;
    if (!sheet || !needsWireNumberGroups(sheet)) {
      groups.value = [];
      return;
    }
    try {
      const answer = await ipc.getWireNumberLabels(sheet.id);
      if (mine === asked) groups.value = answer;
    } catch {
      // 問い合わせできないときは、同じ文字の配線を束ねて描く
      if (mine === asked) groups.value = [];
    }
  }

  watch(
    () => [document.revision, document.activeSheetId],
    () => void refresh(),
    { immediate: true },
  );

  return { groups };
});
