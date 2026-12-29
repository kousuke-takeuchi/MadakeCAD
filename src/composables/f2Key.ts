// F2の割り当て。配線だけを選んでいれば線番の変更、それ以外は表示中のシートの名前の変更 (画面03、33)。
// デバイスタブの行のF2 (参照記号の変更) は、DevicePanelの行が先に受け取って`preventDefault`する。

import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore } from "../stores/wireNumbers";

/** F2の動作を1つだけ実行する。ほかの操作が受け取り済みか、図面が無ければ何もしない。 */
export function runF2(ev: Pick<KeyboardEvent, "defaultPrevented" | "preventDefault">): void {
  if (ev.defaultPrevented) return;
  ev.preventDefault();
  const store = useDocumentStore();
  const ui = useUiStore();
  const sheet = store.activeSheet;
  if (!sheet) return;
  const selected = [...store.selection].map((id) => sheet.entities[id]).filter((e) => !!e);
  if (selected.length > 0 && selected.every((e) => e.kind === "wire")) {
    ui.propertiesOpen = true;
    useWireNumbersStore().focusRequest++;
    return;
  }
  // 名前はプロジェクトツリーで変更する (左ドックを閉じていれば開く)
  ui.closeAgentTab();
  ui.setLeftPanelTab("project");
  useSheetOpsStore().startRename(sheet.id, "tree");
}
