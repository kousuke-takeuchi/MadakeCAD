<script setup lang="ts">
// 端子台チェックの指摘の一覧 (端子台エディタのフッタの上)。行の見た目は検証結果のパネルと同じ:
// 重要度の印 + コードごとの文 + バックエンドの説明 (docs/internal/design-system.md「指摘の行」)。
import { useI18n } from "vue-i18n";
import { type DiagnosticRow, diagnosticTitle, severityMark } from "./diagnosticText";

defineProps<{ diagnostics: DiagnosticRow[] }>();

const { t } = useI18n();
</script>

<template>
  <ul v-if="diagnostics.length > 0" class="check-list">
    <li v-for="(d, i) in diagnostics" :key="i" class="check-row" :class="d.severity" :data-code="d.code">
      <span class="mark" :class="d.severity">{{ severityMark(d.severity) }}</span>
      <span class="summary">{{ diagnosticTitle(d.code, t) }}</span>
      <span v-if="d.message" class="msg">{{ d.message }}</span>
    </li>
  </ul>
</template>

<style scoped>
.check-list {
  flex: none;
  max-height: 112px;
  overflow-y: auto;
  margin: 0;
  padding: 4px 0;
  list-style: none;
  border-top: 1px solid var(--ribbon-line);
  background: var(--card-bg);
}
.check-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 3px 12px;
}
.mark { flex: none; font-size: 11px; font-weight: 600; }
.mark.error { color: var(--err-fg); }
.mark.warning { color: var(--warn-fg); }
.mark.info { color: var(--info-fg); }
.summary { flex: none; font-size: 11px; font-weight: 600; color: var(--ui-text); }
.check-row.error .summary { color: var(--err-fg); }
.check-row.warning .summary { color: var(--warn-fg); }
.msg { font-size: 11px; color: var(--ui-muted); }
</style>
