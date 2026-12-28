<script setup lang="ts">
// 接点の状態が安定しないときの注意 (design/opendesign/screens/41-simulation-additions.html)。
import { TriangleAlert } from "lucide-vue-next";
import { computed, inject, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import { symbolName } from "../canvas/symbolLibrary";
import { zoneAt } from "../canvas/xref";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import { OPEN_UP_TO, sheetOfEntity, viewSheets } from "./simPanel";

const sim = useSimulationStore();
const store = useDocumentStore();
const { t, locale } = useI18n();
const controller = inject<EditorController>("controller")!;

const all = ref(false);
watch(() => sim.result, () => (all.value = false));

const devices = computed(() => {
  const sheetOf = sheetOfEntity(viewSheets(store.project, sim.calcSheet));
  return (sim.result?.unstable?.devices ?? []).map((d) => {
    const sheet = sheetOf(d.entity_id);
    const e = sheet?.entities[d.entity_id];
    const def = e?.kind === "symbol" ? store.resolveInstance(e) : undefined;
    const place = sheet && e?.kind === "symbol" ? `${sheet.name} · ${zoneAt(sheet, e.at)}` : "";
    return { ...d, sheet, where: [place, def ? symbolName(def, locale.value) : ""].filter(Boolean).join(t("simulation.unstable.separator")) };
  });
});
const shown = computed(() => (all.value ? devices.value : devices.value.slice(0, OPEN_UP_TO)));

function reveal(d: (typeof devices.value)[number]) {
  if (!d.sheet) return;
  store.activeSheetId = d.sheet.id;
  controller.reveal([d.entity_id]);
}
</script>

<template>
  <div v-if="sim.result?.unstable" class="unstable">
    <div class="head">
      <TriangleAlert :size="12" class="mark" />
      <b>{{ t("simulation.unstable.title") }}</b>
      <span class="muted">{{ t("simulation.unstable.passes", { count: sim.result.unstable.passes }) }}</span>
    </div>
    <div v-for="d in shown" :key="d.entity_id" class="row">
      <span class="ref">{{ d.reference }}</span>
      <span class="where" :title="d.where">{{ d.where }}</span>
      <button class="small" @click="sim.setSwitchStates([d.reference], 'operated', true)">{{ t("simulation.menu.operate") }}</button>
      <button class="small" @click="sim.setSwitchStates([d.reference], 'open_switches', true)">{{ t("simulation.menu.openSwitch") }}</button>
      <button class="link" :disabled="!d.sheet" @click="reveal(d)">{{ t("simulation.unstable.reveal") }}</button>
    </div>
    <div class="note muted">{{ t("simulation.unstable.note") }}</div>
    <button v-if="!all && devices.length > OPEN_UP_TO" class="link" @click="all = true">
      {{ t("simulation.unstable.more", { count: devices.length - OPEN_UP_TO }) }}
    </button>
  </div>
</template>

<style scoped>
.unstable { flex: none; max-height: 130px; overflow-y: auto; padding: 4px 10px; display: flex; flex-direction: column; gap: 3px; font-size: 11px; color: var(--ui-text); background: var(--warn-bg); border-bottom: 1px solid var(--ribbon-line); }
.head, .row { display: flex; align-items: center; gap: 8px; }
.head b, .mark { color: var(--warn-fg); }
.muted { color: var(--ui-muted); font-size: 10px; }
.ref { flex: none; width: 64px; font-family: var(--mono-font); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.where { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.small { flex: none; font-size: 10px; padding: 1px 8px; border: 1px solid var(--ribbon-line); border-radius: 3px; background: var(--input-bg); color: var(--ui-text); cursor: pointer; }
.link { flex: none; align-self: flex-start; border: none; background: transparent; padding: 0; color: var(--acad-blue); font-size: 10px; font-weight: 600; cursor: pointer; }
.row .link { align-self: center; }
</style>
