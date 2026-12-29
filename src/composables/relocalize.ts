// 表示言語を変えたとき、Rust が作った文章 (検証の指摘、回路計算の前提など) を新しい言語で受け取り直す。
import { watch } from "vue";
import type { Pinia } from "pinia";
import { drawingLang } from "../canvas/drawingLang";
import { useSimulationStore } from "../stores/simulation";
import { useTerminalsStore } from "../stores/terminals";
import { useVerificationStore } from "../stores/verification";
import { rustLanguage } from "./rustLanguage";

/** Rust の文章の言語の変化 (日本語とほかの言語の間) を見て、出ている結果を図面を編集せずに更新する。止める関数を返す。 */
export function installRelocalize(pinia: Pinia): () => void {
  // 図面の見出しと線色の名前は、起動した時点の言語にも合わせる
  const stopDrawing = watch(
    rustLanguage,
    (lang) => {
      drawingLang.value = lang === "ja" ? "ja" : "en";
    },
    { immediate: true, flush: "sync" },
  );
  const stopResults = watch(rustLanguage, () => {
    void useVerificationStore(pinia).relocalize();
    void useSimulationStore(pinia).relocalize();
    void useTerminalsStore(pinia).relocalize();
  });
  return () => {
    stopDrawing();
    stopResults();
  };
}
