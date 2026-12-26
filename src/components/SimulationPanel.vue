<script setup lang="ts">
// シミュレーション結果パネル (デザイン: MadakeCAD.pen「シミュレーション結果パネル」)。
// 見出し: 定格超過の件数と「図面に重ねる」。条件バー: 置き換え・操作・開路・短絡のチップと入力。計算状態の帯と注意。
// 本体: 定格超過 (重さで絞り込み、行クリックで選択+ズーム) と選択中の詳細。下端: すべての値 (ネット電圧・部品電流) の折りたたみ。
import { ChevronDown, ChevronRight, CircleDashed, Copy, Layers, Pencil, Plus, Trash2, X } from "lucide-vue-next";
import { computed, inject, ref, watch, watchEffect } from "vue";
import { useI18n } from "vue-i18n";
import type { SimFinding } from "../ipc";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore, type SimConditionChip } from "../stores/simulation";
import { formatProbe } from "../canvas/simOverlay";
import { roleAttributes } from "../canvas/simCaseView";
import { symbolName } from "../canvas/symbolLibrary";
import { useSeverityFilter } from "../composables/severityFilter";
import { classOf, FINDING_CLASSES } from "../stores/severity";
import { diagnosticTitle, severityMark } from "./diagnosticText";
import SolveBand from "./SolveBand.vue";
import { simulationBand } from "./solveBand";

const sim = useSimulationStore();
const store = useDocumentStore();
const { t, locale } = useI18n();
const controller = inject<EditorController>("controller")!;

const draft = ref("");
const invalid = ref(false);

/** 定格超過の絞り込み。計算し直すと解除する。 */
const { hidden, toggleSeverity, rows: visibleFindings, hiddenCount } = useSeverityFilter(
  () => sim.findings,
  () => sim.result,
);

const band = computed(() =>
  simulationBand({
    error: sim.error,
    stale: sim.stale,
    hasResult: sim.result !== null,
    sheetName: store.project?.sheets.find((s) => s.id === sim.sheetId)?.name ?? "",
    ranAt: sim.ranAt,
  }),
);
/** 「計算の前提」と「注意」の開閉。注意は3行までなら最初から開く。 */
const showAssumptions = ref(false);
const showWarnings = ref(false);
const assumptions = computed(() => sim.result?.assumptions ?? []);
const warnings = computed(() => sim.result?.warnings ?? []);
watch(
  () => sim.result,
  () => {
    showAssumptions.value = false;
    showWarnings.value = warnings.value.length <= 3;
  },
  { immediate: true },
);
/** 定格超過なしと言えるか (情報だけなら言える)。 */
const noOverRating = computed(() => sim.counts.error + sim.counts.warning + sim.counts.unevaluated === 0);

/** ケースの名前の変更中の文字 (null = 変更していない) と、断られたときの印。 */
const renaming = ref<string | null>(null);
const renameRefused = ref(false);
async function commitRename() {
  if (renaming.value === null) return;
  const ok = await sim.renameCase(renaming.value);
  renameRefused.value = !ok;
  if (ok) renaming.value = null;
}
function onCaseSelect(e: Event) {
  const v = (e.target as HTMLSelectElement).value;
  renaming.value = null;
  sim.selectCase(v === "" ? null : v);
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
  const caseAttrs = sim.selectedCase?.overrides[e.reference] ?? {};
  return roleAttributes(store.resolveInstance(e)).map((attr) => ({
    attr,
    drawing: e.attrs[attr] ?? "—",
    value: caseAttrs[attr] ?? "",
  }));
});
function setValue(attr: string, ev: Event) {
  const e = selectedSymbol.value;
  if (!e || !e.reference) return;
  const v = (ev.target as HTMLInputElement).value;
  const current = sim.selectedCase?.overrides[e.reference]?.[attr] ?? "";
  if (v.trim() === current) return;
  void sim.setOverride(e.reference, attr, v);
}

/** 条件のチップの文字。 */
function chipLabel(c: SimConditionChip): string {
  const target = c.wire ? t("simulation.wire") : t("simulation.pinTarget", { reference: c.reference ?? "", pin: c.pin ?? "" });
  let text = c.label;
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
    name = e.reference || (def ? symbolName(def, locale.value) : t("simulation.unnamedPart"));
  } else if (e && e.kind === "cable" && e.reference) {
    // 区間ケーブルの負荷は、いちばん電流の大きい芯の値
    name = e.reference;
  }
  return { load, name, text: formatProbe(load) };
});

function volts(n: { volts_min: number; volts_max: number }): string {
  if (Math.abs(n.volts_max - n.volts_min) < 0.005) return `${n.volts_max.toFixed(2)} V`;
  return `${n.volts_min.toFixed(2)} 〜 ${n.volts_max.toFixed(2)} V`;
}

async function add() {
  if (!draft.value.trim()) return;
  invalid.value = !(await sim.addCondition(draft.value));
  if (!invalid.value) draft.value = "";
}

function pick(f: SimFinding) {
  if (sim.sheetId && sim.sheetId !== store.activeSheetId) store.activeSheetId = sim.sheetId;
  controller.reveal(f.entity_ids);
}
</script>

<template>
  <div v-if="sim.panelOpen" class="panel simulation">
    <div class="head">
      <span class="title">{{ t("simulation.title") }}</span>
      <span v-if="sim.result" class="chip">{{ t("simulation.source", { volts: sim.result.voltage }) }}</span>
      <input
        v-if="renaming !== null"
        v-model="renaming"
        class="case-rename"
        :class="{ invalid: renameRefused }"
        :title="renameRefused ? t('simulation.caseNameTaken') : ''"
        @input="renameRefused = false"
        @keydown.enter="commitRename()"
        @keydown.esc="renaming = null"
      />
      <select v-else class="case-select" :value="sim.selectedCase?.id ?? ''" @change="onCaseSelect">
        <option value="">{{ t("simulation.normalCase") }}</option>
        <option v-for="c in sim.cases" :key="c.id" :value="c.id">{{ c.name }}</option>
      </select>
      <button class="icon" :title="t('simulation.newCase')" @click="sim.newCase()"><Plus :size="12" /></button>
      <button class="icon" :title="t('simulation.renameCase')" :disabled="!sim.selectedCase" @click="renaming = sim.selectedCase?.name ?? null"><Pencil :size="12" /></button>
      <button class="icon" :title="t('simulation.duplicateCase')" :disabled="!sim.selectedCase" @click="sim.duplicateCase()"><Copy :size="12" /></button>
      <button class="icon" :title="t('simulation.deleteCase')" :disabled="!sim.selectedCase" @click="sim.deleteCase()"><Trash2 :size="12" /></button>
      <span v-if="renameRefused" class="cond-error">{{ t("simulation.caseNameTaken") }}</span>
      <span v-if="sim.counts.error" class="badge error">✗ {{ sim.counts.error }}</span>
      <span v-if="sim.counts.warning" class="badge warning">⚠ {{ sim.counts.warning }}</span>
      <span v-if="sim.counts.info" class="badge info">ℹ {{ sim.counts.info }}</span>
      <span v-if="sim.counts.unevaluated" class="badge unevaluated">{{ t("verification.unevaluated") }} {{ sim.counts.unevaluated }}</span>
      <button class="toggle" :class="{ on: sim.showOnDrawing }" @click="sim.toggleShowOnDrawing()">
        <Layers :size="11" />{{ t("simulation.showOnDrawing") }}
      </button>
      <span v-if="sim.openSwitches.length" class="chip open">{{ t("simulation.open", { switches: sim.openSwitches.join(", ") }) }}</span>
      <span class="spacer" />
      <button class="rerun" :disabled="sim.running" @click="sim.run(store.activeSheetId)">{{ t("simulation.rerun") }}</button>
      <button class="close" @click="sim.close()"><X :size="12" /></button>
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
        @keydown.enter="add()"
      />
      <button class="link" @click="add()">{{ t("simulation.addCondition") }}</button>
      <span v-if="invalid" class="cond-error">{{ t("simulation.conditionInvalidAll") }}</span>
      <span class="spacer" />
      <button v-if="sim.conditions.length" class="link muted" @click="sim.clearConditions()">{{ t("simulation.clearConditions") }}</button>
    </div>
    <SolveBand v-if="band" :kind="band.kind" :title="t(band.titleKey)" :text="band.textKey ? t(band.textKey, band.params ?? {}) : band.text">
      <button v-if="assumptions.length" :aria-expanded="showAssumptions" @click="showAssumptions = !showAssumptions">
        {{ t("verification.assumptions") }}
      </button>
    </SolveBand>
    <ul v-if="showAssumptions && assumptions.length" class="assumptions">
      <li v-for="(a, i) in assumptions" :key="i">{{ a }}</li>
    </ul>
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
    <div v-if="sim.error" class="no-result">{{ t("simulation.noResult") }}</div>
    <div v-else-if="sim.result" class="body">
      <div class="col findings">
        <div class="col-head pad">
          {{ t("simulation.findings") }}
          <button
            v-for="sv in FINDING_CLASSES"
            :key="sv"
            class="filter"
            :class="[sv, { off: hidden.has(sv) }]"
            @click="toggleSeverity(sv)"
          >{{ sv === "unevaluated" ? t("verification.unevaluated") : severityMark(sv) }} {{ sim.counts[sv] }}</button>
        </div>
        <div v-if="noOverRating" class="ok-note pad">{{ t("simulation.noFindings") }}</div>
        <button v-for="(f, i) in visibleFindings" :key="f.code + ':' + f.reference + ':' + f.entity_ids.join(',') + ':' + i" class="finding" :data-code="f.code" @click="pick(f)">
          <span class="mark" :class="classOf(f)">
            <CircleDashed v-if="classOf(f) === 'unevaluated'" :size="12" :aria-label="t('verification.unevaluated')" />
            <template v-else>{{ severityMark(f.severity) }}</template>
          </span>
          <span class="summary">{{ diagnosticTitle(f.code, t) }}</span>
          <span class="msg">{{ f.message }}</span>
        </button>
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
            <span class="mono attr">{{ r.attr }}</span>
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
          <span class="mono strong">{{ volts(n) }}</span>
        </div>
      </div>
      <div class="col parts left-border">
        <div class="col-head">{{ t("simulation.componentCurrents") }}</div>
        <div v-for="c in sim.result.components" :key="c.entity_id" class="row">
          <span class="mono">{{ c.reference }}</span>
          <span class="spacer" />
          <span class="mono strong">{{ c.amps.toFixed(3) }} A</span>
          <span class="mono dim">{{ c.watts.toFixed(2) }} W</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  max-height: 320px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  background: var(--palette-bg);
  border-top: 1px solid var(--ribbon-line);
}
.head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  background: var(--palette-head);
}
.title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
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
.badge { font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 8px; }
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
.close { border: none; background: transparent; color: var(--ui-muted); display: flex; cursor: pointer; }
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
.case-select, .case-rename {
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
.warnings { padding: 3px 10px; }
.warnings-head { display: flex; align-items: center; gap: 6px; border: none; background: transparent; padding: 0; font-size: 10px; font-weight: 600; color: var(--warn-fg); cursor: pointer; }
.warning-line { display: flex; gap: 6px; }
.badge.unevaluated, .filter.unevaluated { color: var(--ui-muted); background: var(--off-bg); }
.mark.unevaluated { display: inline-flex; color: var(--off-fg); }
.body { display: flex; overflow-y: auto; }
/* 指摘の一覧は見出しと3行分より小さくしない (収まらないときはパネルがスクロールする) */
.body:not(.all) { min-height: 88px; }
.col { padding: 6px 10px; display: flex; flex-direction: column; gap: 3px; }
.col.nets { flex: none; width: 210px; }
.col.parts { flex: none; width: 230px; }
.col.findings { flex: 1; padding: 6px 0; gap: 0; min-width: 0; }
.col.details { flex: none; width: 300px; }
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
.filter { border: none; border-radius: 999px; padding: 0 6px; margin-left: 6px; font-size: 9px; font-weight: 600; cursor: pointer; }
.filter.error { color: var(--err-fg); background: var(--err-bg); }
.filter.warning { color: var(--warn-fg); background: var(--warn-bg); }
.filter.info { color: var(--info-fg); background: var(--info-bg); }
.filter.off { opacity: 0.4; }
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
.col-head { font-size: 10px; font-weight: 600; color: var(--ui-muted); }
.pad { padding: 0 10px 3px; }
.ok-note { font-size: 10px; color: var(--ok-fg); }
.row { display: flex; align-items: center; gap: 8px; }
.mono { font-family: var(--mono-font); font-size: 11px; color: var(--ui-text); }
.mono.strong { font-weight: 600; }
.mono.dim { color: var(--ui-muted); font-size: 10px; }
.finding {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 3px 10px;
  cursor: pointer;
}
.finding:hover { background: var(--hover-bg); }
.mark { font-size: 11px; font-weight: 600; }
.mark.error { color: var(--err-fg); }
.mark.warning { color: var(--warn-fg); }
.mark.info { color: var(--info-fg); }
.summary { font-size: 11px; font-weight: 600; color: var(--ui-text); flex: none; }
.msg { font-size: 11px; color: var(--ui-muted); }
</style>
