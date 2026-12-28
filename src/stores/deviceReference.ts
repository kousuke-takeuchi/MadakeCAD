// 参照記号の操作 (画面32): 振り直しダイアログの開閉と、プロパティの参照記号の欄への移動。
import { defineStore } from "pinia";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";

export const useDeviceReferenceStore = defineStore("deviceReference", {
  state: () => ({
    renumberOpen: false,
    /** ダイアログを開いたときに選んでいた部品 (「選択した部品」の対象)。 */
    selection: [] as string[],
    sheetId: null as string | null,
    /** 増えるたびにプロパティの参照記号の欄へ移る。 */
    focusRequest: 0,
  }),
  actions: {
    openRenumber() {
      const document = useDocumentStore();
      const sheet = document.activeSheet;
      this.sheetId = sheet?.id ?? null;
      this.selection = [...document.selection].filter((id) => sheet?.entities[id]?.kind === "symbol");
      this.renumberOpen = true;
    },
    closeRenumber() {
      this.renumberOpen = false;
    },
    focusReference() {
      // パネルを非表示にしていると、移る先の欄が見えない
      useUiStore().propertiesOpen = true;
      this.focusRequest += 1;
    },
  },
});
