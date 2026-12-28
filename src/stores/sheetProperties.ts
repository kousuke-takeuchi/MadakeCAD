// 「シートのプロパティ」ダイアログ (画面03) の状態。適用と OK は1回の編集 (元に戻す1回)。

import { defineStore } from "pinia";
import { currentValue, sheetCommands, type SheetEdits, type SheetKey } from "../components/sheetProperties";
import { inlineErrorText } from "../composables/errorText";
import { i18n } from "../i18n";
import type { Sheet } from "../ipc";
import { errorBody } from "./autoTools";
import { useDocumentStore } from "./document";

export const useSheetPropertiesStore = defineStore("sheetProperties", {
  state: () => ({
    sheetId: null as string | null,
    /** 入力で変えた項目だけ。ほかの項目は図面の今の値を表示する。 */
    edits: {} as SheetEdits,
    /** 開いたときの名前 (削除されたあとの見出しに使う)。 */
    openedName: "",
    saving: false,
    error: "",
    /** 開くたびに増える番号。反映の返事を、閉じて開き直したダイアログに適用しないために使う。 */
    session: 0,
  }),
  getters: {
    open: (state) => state.sheetId !== null,
    /** 対象のシート。開いている間に削除されたらnull。 */
    sheet(state): Sheet | null {
      return useDocumentStore().project?.sheets.find((s) => s.id === state.sheetId) ?? null;
    },
    value(): (key: SheetKey) => string {
      return (key) => this.edits[key] ?? (this.sheet ? currentValue(this.sheet, key) : "");
    },
    /** シート名を確定できない理由 (確定できるときは空)。 */
    nameError(): string {
      const sheet = this.sheet;
      if (!sheet || this.edits.name === undefined) return "";
      const name = this.edits.name.trim();
      if (!name) return i18n.global.t("sheetOps.nameRequired");
      const taken = useDocumentStore().project?.sheets.some((s) => s.id !== sheet.id && s.name.trim() === name);
      return taken && name !== sheet.name.trim() ? i18n.global.t("sheetOps.nameTaken") : "";
    },
    canApply(): boolean {
      return !!this.sheet && !this.nameError && !this.saving;
    },
  },
  actions: {
    openFor(sheetId: string) {
      const sheet = useDocumentStore().project?.sheets.find((s) => s.id === sheetId);
      if (!sheet) return;
      this.$patch({ sheetId, openedName: sheet.name, saving: false, error: "", session: this.session + 1 });
      this.edits = {};
    },
    set(key: SheetKey, value: string) {
      if (!this.sheet) return;
      this.error = "";
      // 今の値へ戻した項目は、変えていない扱いにする
      if (value === currentValue(this.sheet, key)) delete this.edits[key];
      else this.edits[key] = value;
    },
    close() {
      this.$patch({ sheetId: null, saving: false, error: "", session: this.session + 1 });
      this.edits = {};
    },
    /** 変えた項目を反映する (ダイアログは閉じない)。反映できなければfalse。 */
    async apply(): Promise<boolean> {
      if (!this.canApply || !this.sheet) return false;
      const session = this.session;
      const sent = { ...this.edits };
      const commands = sheetCommands(this.sheet, sent);
      this.saving = true;
      this.error = "";
      try {
        await useDocumentStore().executeBatch(commands);
        if (this.session !== session) return false;
        // 反映している間に入力した内容は残す
        for (const key of Object.keys(sent) as SheetKey[]) if (this.edits[key] === sent[key]) delete this.edits[key];
        return true;
      } catch (e) {
        if (this.session === session) this.error = inlineErrorText(errorBody(e), "write");
        return false;
      } finally {
        if (this.session === session) this.saving = false;
      }
    },
    async ok() {
      if ((await this.apply()) && !Object.keys(this.edits).length) this.close();
    },
  },
});
