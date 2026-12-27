// 複数の部品を選んだときの機能と位置の入力欄の値 (画面36)。
import { computed, ref, watch } from "vue";
import type { useDocumentStore } from "../stores/document";
import { selectedDevices } from "./deviceReference";

/** 欄の値は、全部が同じ値ならその値、違えば空。選択か、図面の値が変わったら (適用、元に戻す) 入れ直す。 */
export function useMultiAspects(store: ReturnType<typeof useDocumentStore>) {
  const picked = computed(() => selectedDevices(store.project, store.activeSheet, store.selection));
  const values = (key: "function" | "location") => new Set(picked.value.devices.map((d) => d.tag[key] ?? ""));
  const common = (key: "function" | "location") => (values(key).size === 1 ? [...values(key)][0] : "");
  const mixed = (key: "function" | "location") => values(key).size > 1;
  const fn = ref("");
  const location = ref("");
  watch(
    () => [[...store.selection].join(), common("function"), common("location")].join("\n"),
    () => {
      fn.value = common("function");
      location.value = common("location");
    },
    { immediate: true },
  );
  return { picked, common, mixed, fn, location };
}
