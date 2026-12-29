<script setup lang="ts">
// シミュレーション結果パネル (デザイン: design/opendesign/screens/06-results.html)。
// 見出し: 計算ケースのチップ、定格超過と未評価の件数 (押すと絞り込み)、「図面に重ねる」。条件バー。計算状態の帯と注意。
// 安定しない接点の注意。「表示」(一覧に表示するシート) と一覧の切り替え (画面41)。
// 本体: 部品ごとの結果の表 (行クリックで選択+ズーム) と選択中の詳細。下端: すべての値 (ネット電圧・部品電流) の折りたたみ。
import { ChevronDown, ChevronRight, CircleDashed, CircleX, Copy, Info, Layers, Pencil, Plus, Trash2, TriangleAlert, X } from "lucide-vue-next";
import { computed, inject, nextTick, ref, toRaw, watch, watchEffect } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { hasNoSource, useSimulationStore, type SimConditionChip } from "../stores/simulation";
import { formatAmps, formatNetVolts, formatProbe } from "../canvas/simOverlay";
import { shownReference } from "../canvas/deviceTag";
import { parseSimCondition } from "../stores/simConditions";
import type { Entity } from "../ipc";
import { drawingValue, roleAttributes, attributeLabelKey } from "../canvas/simCaseView";
import { symbolName } from "../canvas/symbolLibrary";
import { useAtRun } from "../composables/atRun";
import { diagnosticTitle, severityMark } from "./diagnosticText";
import { JUDGEMENT_FILTERS, shownReason, simRows, tableItems, unknownLoadCount, type Judgement, type SimRow, type UnevaluatedGroup } from "./resultTables";
import SolveBand from "./SolveBand.vue";
import { simulationBand } from "./solveBand";
import SimNotCalculated from "./SimNotCalculated.vue";
import SimUnstable from "./SimUnstable.vue";
import SimVoltageDrops from "./SimVoltageDrops.vue";
import { inSheet, ratingRows, sheetOfEntity, viewSheets } from "./simPanel";

const sim = useSimulationStore();
const store = useDocumentStore();
const { t, te, locale } = useI18n();
const controller = inject<EditorController>("controller")!;

const draft = ref("");
const invalid = ref(false);

const icons = { over: TriangleAlert, error: CircleX, warning: TriangleAlert, info: Info, unevaluated: CircleDashed };
function judgementLabel(j: Exclude<Judgement, "ok">): string {
  if (j === "unevaluated") return t("verification.unevaluated");
  return j === "over" ? t("simulation.findings") : t(`verification.severity.${j}`);
}
const sheets = computed(() => viewSheets(store.project, sim.calcSheet));
/** 一覧に表示するシート (null = プロジェクト全体)。 */
const viewSheet = computed(() => sheets.value.find((s) => s.id === sim.viewSheet) ?? null);
const sheetOf = computed(() => sheetOfEntity(sheets.value));
const rated = computed(() => (sim.result ? ratingRows(simRows(toRaw(sim.result)), toRaw(sim.result)) : { rows: [], unstable: new Set<string>() }));
const allRows = computed(() => inSheet(rated.value.rows, viewSheet.value, (r) => r.entity_ids[0]));
const skipped = computed(() => inSheet(sim.result?.not_calculated ?? [], viewSheet.value, (p) => p.entity_id));
const allDrops = computed(() => inSheet(sim.drops?.loads ?? [], viewSheet.value, (l) => l.entity_id));
/** 「電圧降下」の見出しの件数の印で隠した区分。 */
const hiddenDrops = ref(new Set<"over" | "unevaluated">());
const dropCounts = computed(() => ({
  over: allDrops.value.filter((l) => l.over).length,
  unevaluated: allDrops.value.filter((l) => l.reason).length,
}));
const shownDrops = computed(() =>
  allDrops.value.filter((l) => !(l.over && hiddenDrops.value.has("over")) && !(l.reason && hiddenDrops.value.has("unevaluated"))),
);
function toggleDrops(kind: "over" | "unevaluated") {
  const next = new Set(hiddenDrops.value);
  if (!next.delete(kind)) next.add(kind);
  hiddenDrops.value = next;
}
const tabs = computed(() => [
  { id: "ratings" as const, count: allRows.value.length },
  // 受け取るまで件数は出さない (0件と区別する)
  { id: "drops" as const, count: sim.drops ? allDrops.value.length : null },
  { id: "skipped" as const, count: skipped.value.length },
]);
const noSource = computed(() => hasNoSource(sim.result));
function chooseView(ev: Event) {
  sim.viewSheet = (ev.target as HTMLSelectElement).value || null;
}
const counts = computed(() => {
  const out: Record<Judgement, number> = { over: 0, error: 0, warning: 0, info: 0, unevaluated: 0, ok: 0 };
  for (const r of allRows.value) out[r.judgement] += 1;
  return out;
});
/** 件数の印で隠した区分。計算し直すと解除する。 */
const hidden = ref(new Set<Judgement>());
function toggleJudgement(j: Judgement) {
  const next = new Set(hidden.value);
  if (!next.delete(j)) next.add(j);
  hidden.value = next;
}
const rows = computed(() => allRows.value.filter((r) => !hidden.value.has(r.judgement)));
/** 開いた未評価のまとまり。 */
const openedGroups = ref(new Set<string>());
function toggleGroup(key: string) {
  const next = new Set(openedGroups.value);
  if (!next.delete(key)) next.add(key);
  openedGroups.value = next;
}
const items = computed(() => tableItems(rows.value, openedGroups.value));
const unknownLoads = computed(() => unknownLoadCount(allRows.value));
const hiddenCount = computed(() => allRows.value.length - rows.value.length);

const band = computed(() =>
  simulationBand({
    error: sim.error,
    stale: sim.stale,
    hasResult: sim.result !== null,
    sheetName: store.project?.sheets.find((s) => s.id === sim.calcSheet)?.name ?? "",
    project: sim.calcSheet === null,
    ranAt: sim.ranAt,
    ac: sim.result?.ac,
    status: sim.result?.status,
  }),
);
/** 「計算の前提」と「注意」の開閉。注意は3行までなら最初から開く。 */
const showAssumptions = ref(false);
/** 計算プログラムの出力 (「詳細」) の開閉。 */
const showDetail = ref(false);
const showWarnings = ref(false);
const assumptions = computed(() => sim.result?.assumptions ?? []);
/** 安定しない接点の注意は専用の欄で示すので、「注意」には重ねない。 */
const warnings = computed(() => {
  const own = sim.result?.unstable ? (sim.result.findings ?? []).filter((f) => f.code === "sim.contacts_unstable").map((f) => f.message) : [];
  return (sim.result?.warnings ?? []).filter((w) => !own.includes(w));
});
watch(
  () => sim.result,
  () => {
    hidden.value = new Set();
    hiddenDrops.value = new Set();
    openedGroups.value = new Set();
    showAssumptions.value = false;
    showWarnings.value = warnings.value.length <= 3;
  },
  { immediate: true },
);

/** ケースの名前の変更中の文字 (null = 変更していない) と、断られたときの印。 */
const renaming = ref<string | null>(null);
const renameRefused = ref(false);
async function commitRename() {
  if (renaming.value === null) return;
  const ok = await sim.renameCase(renaming.value);
  renameRefused.value = !ok;
  if (ok) renaming.value = null;
}
function cancelRename() {
  renaming.value = null;
  renameRefused.value = false;
}
// ほかのケースに替わったら (新規、複製、削除、元に戻す)、入力中の名前をそのケースに付けない
watch(() => sim.selectedCase?.id, cancelRename);
const renameInput = ref<HTMLInputElement | null>(null);
watch(renaming, async (now, before) => {
  if (now === null || before !== null) return;
  await nextTick();
  renameInput.value?.select();
});
/** ケースのボタンの並び。多いときは中でスクロールするので、選んだケースを見える位置にする。 */
const caseList = ref<HTMLElement | null>(null);
watch(
  () => sim.selectedCase?.id,
  async () => {
    await nextTick();
    caseList.value?.querySelector(".case-chip.on")?.scrollIntoView({ block: "nearest" });
  },
);
function chooseCase(id: string | null) {
  if ((sim.selectedCase?.id ?? null) === id) return;
  cancelRename();
  sim.selectCase(id);
}

/** 図面で選んだ部品 (値の編集の対象)。 */
const selectedSymbol = computed(() => {
  const sheet = store.activeSheet;
  if (!sheet) return null;
  for (const id of store.selection) {
    const e = sheet.entities[id];
    if (e && e.kind === "symbol") return e;
  }
  return null;
});
/** 選んだ部品の役割に関係する値 (図面の値と、このケースでの値)。 */
const valueRows = computed(() => {
  const e = selectedSymbol.value;
  if (!e) return [];
  const inputs = e.device ? store.project?.devices?.[e.device]?.electrical : undefined;
  const caseAttrs = sim.selectedCase?.overrides[shownReference(store.project, e)] ?? {};
  const def = store.resolveInstance(e);
  return roleAttributes(def).map((attr) => ({
    attr,
    label: t(attributeLabelKey(def, attr)),
    drawing: drawingValue(e.attrs, inputs, attr) ?? "—",
    value: caseAttrs[attr] ?? "",
  }));
});
function setValue(attr: string, ev: Event) {
  const e = selectedSymbol.value;
  if (!e || !e.reference) return;
  const v = (ev.target as HTMLInputElement).value;
  const reference = shownReference(store.project, e);
  const current = sim.selectedCase?.overrides[reference]?.[attr] ?? "";
  if (v.trim() === current) return;
  void sim.setOverride(reference, attr, v);
}

/** 値の変更の条件。属性は、値の欄と同じ表示名で示す。 */
function setText(label: string): string {
  const c = parseSimCondition(label);
  if (c?.kind !== "set") return label;
  const symbol = store.project?.sheets
    .flatMap((s) => Object.values(s.entities))
    .find((e): e is Extract<Entity, { kind: "symbol" }> => e.kind === "symbol" && shownReference(store.project, e) === c.reference);
  const key = attributeLabelKey(symbol && store.resolveInstance(symbol), c.attr);
  return `${c.reference}.${te(key) ? t(key) : c.attr}=${c.value}`;
}

/** 条件のチップの文字。 */
function chipLabel(c: SimConditionChip): string {
  const target = c.wire ? t("simulation.wire") : t("simulation.pinTarget", { reference: c.reference ?? "", pin: c.pin ?? "" });
  let text = c.kind === "set" ? setText(c.label) : c.label;
  if (c.kind === "short") text = t("simulation.shortChip", { net: target });
  else if (c.kind === "open") text = t("simulation.openChip", { label: target });
  else if (c.kind === "operate") text = t("simulation.operateChip", { reference: c.label });
  else if (c.kind === "open_switch") text = t("simulation.openSwitchChip", { reference: c.label });
  return c.missing ? `${text} (${t("simulation.missing")})` : text;
}

// 新しいケースの名前の頭を画面の言語に合わせる
watchEffect(() => {
  sim.caseNameBase = t("simulation.caseBase");
});

/** すべての値 (ネット電圧・部品電流) を開いているか。 */
const showAll = ref(false);

/** 選択中の電線・部品の値。 */
const selected = computed(() => {
  const load = sim.selectedLoad;
  if (!load) return null;
  const e = store.activeSheet?.entities[load.entity_id];
  let name = t("simulation.wire");
  if (e && e.kind === "symbol") {
    const def = store.resolveInstance(e);
    name = shownReference(store.project, e) || (def ? symbolName(def, locale.value) : t("simulation.unnamedPart"));
  } else if (e && e.kind === "cable" && e.reference) {
    // 区間ケーブルの負荷は、いちばん電流の大きい芯の値
    name = e.reference;
  }
  const text = formatProbe(load, t("simulation.none"));
  // 電流の値が無い負荷の計算上の電流は、0 A ではない
  return { load, name, text: sim.currentUnknown(load.entity_id) ? { ...text, amps: t("simulation.none") } : text };
});

async function add() {
  if (!draft.value.trim()) return;
  invalid.value = !(await sim.addCondition(draft.value));
  if (!invalid.value) draft.value = "";
}

/** 最後にクリックした行。 */
const picked = ref("");
function pick(r: SimRow) {
  picked.value = r.key;
  const sheet = sheetOf.value(r.entity_ids[0]);
  if (!sheet) return;
  if (sheet.id !== store.activeSheetId) store.activeSheetId = sheet.id;
  controller.reveal(r.entity_ids);
}

/** 行の対象とシンボルの定義。計算したときの図面のもの。 */
const targets = useAtRun(
  () => sim.result,
  () => sim.stale,
  () => {
    const entityOf = sheetOfEntity(toRaw(store.project)?.sheets ?? []);
    return new Map(
      rated.value.rows.map((r) => {
        const e = entityOf(r.entity_ids[0])?.entities[r.entity_ids[0]];
        return [r.key, { e, def: e?.kind === "symbol" ? store.resolveInstance(e) : undefined }] as const;
      }),
    );
  },
);
/** 部品の欄の文字。 */
function partName(r: SimRow): string {
  const { e, def } = targets.value.get(r.key) ?? {};
  if (e?.kind === "symbol" || r.symbolId) {
    return def ? symbolName(def, locale.value) : t("simulation.unnamedPart");
  }
  if (e?.kind === "wire") return e.net ? `${t("simulation.wire")} ${e.net}` : t("simulation.wire");
  if (e?.kind === "cable") return t("simulation.cable");
  return t("simulation.none");
}
/** 「-0.0 V」にしない。 */
const voltsText = (v: number | null) => (v === null ? null : `${(Math.abs(v) < 0.05 ? 0 : v).toFixed(1)} V`);
function ratingText(r: SimRow): string | null {
  if (r.rating === null) return null;
  const value = Number(r.rating.toPrecision(6));
  return r.ratingUnit === "V" ? t("simulation.ratingAtLeast", { volts: value }) : `${value} A`;
}
function cells(r: SimRow): (string | null)[] {
  return [voltsText(r.volts), r.amps === null ? null : formatAmps(r.amps), ratingText(r)];
}
/** 判定していない理由の文 (指摘がすでに理由を述べていれば空)。 */
function reasonText(r: SimRow): string {
  const reason = shownReason(r);
  return reason ? t("simulation.unjudged", { reason: t(`simulation.reasons.${reason}`) }) : "";
}
function groupText(g: UnevaluatedGroup): string {
  return t("simulation.unjudged", { reason: g.reason ? t(`simulation.reasons.${g.reason}`) : diagnosticTitle(g.code ?? "", t) });
}
</script>

<template>
  <div v-if="sim.panelOpen" class="panel simulation">
    <div class="head">
      <span class="title">{{ t("simulation.title") }}</span>
      <span v-if="sim.result && !noSource" class="chip">{{ t("simulation.source", { volts: sim.result.voltage }) }}</span>
      <input
        v-if="renaming !== null"
        ref="renameInput"
        v-model="renaming"
        :aria-label="t('simulation.renameCase')"
        :aria-invalid="renameRefused"
        class="case-rename"
        :class="{ invalid: renameRefused }"
        :title="renameRefused ? t('simulation.caseNameTaken') : ''"
        @input="renameRefused = false"
        @keydown.enter="!$event.isComposing && commitRename()"
        @keydown.esc="!$event.isComposing && cancelRename()"
      />
      <span v-else ref="caseList" class="cases" role="group" :aria-label="t('simulation.caseGroup')">
        <button class="case-chip" :class="{ on: !sim.selectedCase }" :aria-pressed="!sim.selectedCase" @click="chooseCase(null)">
          {{ t("simulation.normalCase") }}
        </button>
        <button
          v-for="c in sim.cases"
          :key="c.id"
          class="case-chip"
          :class="{ on: sim.selectedCase?.id === c.id }"
          :aria-pressed="sim.selectedCase?.id === c.id"
          :title="c.name"
          @click="chooseCase(c.id)"
        >{{ c.name }}</button>
      </span>
      <button class="icon" :title="t('simulation.newCase')" @click="sim.newCase()"><Plus :size="12" /></button>
      <button class="icon" :title="t('simulation.renameCase')" :disabled="!sim.selectedCase" @click="renaming = sim.selectedCase?.name ?? null"><Pencil :size="12" /></button>
      <button class="icon" :title="t('simulation.duplicateCase')" :disabled="!sim.selectedCase" @click="sim.duplicateCase()"><Copy :size="12" /></button>
      <button class="icon" :title="t('simulation.deleteCase')" :disabled="!sim.selectedCase" @click="sim.deleteCase()"><Trash2 :size="12" /></button>
      <span v-if="renameRefused" class="cond-error">{{ t("simulation.caseNameTaken") }}</span>
      <template v-if="sim.tab === 'drops'">
        <button
          v-for="kind in (['over', 'unevaluated'] as const).filter((k) => dropCounts[k])"
          :key="kind"
          class="badge"
          :class="[kind === 'over' ? 'error' : 'unevaluated', { off: hiddenDrops.has(kind), sel: !hiddenDrops.has(kind) }]"
          :aria-pressed="!hiddenDrops.has(kind)"
          :title="t('verification.filterHint')"
          @click="toggleDrops(kind)"
        >
          <component :is="kind === 'over' ? CircleX : CircleDashed" :size="10" />
          {{ kind === "over" ? t("simulation.drops.overBadge") : t("verification.unevaluated") }} {{ dropCounts[kind] }}
        </button>
      </template>
      <template v-for="j in sim.tab === 'drops' ? [] : JUDGEMENT_FILTERS" :key="j">
        <button
          v-if="counts[j]"
          class="badge"
          :class="[j, { off: hidden.has(j), sel: !hidden.has(j) }]"
          :aria-pressed="!hidden.has(j)"
          :title="t('verification.filterHint')"
          @click="toggleJudgement(j)"
        ><component :is="icons[j]" :size="10" />{{ judgementLabel(j) }} {{ counts[j] }}</button>
      </template>
      <button class="toggle" :class="{ on: sim.showOnDrawing }" :aria-pressed="sim.showOnDrawing" @click="sim.toggleShowOnDrawing()">
        <Layers :size="11" />{{ t("simulation.showOnDrawing") }}
      </button>
      <span v-if="sim.openSwitches.length" class="chip open">{{ t("simulation.open", { switches: sim.openSwitches.join(", ") }) }}</span>
      <span class="spacer" />
      <button class="rerun" :disabled="sim.running" @click="sim.run(store.activeSheetId)">{{ t("simulation.rerun") }}</button>
      <button class="close" :title="t('verification.close')" :aria-label="t('verification.close')" @click="sim.close()"><X :size="12" /></button>
    </div>
    <div class="conditions">
      <span class="cond-head">{{ t("simulation.conditions") }}</span>
      <span v-for="c in sim.conditions" :key="c.key" class="cond-chip" :class="[c.kind, { missing: c.missing }]">
        {{ chipLabel(c) }}
        <button class="cond-remove" :title="t('simulation.removeCondition')" @click="sim.removeCondition(c.key)"><X :size="10" /></button>
      </span>
      <span v-for="r in sim.result?.auto_operated ?? []" :key="'auto:' + r" class="cond-chip">
        {{ t("simulation.autoOperatedChip", { reference: r }) }}
      </span>
      <input
        v-model="draft"
        class="cond-input"
        :class="{ invalid }"
        :placeholder="t('simulation.conditionHintAll')"
        @input="invalid = false"
        @keydown.enter="!$event.isComposing && add()"
      />
      <button class="link" @click="add()">{{ t("simulation.addCondition") }}</button>
      <span v-if="invalid" class="cond-error">{{ t("simulation.conditionInvalidAll") }}</span>
      <span class="spacer" />
      <button v-if="sim.conditions.length" class="link muted" @click="sim.clearConditions()">{{ t("simulation.clearConditions") }}</button>
    </div>
    <SolveBand v-if="band" :kind="band.kind" :title="t(band.titleKey)" :text="band.textKey ? t(band.textKey, band.params ?? {}) : band.text">
      <button v-if="band.detail" :aria-expanded="showDetail" @click="showDetail = !showDetail">{{ t("verification.detail") }}</button>
      <button v-if="assumptions.length" :aria-expanded="showAssumptions" @click="showAssumptions = !showAssumptions">
        {{ t("verification.assumptions") }}
      </button>
    </SolveBand>
    <div v-if="showDetail && band?.detail" class="assumptions solver-output">{{ band.detail }}</div>
    <ul v-if="showAssumptions && assumptions.length" class="assumptions">
      <li v-for="(a, i) in assumptions" :key="i">{{ a }}</li>
    </ul>
    <SimUnstable v-if="sim.result && !sim.error && !sim.stale" />
    <div v-if="sim.result && !sim.error" class="view">
      <span class="muted">{{ t("simulation.view.label") }}</span>
      <select class="view-select" :aria-label="t('simulation.view.label')" :value="viewSheet?.id ?? ''" @change="chooseView">
        <option v-if="!sim.calcSheet" value="">{{ t("simulation.view.project") }}</option>
        <hr v-if="!sim.calcSheet" />
        <option v-for="s in sheets" :key="s.id" :value="s.id">{{ s.name }}</option>
      </select>
      <button
        v-for="tab in tabs"
        :key="tab.id"
        class="tab"
        :class="{ on: sim.tab === tab.id }"
        :aria-pressed="sim.tab === tab.id"
        @click="sim.showTab(tab.id)"
      >{{ t(`simulation.tabs.${tab.id}`) }}{{ tab.count === null ? "" : ` ${tab.count}` }}</button>
    </div>
    <div v-if="warnings.length" class="warnings">
      <button class="warnings-head" :aria-expanded="showWarnings" @click="showWarnings = !showWarnings">
        <component :is="showWarnings ? ChevronDown : ChevronRight" :size="11" />
        {{ t("simulation.warnings", { count: warnings.length }) }}
      </button>
      <template v-if="showWarnings">
        <div v-for="(w, i) in warnings" :key="i" class="warning-line">
          <span class="mark warning">{{ severityMark("warning") }}</span><span>{{ w }}</span>
        </div>
      </template>
    </div>
    <div v-if="unknownLoads && sim.tab === 'ratings'" class="unknown-loads">{{ t("simulation.unknownLoads", { count: unknownLoads }) }}</div>
    <div v-if="sim.error" class="no-result">{{ t("simulation.noResult") }}</div>
    <SimNotCalculated v-else-if="sim.result && sim.tab === 'skipped'" :parts="skipped" :sheet-column="!viewSheet" />
    <SimVoltageDrops v-else-if="sim.result && sim.tab === 'drops'" :loads="shownDrops" :sheet-column="!viewSheet" />
    <div v-else-if="sim.result" class="body">
      <div class="col results">
        <div v-if="!allRows.length" class="hint pad">{{ t("simulation.noDevices") }}</div>
        <table v-else class="tbl">
          <thead>
            <tr>
              <th class="mark-col" />
              <th>{{ t("simulation.columns.reference") }}</th>
              <th v-if="!viewSheet">{{ t("simulation.columns.sheet") }}</th>
              <th>{{ t("simulation.columns.part") }}</th>
              <th class="num">{{ t("simulation.voltages") }}</th>
              <th class="num">{{ t("simulation.current") }}</th>
              <th class="num">{{ t("simulation.columns.rating") }}</th>
              <th>{{ t("simulation.columns.judgement") }}</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="{ key, row: r, group } in items" :key="key">
              <tr v-if="group" class="group-row">
                <td class="mark-col"><span class="mark unevaluated"><CircleDashed :size="12" /></span></td>
                <td :colspan="viewSheet ? 6 : 7">
                  <button class="group-head" :aria-expanded="group.open" @click="toggleGroup(group.key)">
                    <component :is="group.open ? ChevronDown : ChevronRight" :size="11" />{{ groupText(group) }} ({{ group.count }})
                  </button>
                </td>
              </tr>
              <tr
                v-if="r"
                class="result-row"
                :class="{ sel: r.key === picked }"
                :data-judgement="r.judgement"
                tabindex="0"
                @click="pick(r)"
                @keydown.enter.prevent="pick(r)"
                @keydown.space.prevent="pick(r)"
              >
                <td class="mark-col">
                  <span v-if="rated.unstable.has(r.entity_ids[0])" class="mark warning"><TriangleAlert :size="12" /></span>
                  <span v-else-if="r.judgement !== 'ok'" class="mark" :class="r.judgement">
                    <component :is="icons[r.judgement]" :size="12" :aria-label="judgementLabel(r.judgement)" />
                  </span>
                </td>
                <td class="mono" :class="{ dim: !r.reference }">{{ r.reference || t("simulation.none") }}</td>
                <td v-if="!viewSheet" class="sheet-name" :title="sheetOf(r.entity_ids[0])?.name">{{ sheetOf(r.entity_ids[0])?.name }}</td>
                <td class="part">{{ partName(r) }}</td>
                <td v-for="(value, i) in cells(r)" :key="i" class="num mono" :class="{ dim: value === null }">{{ value ?? t("simulation.none") }}</td>
                <td class="verdict">
                  <span v-if="rated.unstable.has(r.entity_ids[0])" class="unstable-note">{{ t("simulation.unstable.row") }}</span>
                  <span v-else-if="r.judgement === 'ok'" class="ok-note">{{ t("simulation.withinRating") }}</span>
                  <span v-for="(f, i) in r.findings" :key="i" class="finding" :data-code="f.code">
                    <span class="summary">{{ diagnosticTitle(f.code, t) }}</span>
                    <span class="msg">{{ f.message }}</span>
                  </span>
                  <span v-if="reasonText(r)" class="msg">{{ reasonText(r) }}</span>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
        <div v-if="hiddenCount" class="hint pad">{{ t("verification.filterHidden", { count: hiddenCount }) }}</div>
      </div>
      <div class="col details left-border">
        <div class="col-head">{{ t("simulation.details") }}</div>
        <template v-if="selected">
          <div class="row">
            <span class="mono name">{{ selected.name }}</span>
            <span v-if="(selected.load.ratio ?? 0) > 1" class="badge error">{{ t("simulation.overBadge", { ratio: selected.text.ratio }) }}</span>
          </div>
          <div class="row"><span class="label">{{ t("simulation.current") }}</span><span class="spacer" /><span class="mono strong">{{ selected.text.amps }}</span></div>
          <div class="row"><span class="label">{{ t("simulation.voltages") }}</span><span class="spacer" /><span class="mono strong">{{ selected.text.volts }}</span></div>
          <div v-if="selected.text.limit" class="row">
            <span class="label">{{ t("simulation.limit") }}</span><span class="spacer" />
            <span class="mono strong">{{ selected.text.limit }} ({{ t("simulation.limitKinds." + selected.load.limit_kind) }})</span>
          </div>
          <div v-if="selected.text.ratio" class="row"><span class="label">{{ t("simulation.ratio") }}</span><span class="spacer" /><span class="mono strong">{{ selected.text.ratio }}</span></div>
        </template>
        <template v-if="valueRows.length">
          <div class="row value-head">
            <span class="attr">{{ t("simulation.values") }}</span>
            <span class="drawing">{{ t("simulation.drawingValue") }}</span>
            <span class="case-col">{{ t("simulation.caseValue") }}</span>
          </div>
          <div v-for="r in valueRows" :key="(selectedSymbol?.id ?? '') + r.attr" class="row">
            <!-- 条件の入力欄で使う属性の名前はツールチップに出す -->
            <span class="attr" :title="r.label">{{ r.label }}</span>
            <span class="mono drawing">{{ r.drawing }}</span>
            <input
              class="case-col case-value"
              :class="{ set: r.value !== '' }"
              :value="r.value"
              placeholder="—"
              @keydown.enter="($event.target as HTMLInputElement).blur()"
              @blur="setValue(r.attr, $event)"
            />
          </div>
        </template>
        <div v-if="!selected && !valueRows.length" class="hint">{{ t("simulation.selectHint") }}</div>
      </div>
    </div>
    <button v-if="sim.result && !sim.error" class="all-bar" @click="showAll = !showAll">
      <component :is="showAll ? ChevronDown : ChevronRight" :size="11" />
      {{ showAll ? t("simulation.hideAll") : t("simulation.showAll", { nets: sim.result.nets.length, parts: sim.result.components.length }) }}
    </button>
    <div v-if="showAll && sim.result && !sim.error" class="body all">
      <div class="col nets">
        <div class="col-head">{{ t("simulation.netVoltages") }}</div>
        <div v-for="n in sim.result.nets" :key="n.name" class="row">
          <span class="mono">{{ n.name }}</span>
          <span class="spacer" />
          <span class="mono strong">{{ formatNetVolts(n, t("simulation.none")) }}</span>
        </div>
      </div>
      <div class="col parts left-border">
        <div class="col-head">{{ t("simulation.componentCurrents") }}</div>
        <div v-for="c in sim.result.components" :key="c.entity_id" class="row">
          <span class="mono">{{ c.reference }}</span>
          <span class="spacer" />
          <span class="mono strong">{{ c.amps === null ? t("simulation.none") : `${c.amps.toFixed(3)} A` }}</span>
          <span v-if="c.watts !== null" class="mono dim">{{ c.watts.toFixed(2) }} W</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  container-type: inline-size;
  max-height: 320px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  background: var(--palette-bg);
  border-top: 1px solid var(--ribbon-line);
}
/* 閉じるボタンは右上に固定する。ほかの項目が2行に折り返しても動かない */
.head {
  position: relative;
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 10px;
  padding: 6px 34px 6px 10px;
  background: var(--palette-head);
}
.title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
/* ケースが多いときは2行分の高さでスクロールする */
.cases { display: inline-flex; flex-wrap: wrap; gap: 4px; min-width: 0; max-height: 46px; overflow-y: auto; }
.case-chip {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 10px;
  padding: 2px 8px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-muted);
  cursor: pointer;
}
.case-chip.on { background: var(--sel-blue); border-color: var(--acad-blue); color: var(--ui-text); font-weight: 600; }
.chip {
  font-family: var(--mono-font);
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-muted);
  background: var(--hover-bg);
  border-radius: 999px;
  padding: 1px 8px;
}
.chip.open { color: var(--warn-fg); background: var(--warn-bg); }
.badge { display: inline-flex; align-items: center; gap: 4px; border: none; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 8px; white-space: nowrap; cursor: pointer; }
span.badge { cursor: default; }
.badge.sel { outline: 1.5px solid currentColor; }
.badge.off { opacity: 0.4; }
.badge.over { color: var(--warn-fg); background: var(--warn-bg); }
.badge.error { color: var(--err-fg); background: var(--err-bg); }
.badge.warning { color: var(--warn-fg); background: var(--warn-bg); }
.badge.info { color: var(--info-fg); background: var(--info-bg); }
.spacer { flex: 1; }
.rerun, .link {
  border: none;
  background: transparent;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
.link.muted { color: var(--ui-muted); font-weight: normal; }
.close { position: absolute; top: 8px; right: 10px; border: none; background: transparent; color: var(--ui-muted); display: flex; cursor: pointer; }
.conditions {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-bottom: 1px solid var(--ribbon-line);
  flex-wrap: wrap;
}
.cond-head { font-size: 10px; font-weight: 600; color: var(--ui-muted); }
.cond-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: var(--mono-font);
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
  background: var(--hover-bg);
  border-radius: 999px;
  padding: 1px 6px 1px 8px;
}
.cond-chip.short { color: var(--err-fg); background: var(--err-bg); }
.cond-chip.open, .cond-chip.open_switch { color: var(--warn-fg); background: var(--warn-bg); }
.cond-chip.missing { color: var(--ui-muted); background: var(--hover-bg); opacity: 0.7; }
.case-rename {
  font-size: 10px;
  font-weight: 600;
  padding: 1px 6px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-text);
  max-width: 160px;
}
.case-rename.invalid { border-color: var(--err-fg); }
.icon { border: none; background: transparent; color: var(--ui-muted); display: flex; padding: 2px; cursor: pointer; }
.icon:disabled { opacity: 0.35; cursor: default; }
.value-head { padding-top: 6px; font-size: 9px; color: var(--ui-muted); }
.attr { flex: none; width: 90px; font-size: 10px; }
.value-head .attr { font-size: 10px; font-weight: 600; }
.drawing { flex: 1; font-size: 10px; color: var(--ui-muted); }
.case-col { flex: none; width: 90px; }
.case-value {
  font-family: var(--mono-font);
  font-size: 10px;
  padding: 1px 6px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-text);
}
.case-value.set { border-color: var(--acad-blue); }
.cond-remove { border: none; background: transparent; color: var(--ui-muted); display: flex; padding: 0; cursor: pointer; }
.cond-input {
  width: 240px;
  font-size: 10px;
  padding: 2px 6px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-text);
}
.cond-input.invalid { border-color: var(--err-fg); }
.cond-error { font-size: 10px; color: var(--err-fg); }
.no-result { padding: 10px 12px; font-size: 11px; color: var(--ui-muted); }
.assumptions, .warnings { flex: none; max-height: 80px; overflow-y: auto; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; color: var(--ui-muted); }
.assumptions { margin: 0; padding: 4px 10px 4px 26px; }
.solver-output { padding-left: 10px; font-family: var(--mono-font); white-space: pre-wrap; }
.warnings { padding: 3px 10px; }
.warnings-head { display: flex; align-items: center; gap: 6px; border: none; background: transparent; padding: 0; font-size: 10px; font-weight: 600; color: var(--warn-fg); cursor: pointer; }
.warning-line { display: flex; gap: 6px; }
.badge.unevaluated { color: var(--ui-muted); background: var(--off-bg); }
.unknown-loads { flex: none; padding: 3px 10px; font-size: 10px; color: var(--ui-muted); background: var(--off-bg); border-bottom: 1px solid var(--ribbon-line); }
.body { display: flex; overflow-y: auto; }
/* 表は見出しと3行分より小さくしない (収まらないときはパネルがスクロールする)。表と詳細は別々にスクロールし、表の見出しと詳細は隠れない */
.body:not(.all) { min-height: 88px; overflow: hidden; }
.col { padding: 6px 10px; display: flex; flex-direction: column; gap: 3px; }
.col.nets { flex: none; width: 210px; }
.col.parts { flex: none; width: 230px; }
.col.results { flex: 1 1 0; padding: 0; gap: 0; min-width: 0; overflow: auto; }
.col.details { flex: none; width: 260px; overflow-y: auto; }
/* 幅が足りないときは詳細を表の下に回し、まとめてスクロールする */
@container (max-width: 700px) {
  .body:not(.all) { flex-wrap: wrap; align-content: flex-start; overflow: auto; }
  .col.results { flex: 1 0 100%; min-width: min-content; overflow: visible; }
  .col.details { flex: 1 0 100%; width: auto; overflow: visible; }
  .col.details.left-border { border-left: none; }
}
.toggle {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
  color: var(--ui-muted);
  background: var(--hover-bg);
}
.toggle.on { color: var(--acad-blue); background: var(--info-bg); }
.name { font-size: 12px; font-weight: 600; }
.label { font-size: 10px; color: var(--ui-muted); }
.hint { font-size: 10px; color: var(--ui-muted); }
.all-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  border: none;
  border-top: 1px solid var(--ribbon-line);
  background: transparent;
  padding: 4px 10px;
  font-size: 10px;
  font-weight: 600;
  color: var(--acad-blue);
  cursor: pointer;
  text-align: left;
}
.body.all { border-top: 1px solid var(--ribbon-line); }
.col.left-border { border-left: 1px solid var(--ribbon-line); }
.view { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 4px 10px; border-bottom: 1px solid var(--ribbon-line); }
.muted { font-size: 10px; color: var(--ui-muted); }
.view-select { width: 170px; font-size: 10px; padding: 1px 4px; border: 1px solid var(--ribbon-line); border-radius: 3px; background: var(--input-bg); color: var(--ui-text); }
.tab { font-size: 10px; padding: 2px 8px; border: 1px solid var(--ribbon-line); border-radius: 999px; background: var(--input-bg); color: var(--ui-muted); cursor: pointer; }
.tab.on { background: var(--sel-blue); border-color: var(--acad-blue); color: var(--ui-text); font-weight: 600; }
.sheet-name { max-width: 92px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.unstable-note { color: var(--warn-fg); }
.col-head { font-size: 10px; font-weight: 600; color: var(--ui-muted); }
.pad { padding: 0 10px 3px; }
.ok-note { font-size: 10px; color: var(--ok-fg); }
.row { display: flex; align-items: center; gap: 8px; }
.mono { font-family: var(--mono-font); font-size: 11px; color: var(--ui-text); }
.mono.strong { font-weight: 600; }
.mono.dim { color: var(--ui-muted); font-size: 10px; }
.tbl { width: 100%; border-collapse: collapse; font-size: 11px; color: var(--ui-text); background: var(--card-bg); }
.tbl th {
  position: sticky;
  top: 0;
  padding: 3px 8px;
  text-align: left;
  white-space: nowrap;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
  background: var(--input-bg);
  border-bottom: 1px solid var(--ribbon-line);
}
.tbl td { padding: 3px 8px; vertical-align: top; border-bottom: 1px solid var(--ribbon-line); }
.tbl th.num, .tbl td.num { text-align: right; white-space: nowrap; }
.tbl .part { min-width: 84px; }
.tbl .mark-col { width: 14px; padding-right: 0; }
.tbl td.mono.dim { color: var(--ui-muted); }
.result-row { cursor: pointer; }
.result-row:hover { background: var(--hover-bg); }
.result-row.sel { background: var(--sel-blue); }
.group-head { display: flex; align-items: center; gap: 4px; width: 100%; padding: 0; border: none; background: transparent; font-size: 11px; color: var(--ui-muted); text-align: left; cursor: pointer; }
.group-row:hover { background: var(--hover-bg); }
.verdict { min-width: 160px; overflow-wrap: anywhere; }
.finding { display: block; }
.mark { display: inline-flex; }
.mark.over, .mark.warning { color: var(--warn-fg); }
.mark.error { color: var(--err-fg); }
.mark.info { color: var(--info-fg); }
.mark.unevaluated { color: var(--off-fg); }
.warning-line .mark { font-size: 11px; font-weight: 600; }
.summary { font-weight: 600; margin-right: 8px; }
.msg { color: var(--ui-muted); }
</style>
