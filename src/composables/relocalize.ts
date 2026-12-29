// 表示言語を変えたとき、Rust が作った文章 (検証の指摘、回路計算の前提など) を新しい言語で受け取り直す。
import { watch } from "vue";
import type { Pinia } from "pinia";
import { i18n } from "../i18n";
import { useSimulationStore } from "../stores/simulation";
import { useTerminalsStore } from "../stores/terminals";
import { useVerificationStore } from "../stores/verification";

/** 表示言語の変化を見て、出ている結果を図面を編集せずに更新する。止める関数を返す。 */
export function installRelocalize(pinia: Pinia): () => void {
  return watch(
    () => i18n.global.locale.value,
    () => {
      void useVerificationStore(pinia).relocalize();
      void useSimulationStore(pinia).relocalize();
      void useTerminalsStore(pinia).relocalize();
    },
  );
}
