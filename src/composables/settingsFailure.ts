// 設定ストアの`error`が、どの操作の失敗で入ったものかを覚える。
// 設定ダイアログは、この操作に合わせて利用者向けの文を選ぶ (`settingsErrorText`)。

import { ref, type Ref } from "vue";
import { useSettingsStore } from "../stores/settings";
import { isSettingsOperation, type SettingsOperation } from "./errorText";

/** 直近に失敗した設定の操作 (まだ失敗していなければnull)。 */
export function useSettingsFailure(): Ref<SettingsOperation | null> {
  const failed = ref<SettingsOperation | null>(null);
  const settings = useSettingsStore();
  settings.$onAction(({ name, after }) => {
    if (!isSettingsOperation(name)) return;
    const before = settings.error;
    after(() => {
      if (!settings.error) return;
      // 状態の読み込みは成功しても`error`を消さないので、前の操作の失敗と取り違えない
      if (name === "loadProviderStatus" && settings.error === before) return;
      failed.value = name;
    });
  });
  return failed;
}
