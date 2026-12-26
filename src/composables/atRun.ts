// 計算や検証をしたときの図面から作る値。結果が古くなったあとの編集では変えない
// (対象を削除しても、結果の行の位置と部品名を保つ)。
import { shallowRef, watch, type ShallowRef } from "vue";
import { useDocumentStore } from "../stores/document";

/**
 * `result` は実行ごとに別のオブジェクトになる値。結果のあとに図面の通知が遅れて届くことがあるので、
 * 結果が古くなるまでは図面の変更に合わせて作り直す。
 */
export function useAtRun<T>(result: () => unknown, stale: () => boolean, build: () => T): Readonly<ShallowRef<T>> {
  const store = useDocumentStore();
  const value = shallowRef(build()) as ShallowRef<T>;
  watch([result, () => store.revision], ([now], [before]) => {
    if (now !== before || !stale()) value.value = build();
  });
  return value;
}
