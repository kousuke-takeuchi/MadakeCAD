<script setup lang="ts">
import { useConnectionsStore } from "../stores/connections";
import { useDeviceReferenceStore } from "../stores/deviceReference";
// 検証結果パネル (デザイン: design/opendesign/screens/06-results.html)。
// 見出し: 区分の件数 (押すと絞り込み)、シートの絞り込み、再検証。状態の帯の下に「区分・シートと位置・内容」の一覧。
// 行クリックで該当エンティティを選択+ズームする。
import { CircleDashed, CircleX, Info, TriangleAlert, X } from "lucide-vue-next";
import { computed, inject, ref, shallowRef, toRaw, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { useVerificationStore } from "../stores/verification";
import { useAtRun } from "../composables/atRun";
import { useSeverityFilter } from "../composables/severityFilter";
import { classOf, countClasses, FINDING_CLASSES, type FindingClass } from "../stores/severity";
import { diagnosticTitle } from "./diagnosticText";
import { findingRows, onSheet, findingAction, type FindingRow } from "./resultTables";
import SolveBand from "./SolveBand.vue";
import { verificationBand } from "./solveBand";

const verification = useVerificationStore();
const store = useDocumentStore();
const { t } = useI18n();
const controller = inject<EditorController>("controller")!;

const icons = { error: CircleX, warning: TriangleAlert, info: Info, unevaluated: CircleDashed };
function classLabel(c: FindingClass): string {
  return c === "unevaluated" ? t("verification.unevaluated") : t(`verification.severity.${c}`);
}

/** 全部の行 (問題を先に)。位置は検証したときの図面のもの。 */
const allRows = useAtRun(
  () => verification.diagnostics,
  () => verification.stale,
  () => findingRows(toRaw(verification.diagnostics), toRaw(store.project)),
);
/** シートの絞り込みを通った行。件数の印はこの中を数える。 */
const shown = computed(() => onSheet(allRows.value, verification.shownSheet));
const counts = computed(() => countClasses(shown.value));
/** 件数の印を押すと、その重さの行を隠す。再検証すると解除する。 */
const { hidden, toggleSeverity, rows, hiddenCount } = useSeverityFilter(
  () => shown.value,
  () => verification.diagnostics,
);

/** 回路計算が失敗したときに、回路計算で評価していないことを知らせる行。 */
const notByCircuit = computed(() => {
  if (verification.solve?.state !== "failed" || verification.stale) return "";
  if (verification.partial) return t("verification.notByCircuitPartial");
  const count = verification.checks?.electrical;
  return count ? t("verification.notByCircuit", { count }) : t("verification.notByCircuitAll");
});

/** 最後にクリックした行。 */
const picked = shallowRef<FindingRow | null>(null);

function onSheetSelect(e: Event) {
  void verification.filterSheet((e.target as HTMLSelectElement).value || null);
}

const band = computed(() => verificationBand(verification));
/** 帯の下の「計算の前提」と「詳細」。新しい結果では閉じる。 */
const showAssumptions = ref(false);
const showDetail = ref(false);
watch(
  () => verification.diagnostics,
  () => {
    showAssumptions.value = false;
    showDetail.value = false;
  },
);

function pick(r: FindingRow) {
  picked.value = r;
  const { dialog, sheetId } = findingAction(r, verification.shownSheet, store.project);
  if (dialog === "orphans") void useConnectionsStore().openOrphans();
  if (dialog === "order") void useConnectionsStore().openFinding(r.diagnostic.sheet_id, r.diagnostic.entity_ids);
  if (!sheetId) return;
  if (sheetId !== store.activeSheetId) store.activeSheetId = sheetId;
  // 参照記号の重複は1つのシンボルを選び、プロパティの参照記号の欄へ移る (画面32)
  if (r.diagnostic.code === "device.tag_duplicate") {
    const shown = store.activeSheet?.entities ?? {};
    controller.reveal(r.diagnostic.entity_ids.filter((id) => id in shown).slice(0, 1));
    useDeviceReferenceStore().focusReference();
    return;
  }
  controller.reveal(r.diagnostic.entity_ids);
}
</script>

<template>
  <div v-if="verification.panelOpen" class="panel verification">
    <div class="head">
      <span class="title">{{ t("verification.title") }}</span>
      <template v-for="sv in FINDING_CLASSES" :key="sv">
        <button
          v-if="counts[sv]"
          class="badge"
          :class="[sv, { off: hidden.has(sv), sel: !hidden.has(sv) }]"
          :aria-pressed="!hidden.has(sv)"
          :title="t('verification.filterHint')"
          @click="toggleSeverity(sv)"
        ><component :is="icons[sv]" :size="10" />{{ classLabel(sv) }} {{ counts[sv] }}</button>
      </template>
      <span class="spacer" />
      <select
        v-if="verification.solve && store.project"
        class="sheet-filter"
        :value="verification.shownSheet ?? ''"
        :disabled="verification.running"
        :aria-label="t('verification.sheetFilter')"
        @change="onSheetSelect"
      >
        <option value="">{{ t("verification.allSheets") }}</option>
        <option v-for="(s, i) in store.project.sheets" :key="s.id" :value="s.id">{{ i + 1 }}. {{ s.name }}</option>
      </select>
      <button class="rerun" :disabled="verification.running" @click="verification.run(null)">
        {{ t(verification.stale ? "verification.runCheck" : "verification.rerun") }}
      </button>
      <button class="close" :title="t('verification.close')" :aria-label="t('verification.close')" @click="verification.close()"><X :size="12" /></button>
    </div>
    <SolveBand v-if="band" :kind="band.kind" :title="t(band.titleKey)" :text="band.textKey ? t(band.textKey, band.params ?? {}) : band.text">
      <button v-if="band.detail" :aria-expanded="showDetail" @click="showDetail = !showDetail">{{ t("verification.detail") }}</button>
      <button v-if="verification.assumptions.length" :aria-expanded="showAssumptions" @click="showAssumptions = !showAssumptions">
        {{ t("verification.assumptions") }}
      </button>
    </SolveBand>
    <div class="rows">
      <div v-if="showDetail && band?.detail" class="note mono">{{ band.detail }}</div>
      <ul v-if="showAssumptions && verification.assumptions.length" class="note">
        <li v-for="(a, i) in verification.assumptions" :key="i">{{ a }}</li>
      </ul>
      <div v-if="rows.length || notByCircuit" class="cols">
        <span class="mark" />
        <span class="where">{{ t("verification.columns.where") }}</span>
        <span>{{ t("verification.columns.content") }}</span>
      </div>
      <button v-for="(r, i) in rows" :key="i" class="row" :class="{ sel: r === picked }" :data-code="r.code" @click="pick(r)">
        <span class="mark" :class="classOf(r)">
          <component :is="icons[classOf(r)]" :size="12" :aria-label="classLabel(classOf(r))" />
        </span>
        <span class="where" :title="r.sheetNames">{{ r.place ?? t("verification.wholeDrawing") }}</span>
        <span class="content">
          <span class="summary">{{ diagnosticTitle(r.code, t) }}</span>
          <span class="msg">{{ r.diagnostic.message }}</span>
        </span>
      </button>
      <div v-if="notByCircuit" class="row static">
        <span class="mark unevaluated"><CircleDashed :size="12" :aria-label="t('verification.unevaluated')" /></span>
        <span class="where">{{ t("verification.wholeDrawing") }}</span>
        <span class="content"><span class="msg">{{ notByCircuit }}</span></span>
      </div>
      <div v-if="hiddenCount" class="hidden-note">{{ t("verification.filterHidden", { count: hiddenCount }) }}</div>
      <div v-if="!shown.length && verification.diagnostics.length" class="hidden-note">{{ t("verification.noneOnSheet") }}</div>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  max-height: 200px;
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
.title {
  font-size: 11px;
  font-weight: 600;
  color: var(--ui-text);
}
.badge {
  font-size: 10px;
  font-weight: 600;
  border: none;
  border-radius: 999px;
  padding: 1px 8px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}
.badge.sel { outline: 1.5px solid currentColor; }
.badge.off { opacity: 0.4; }
.badge.error { color: var(--err-fg); background: var(--err-bg); }
.badge.warning { color: var(--warn-fg); background: var(--warn-bg); }
.badge.info { color: var(--info-fg); background: var(--info-bg); }
.badge.unevaluated { color: var(--ui-muted); background: var(--off-bg); }
.note { margin: 0; padding: 4px 10px; font-size: 10px; color: var(--ui-muted); border-bottom: 1px solid var(--ribbon-line); }
ul.note { padding-left: 26px; }
.note.mono { font-family: var(--mono-font); white-space: pre-wrap; }
.spacer { flex: 1; }
.sheet-filter {
  max-width: 180px;
  font-size: 10px;
  padding: 1px 6px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-text);
}
.rerun {
  border: none;
  background: transparent;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
.close {
  position: absolute;
  top: 8px;
  right: 10px;
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
}
.rows { min-height: 0; overflow-y: auto; }
.cols, .row { display: flex; align-items: flex-start; gap: 8px; width: 100%; padding: 4px 10px; border: none; border-bottom: 1px solid var(--ribbon-line); text-align: left; }
.cols {
  position: sticky;
  top: 0;
  padding-block: 3px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
  background: var(--input-bg);
}
.row { background: transparent; cursor: pointer; }
.row:hover { background: var(--hover-bg); }
.row.sel { background: var(--sel-blue); }
.row.static { cursor: default; }
.row.static:hover { background: transparent; }
.mark { flex: none; width: 14px; display: inline-flex; padding-top: 1px; }
.mark.error { color: var(--err-fg); }
.mark.warning { color: var(--warn-fg); }
.mark.info { color: var(--info-fg); }
.mark.unevaluated { color: var(--off-fg); }
.where { flex: none; width: 96px; }
.row .where { font-family: var(--mono-font); font-size: 10px; color: var(--ui-muted); padding-top: 1px; }
.content { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; column-gap: 8px; }
.summary { font-size: 11px; font-weight: 600; color: var(--ui-text); }
.msg { font-size: 11px; color: var(--ui-muted); overflow-wrap: anywhere; }
.hidden-note { padding: 4px 10px; font-size: 10px; color: var(--ui-muted); }
</style>
