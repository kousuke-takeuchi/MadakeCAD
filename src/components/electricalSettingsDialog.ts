// 「電気の設定...」(画面42) を開く入口。

import { errorText } from "../composables/errorText";
import { useElectricalSettingsStore } from "../stores/electricalSettings";
import { useUiStore } from "../stores/ui";

/** 「電気の設定」を開く関数。許容電流の表を読めなければ、リボンのボタンと同じく記録欄にエラーを表示する。 */
export function electricalSettingsOpener(): () => Promise<void> {
  const settings = useElectricalSettingsStore();
  const ui = useUiStore();
  return async () => {
    try {
      await settings.openDialog();
    } catch (e) {
      ui.log(errorText(e, "read"), "error");
    }
  };
}
