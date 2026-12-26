// 端子台チェックの実行と記録 (リボンの「端子台チェック」と端子台エディタのボタンで共通)。

import type { ComposerTranslation } from "vue-i18n";
import { useTerminalsStore } from "../stores/terminals";
import { useUiStore } from "../stores/ui";

let lastRun = 0;

/**
 * 端子台チェックを実行し、結果を出力パネルに記録する。
 * 件数を出せなかったときは、その理由 (失敗の内容か、途中で図面が変わったこと) を記録する。
 */
export async function checkTerminals(t: ComposerTranslation) {
  const terminals = useTerminalsStore();
  const ui = useUiStore();
  const reference = terminals.reference;
  const run = ++lastRun;
  const findings = await terminals.runCheck();
  if (findings) {
    const result = terminals.checkOk ? t("terminals.checkOk") : t("terminals.checkCounts", terminals.checkCounts);
    ui.log(t("terminals.checkLog", { reference, result }));
  } else if (run !== lastRun || !terminals.open) {
    // もう一度実行したか、エディタを閉じた。結果を待っている人はいない
  } else if (terminals.error) {
    ui.log(terminals.error, "error");
  } else {
    ui.log(t("terminals.checkStaleLog", { reference }), "warning");
  }
}
