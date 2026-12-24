// 未保存の変更の確認 (保存 / 保存しない / キャンセル)。ダイアログは`UnsavedChangesDialog.vue`。

import { defineStore } from "pinia";
import { ref } from "vue";

export type UnsavedChoice = "save" | "discard" | "cancel";

export const useUnsavedConfirmStore = defineStore("unsavedConfirm", () => {
  /** 確認中の文書名。nullならダイアログを出していない。 */
  const name = ref<string | null>(null);
  let resolvePending: ((choice: UnsavedChoice) => void) | null = null;

  /** 確認を出して答えを待つ。すでに確認中なら、新しい要求は「キャンセル」にする。 */
  function ask(documentName: string): Promise<UnsavedChoice> {
    if (resolvePending) return Promise.resolve("cancel");
    name.value = documentName;
    return new Promise((resolve) => {
      resolvePending = resolve;
    });
  }

  function answer(choice: UnsavedChoice) {
    const resolve = resolvePending;
    resolvePending = null;
    name.value = null;
    resolve?.(choice);
  }

  return { name, ask, answer };
});
