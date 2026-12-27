// 古い形式のファイルを開いた後の確認 (デザイン: design/opendesign/screens/37-sheets-migration.html)。
// 開いた直後に1回だけ表示し、同じ内容をメッセージの一覧にも残す。

import { defineStore } from "pinia";
import { i18n } from "../i18n";
import type { Conversion, NoteKind } from "../ipc";
import { useToastsStore } from "./toasts";
import { useUiStore } from "./ui";

export interface ConversionItem {
  kind: NoteKind;
  message: string;
}

const t = (key: string, params: Record<string, unknown> = {}) => i18n.global.t(`conversion.${key}`, params);

export const useConversionStore = defineStore("conversion", {
  state: () => ({
    /** ダイアログに表示しているファイルの名前 (閉じていればnull)。 */
    fileName: null as string | null,
    keptCopy: null as string | null,
    /** 要確認を先に並べた項目。 */
    items: [] as ConversionItem[],
  }),
  getters: {
    /** 「要確認 3 件、変更 3 件」(ない区分は出さない)。 */
    summary(state): string {
      const count = (kind: NoteKind) => state.items.filter((x) => x.kind === kind).length;
      return (["needs_check", "changed"] as const)
        .filter((kind) => count(kind))
        .map((kind) => t(`count.${kind}`, { count: count(kind) }))
        .join(t("separator"));
    },
    copyText(state): string {
      return state.items.map((x) => `${t(`kind.${x.kind}`)}\t${x.message}`).join("\n");
    },
  },
  actions: {
    /** 開いたファイルの変換を知らせる。項目が無ければ通知だけ。 */
    show(fileName: string, notes: readonly string[], conversion: Conversion) {
      const all = notes.map((message, i): ConversionItem => ({ kind: conversion.note_kinds[i] ?? "needs_check", message }));
      if (!all.length) {
        useToastsStore().push({ kind: "info", title: t("toastTitle"), body: t("toastBody") });
        return;
      }
      this.items = [...all.filter((x) => x.kind === "needs_check"), ...all.filter((x) => x.kind !== "needs_check")];
      this.fileName = fileName;
      this.keptCopy = conversion.kept_copy ?? null;
      // 一覧は新しい順なので、下の行から記録する
      const ui = useUiStore();
      for (const x of [...this.items].reverse()) ui.log(x.message, x.kind === "needs_check" ? "warning" : "info");
      ui.log(t("log", { name: fileName, summary: this.summary }));
    },
    close() {
      this.fileName = null;
      this.keptCopy = null;
      this.items = [];
    },
  },
});
