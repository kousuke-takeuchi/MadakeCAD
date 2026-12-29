import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { shownReference } from "../canvas/deviceTag";
import { formatProbe } from "../canvas/simOverlay";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";

/**
 * シミュレーション結果の吹き出し (マウスを乗せた電線・部品の値)。
 *
 * 位置と相手だけを覚え、値はいつも今の結果から作る。マウスを動かさずに計算をやり直しても、
 * 前の結果の値が残らない。
 */
export function useSimProbe(hitTest: (p: { x: number; y: number }) => string | null) {
  const store = useDocumentStore();
  const sim = useSimulationStore();
  const { t } = useI18n();
  const target = ref<{ x: number; y: number; id: string } | null>(null);

  const probe = computed(() => {
    if (!target.value || !sim.overlay) return null;
    const { x, y, id } = target.value;
    const load = sim.loadOf(id);
    if (!load) return null;
    const e = store.activeSheet?.entities[id];
    if (!e) return null;
    const name = e.kind === "symbol" ? shownReference(store.project, e) || e.symbol_id : t("simulation.wire");
    return { x: x + 14, y: y + 14, text: formatProbe(load, t("simulation.none")), name, unknown: sim.currentUnknown(id) };
  });

  function updateProbe(p: { x: number; y: number }) {
    const id = sim.overlay ? hitTest(p) : null;
    target.value = id ? { ...p, id } : null;
  }

  function clearProbe() {
    target.value = null;
  }

  return { probe, updateProbe, clearProbe };
}
