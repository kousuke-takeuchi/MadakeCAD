// シートの追加。図面タブの「+」、リボン「プロジェクト」タブ、プロジェクトツリーが共有する。

import { addSheetCommand } from "../canvas/sheets";
import { i18n } from "../i18n";
import type { SheetKind } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useToastsStore } from "../stores/toasts";
import { useUiStore } from "../stores/ui";

/** 種別を選んでシートを追加し、そのシートを表示する (`add_sheet`コマンド1回 = undo一発)。 */
export function useAddSheet() {
  const store = useDocumentStore();
  const ui = useUiStore();
  return async function addSheet(kind: SheetKind): Promise<void> {
    const command = addSheetCommand(store.project, kind, store.activeSheetId);
    try {
      await store.execute(command);
    } catch (e) {
      // ほかの利用側が同時に同じ名前のシートを追加したときなど
      useToastsStore().push({ kind: "err", title: i18n.global.t("sheetOps.failed"), detail: String(e) });
      return;
    }
    const sheets = store.project?.sheets ?? [];
    store.activeSheetId = sheets[sheets.length - 1]?.id ?? null;
    ui.log(
      i18n.global.t("sheets.addedLog", {
        name: command.type === "add_sheet" ? command.name : "",
        kind: i18n.global.t(`sheets.kind.${kind}`),
      }),
    );
  };
}
