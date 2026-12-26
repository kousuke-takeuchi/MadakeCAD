// プロパティの「3Dモデル」の行 (画面29) を、部品DBが変わったと考えられるときに読み直す。
//
// 部品DBはFreeCADアドオンや`madake`コマンドも書き込み、その変更は通知されない。別のアプリから
// 戻ったとき (ウィンドウのフォーカス) と、アプリ内のエージェントが部品を書き換えたときに読み直す。

import { onScopeDispose, watch } from "vue";
import { usePartModelStore } from "../stores/partModel";
import { usePartsStore } from "../stores/parts";

/** 行を表示している間、型番の3Dモデルを読み込む。 */
export function usePartModelRow(partNo: () => string): void {
  const model = usePartModelStore();
  const parts = usePartsStore();
  const load = () => void model.loadRow(partNo());

  watch([partNo, () => parts.changes], load, { immediate: true });
  if (typeof window === "undefined") return;
  window.addEventListener("focus", load);
  onScopeDispose(() => window.removeEventListener("focus", load));
}
