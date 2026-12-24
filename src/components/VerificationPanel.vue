<script setup lang="ts">
// 検証結果パネル (デザイン: MadakeCAD.pen「検証結果パネル」)。
// 作図領域下部にドッキングし、行クリックで該当エンティティを選択+ズームする。
import { X } from "lucide-vue-next";
import { inject } from "vue";
import { useI18n } from "vue-i18n";
import type { Diagnostic } from "../ipc";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { useVerificationStore } from "../stores/verification";
import { useSeverityFilter } from "../composables/severityFilter";
import { severityOf, type Severity } from "../stores/severity";
import { diagnosticTitle, severityMark } from "./diagnosticText";

const verification = useVerificationStore();
const store = useDocumentStore();
const { t } = useI18n();
const controller = inject<EditorController>("controller")!;

const severities: Severity[] = ["error", "warning", "info"];
/** 件数の印を押すと、その重さの行を隠す。再検証すると解除する。 */
const { hidden, toggleSeverity, rows, hiddenCount } = useSeverityFilter(
  () => verification.diagnostics,
  () => verification.diagnostics,
);

/** 開いていないシートの指摘には、シート名を添える。 */
function otherSheetName(d: Diagnostic): string {
  if (d.sheet_id === store.activeSheet?.id) return "";
  return store.project?.sheets.find((s) => s.id === d.sheet_id)?.name ?? "";
}

function pick(d: Diagnostic) {
  if (d.sheet_id !== store.activeSheetId) store.activeSheetId = d.sheet_id;
  controller.reveal(d.entity_ids);
}
</script>

<template>
  <div v-if="verification.panelOpen" class="panel">
    <div class="head">
      <span class="title">{{ t("verification.title") }}</span>
      <template v-for="sv in severities" :key="sv">
        <button
          v-if="verification.counts[sv]"
          class="badge"
          :class="[sv, { off: hidden.has(sv) }]"
          :aria-pressed="!hidden.has(sv)"
          :title="t('verification.filterHint')"
          @click="toggleSeverity(sv)"
        >{{ severityMark(sv) }} {{ verification.counts[sv] }}</button>
      </template>
      <span v-if="verification.diagnostics.length === 0" class="ok-note">{{ t("verification.ok") }}</span>
      <span class="spacer" />
      <button class="rerun" @click="verification.run(null)">{{ t("verification.rerun") }}</button>
      <button class="close" @click="verification.close()"><X :size="12" /></button>
    </div>
    <div class="rows">
      <button v-for="(d, i) in rows" :key="i" class="row" :data-code="d.code" @click="pick(d)">
        <span class="mark" :class="severityOf(d.severity)">{{ severityMark(d.severity) }}</span>
        <span class="summary">{{ diagnosticTitle(d.code, t) }}</span>
        <span class="msg">{{ d.message }}</span>
        <span v-if="otherSheetName(d)" class="sheet">{{ otherSheetName(d) }}</span>
      </button>
      <div v-if="hiddenCount" class="hidden-note">{{ t("verification.filterHidden", { count: hiddenCount }) }}</div>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  max-height: 180px;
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
}
.badge.off { opacity: 0.4; }
.badge.error { color: var(--err-fg); background: var(--err-bg); }
.badge.warning { color: var(--warn-fg); background: var(--warn-bg); }
.badge.info { color: var(--info-fg); background: var(--info-bg); }
.ok-note { font-size: 10px; color: var(--ok-fg); }
.spacer { flex: 1; }
.rerun {
  border: none;
  background: transparent;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
.close {
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
}
.rows { overflow-y: auto; padding: 4px 0; }
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 4px 10px;
  cursor: pointer;
}
.row:hover { background: var(--hover-bg); }
.mark { font-size: 11px; font-weight: 600; }
.mark.error { color: var(--err-fg); }
.mark.warning { color: var(--warn-fg); }
.mark.info { color: var(--info-fg); }
.summary { font-size: 11px; font-weight: 600; color: var(--ui-text); flex: none; }
.msg { font-size: 11px; color: var(--ui-muted); }
.hidden-note { padding: 4px 10px; font-size: 10px; color: var(--ui-muted); }
.sheet { margin-left: auto; flex: none; font-size: 10px; color: var(--ui-muted); }
</style>
