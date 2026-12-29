<script setup lang="ts">
// 「電圧降下」の一覧 (design/opendesign/screens/41-simulation-additions.html)。値は検証の指摘と同じもの。
import { ChevronDown, ChevronRight, CircleDashed, CircleX } from "lucide-vue-next";
import { computed, inject, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import type { DropSection, LoadDrop, Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import { electricalSettingsOpener } from "./electricalSettingsDialog";
import { dropRows, sheetOfEntity, viewSheets } from "./simPanel";
import { simulationFailure } from "./solveBand";

const props = defineProps<{ loads: LoadDrop[]; sheetColumn: boolean }>();

const sim = useSimulationStore();
const store = useDocumentStore();
const { t, te } = useI18n();
const controller = inject<EditorController>("controller")!;
const openSettings = electricalSettingsOpener();

/** 電圧降下を受け取れなかった理由 (帯と同じ読める文。計算プログラムの出力は「詳細」)。 */
const failure = computed(() => (sim.dropsError ? simulationFailure(sim.dropsError) : null));
const showDetail = ref(false);
watch(failure, () => (showDetail.value = false));
const toggled = ref(new Set<string>());
watch(() => sim.result, () => (toggled.value = new Set()));
function toggle(reason: string) {
  const next = new Set(toggled.value);
  if (!next.delete(reason)) next.add(reason);
  toggled.value = next;
}
const rows = computed(() => dropRows(props.loads, toggled.value));
const sheetOf = computed(() => sheetOfEntity(viewSheets(store.project, sim.calcSheet)));
const columns = computed(() => (props.sheetColumn ? 7 : 6));
const limit = computed(() => sim.drops?.limit_percent ?? 0);

/** 値に反映しない条件 (操作、開路、故障) を指定している。 */
const ignored = computed(() => sim.openSwitches.length > 0 || sim.conditions.some((c) => c.kind !== "set"));

const volts = (v: number | null) => (v === null ? t("simulation.none") : `${v.toFixed(2)} V`);
const percent = (v: number | null) => (v === null ? t("simulation.none") : `${v.toFixed(1)} %`);
const unjudged = (reason: string) => t("simulation.unjudged", { reason: t(`simulation.drops.reasons.${reason}`) });
function verdict(l: LoadDrop): string {
  if (l.reason) return unjudged(l.reason);
  const text = l.over ? t("simulation.drops.over", { limit: limit.value }) : t("simulation.drops.within");
  return l.approximate ? `${text} (${t("simulation.drops.approximate")})` : text;
}
/** 区間の電線の「色 太さ」。 */
function wireText(s: DropSection): string {
  const key = `properties.colors.${s.color}`;
  const color = s.color && te(key) ? t(key) : s.color;
  return [color, s.sq > 0 ? `${s.sq} sq` : ""].filter(Boolean).join(" ");
}
function pick(l: LoadDrop, sheet: Sheet | undefined) {
  if (sheet) {
    store.activeSheetId = sheet.id;
    controller.reveal([l.entity_id]);
  }
  sim.toggleDropLoad(l.entity_id);
}
</script>

<template>
  <div class="list">
    <div v-if="sim.drops" class="limit">
      {{ t("simulation.drops.limit", { limit }) }}
      {{ t("simulation.drops.limitChange") }}
      <button class="link" @click="openSettings()">{{ t("simulation.drops.settings") }}</button>
    </div>
    <div v-if="sim.drops" class="limit" :class="{ warn: ignored }">{{ t("simulation.drops.basis") }}</div>
    <template v-if="failure">
      <div class="empty">
        {{ failure.textKey ? t(failure.textKey) : failure.text }}
        <button v-if="failure.detail" class="link" :aria-expanded="showDetail" @click="showDetail = !showDetail">{{ t("verification.detail") }}</button>
      </div>
      <div v-if="showDetail && failure.detail" class="empty raw">{{ failure.detail }}</div>
    </template>
    <div v-else-if="!sim.drops" class="empty">{{ t(sim.stale ? "simulation.band.staleText" : "simulation.drops.loading") }}</div>
    <div v-else-if="!loads.length" class="empty">{{ t("simulation.drops.none") }}</div>
    <table v-else class="tbl">
      <thead>
        <tr>
          <th class="mark-col" />
          <th>{{ t("simulation.columns.reference") }}</th>
          <th v-if="sheetColumn">{{ t("simulation.columns.sheet") }}</th>
          <th class="num">{{ t("simulation.drops.supplyVolts") }}</th>
          <th class="num">{{ t("simulation.drops.loadVolts") }}</th>
          <th class="num">{{ t("simulation.drops.drop") }}</th>
          <th class="num">{{ t("simulation.drops.share") }}</th>
          <th>{{ t("simulation.columns.judgement") }}</th>
        </tr>
      </thead>
      <tbody>
        <template v-for="{ load: l, group } in rows" :key="group ? 'group:' + group.reason : l!.entity_id">
          <tr v-if="group" class="group-row">
            <td class="mark-col"><CircleDashed :size="12" /></td>
            <td :colspan="columns">
              <button class="group-head" :aria-expanded="group.open" @click="toggle(group.reason)">
                <component :is="group.open ? ChevronDown : ChevronRight" :size="11" />{{ unjudged(group.reason) }} ({{ group.items.length }})
              </button>
            </td>
          </tr>
          <template v-else-if="l">
            <tr class="result-row" :class="{ sel: l.entity_id === sim.dropLoad }" :aria-expanded="l.entity_id === sim.dropLoad" tabindex="0" @click="pick(l, sheetOf(l.entity_id))" @keydown.enter.prevent="pick(l, sheetOf(l.entity_id))" @keydown.space.prevent="pick(l, sheetOf(l.entity_id))">
              <td class="mark-col">
                <CircleX v-if="l.over" :size="12" class="err" />
                <CircleDashed v-else-if="l.reason" :size="12" />
              </td>
              <td class="mono">{{ l.reference }}</td>
              <td v-if="sheetColumn" class="cut" :title="sheetOf(l.entity_id)?.name">{{ sheetOf(l.entity_id)?.name }}</td>
              <td class="num mono">{{ volts(l.supply_volts) }}</td>
              <td class="num mono">{{ volts(l.load_volts) }}</td>
              <td class="num mono">{{ volts(l.drop) }}</td>
              <td class="num mono">{{ percent(l.percent) }}</td>
              <td class="wrap" :class="{ err: l.over }">{{ verdict(l) }}</td>
            </tr>
            <tr v-if="l.entity_id === sim.dropLoad && l.sections?.length">
              <td />
              <td :colspan="columns">
                <div class="section head">
                  <span class="range">{{ t("simulation.drops.section") }}</span>
                  <span class="wire">{{ t("simulation.wire") }}</span>
                  <span class="length">{{ t("simulation.drops.length") }}</span>
                  <span class="value">{{ t("simulation.drops.drop") }}</span>
                </div>
                <div v-for="(s, i) in l.sections" :key="i" class="section">
                  <span class="range mono">{{ t("simulation.drops.range", { from: s.from, to: s.to }) }}</span>
                  <span class="wire">{{ wireText(s) }}</span>
                  <span class="length mono">{{ s.length_m === null ? t("simulation.none") : `${s.length_m.toFixed(1)} m` }}</span>
                  <span class="value mono">{{ volts(s.drop) }}</span>
                </div>
                <div v-if="l.drop !== null" class="section total">
                  <b class="range">{{ t(l.three_phase ? "simulation.drops.totalLine" : "simulation.drops.total") }}</b>
                  <b class="value mono">{{ volts(l.drop) }}</b>
                </div>
              </td>
            </tr>
          </template>
        </template>
      </tbody>
    </table>
  </div>
</template>

<style scoped src="./simTable.css"></style>
<style scoped>
.raw { font-family: var(--mono-font); white-space: pre-wrap; }
</style>
