<script setup lang="ts">
// 「計算していない部品」の一覧 (design/opendesign/screens/41-simulation-additions.html)。理由ごとにまとめる。
import { ChevronDown, ChevronRight, CircleDashed } from "lucide-vue-next";
import { computed, inject, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import type { NotCalculated, Sheet } from "../ipc";
import { symbolName } from "../canvas/symbolLibrary";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import { sheetOfEntity, skippedGroups, viewSheets } from "./simPanel";

const props = defineProps<{ parts: NotCalculated[]; sheetColumn: boolean }>();

const sim = useSimulationStore();
const store = useDocumentStore();
const { t, locale } = useI18n();
const controller = inject<EditorController>("controller")!;

const toggled = ref(new Set<string>());
watch(() => sim.result, () => (toggled.value = new Set()));
function toggle(reason: string) {
  const next = new Set(toggled.value);
  if (!next.delete(reason)) next.add(reason);
  toggled.value = next;
}
const groups = computed(() => skippedGroups(props.parts, toggled.value));
const sheetOf = computed(() => sheetOfEntity(viewSheets(store.project, sim.calcSheet)));
const columns = computed(() => (props.sheetColumn ? 4 : 3));

function partName(p: NotCalculated, sheet: Sheet | undefined): string {
  const e = sheet?.entities[p.entity_id];
  const def = e?.kind === "symbol" ? store.resolveInstance(e) : undefined;
  return def ? symbolName(def, locale.value) : t("simulation.unnamedPart");
}
/** 対処の文。 */
function action(p: NotCalculated): string {
  if (p.reason === "unreadable_supply" && p.supply) return t("simulation.skipped.actions.unreadableNamed", { supply: p.supply });
  if (p.reason === "other" && p.message) return p.message.endsWith("。") ? p.message : `${p.message}。`;
  return t(`simulation.skipped.actions.${p.reason}`);
}
const rows = computed(() =>
  groups.value.map((g) => ({ ...g, items: g.items.map((p) => ({ p, sheet: sheetOf.value(p.entity_id), action: action(p) })) })),
);
function pick(entityId: string, sheet: Sheet | undefined) {
  if (!sheet) return;
  store.activeSheetId = sheet.id;
  controller.reveal([entityId]);
}
</script>

<template>
  <div class="list">
    <div v-if="!parts.length" class="empty">{{ t("simulation.skipped.none") }}</div>
    <table v-else class="tbl">
      <thead>
        <tr>
          <th class="mark-col" />
          <th>{{ t("simulation.columns.reference") }}</th>
          <th v-if="sheetColumn">{{ t("simulation.columns.sheet") }}</th>
          <th>{{ t("simulation.columns.part") }}</th>
          <th>{{ t("simulation.columns.action") }}</th>
        </tr>
      </thead>
      <tbody>
        <template v-for="g in rows" :key="g.reason">
          <tr class="group-row">
            <td class="mark-col"><CircleDashed :size="12" /></td>
            <td :colspan="columns">
              <button class="group-head" :aria-expanded="g.open" @click="toggle(g.reason)">
                <component :is="g.open ? ChevronDown : ChevronRight" :size="11" />{{ t(`simulation.skipped.reasons.${g.reason}`) }} ({{ g.items.length }})
              </button>
            </td>
          </tr>
          <template v-if="g.open">
            <tr v-for="{ p, sheet, action: text } in g.items" :key="p.entity_id" class="result-row" tabindex="0" @click="pick(p.entity_id, sheet)" @keydown.enter.prevent="pick(p.entity_id, sheet)" @keydown.space.prevent="pick(p.entity_id, sheet)">
              <td class="mark-col"><CircleDashed :size="12" /></td>
              <td class="mono">{{ p.reference }}</td>
              <td v-if="sheetColumn" class="cut" :title="sheet?.name">{{ sheet?.name }}</td>
              <td class="cut">{{ partName(p, sheet) }}</td>
              <td class="wrap">{{ text }}</td>
            </tr>
          </template>
        </template>
      </tbody>
    </table>
  </div>
</template>

<style scoped src="./simTable.css"></style>
