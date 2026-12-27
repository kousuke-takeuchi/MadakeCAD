<script setup lang="ts">
// シートの削除の確認 (画面03)。
import { X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { sheetCounts, useSheetOpsStore } from "../stores/sheetOps";
import { useDialogKeys } from "./dialogKeys";
import { useModal } from "./modalRegistry";

const ops = useSheetOpsStore();
const { t } = useI18n();
const isOpen = () => ops.deleting !== null;
const dialog = useDialogKeys(isOpen, () => ops.cancelDelete());
useModal(isOpen, () => ops.cancelDelete());

const note = computed(() => {
  if (!ops.deleting) return "";
  const counts = sheetCounts(ops.deleting);
  const contents = counts.parts || counts.wires ? t("sheetOps.deleteCounts", counts) : "";
  return contents + t("sheetOps.deleteUndo");
});
</script>

<template>
  <div v-if="ops.deleting" class="overlay" @click.self="ops.cancelDelete()">
    <div ref="dialog" class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="sheet-delete-title">
      <div class="head">
        <span id="sheet-delete-title">{{ t("sheetOps.deleteTitle") }}</span>
        <button class="close" :aria-label="t('sheetOps.close')" @click="ops.cancelDelete()"><X :size="13" /></button>
      </div>
      <div class="body">
        <div>{{ t("sheetOps.deleteMessage", { name: ops.deleting.name }) }}</div>
        <div class="note">{{ note }}</div>
      </div>
      <div class="dfoot">
        <button class="btn primary" @click="ops.confirmDelete()">{{ t("sheetOps.delete") }}</button>
        <button class="btn" @click="ops.cancelDelete()">{{ t("sheetOps.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 120;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.dialog {
  width: min(380px, 94vw);
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  overflow: hidden;
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  background: var(--palette-head);
  font-size: 12px;
  font-weight: 600;
}
.close { display: flex; border: none; background: transparent; padding: 0; color: var(--ui-muted); cursor: pointer; }
.body { padding: 16px; font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
.note { font-size: 11px; color: var(--ui-muted); }
.dfoot { display: flex; justify-content: flex-end; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--ribbon-line); }
.btn {
  height: 26px;
  padding: 0 14px;
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  background: var(--card-bg);
  color: var(--ui-text);
  font-size: 11px;
  cursor: pointer;
}
.btn.primary { background: var(--acad-blue); border-color: var(--acad-blue); color: var(--card-bg); }
</style>
