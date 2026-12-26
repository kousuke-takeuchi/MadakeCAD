<script setup lang="ts">
// 図面ファイルタブ行 (Pencilデザイン準拠)。シートをタブとして表示する。
// M4 §8: シートには種別 (回路図 / 盤レイアウト) があり、追加時に選ぶ。表示中のシートの
// 種別は行の右端に出し、盤レイアウトシートを開くとリボン・左ドックも盤の面へ切り替わる。
import { LayoutPanelTop, Plus, X } from "lucide-vue-next";
import { computed, watch } from "vue";
import { useI18n } from "vue-i18n";
import { isPanelSheet, sheetKind, sheetKindLabelKey } from "../canvas/sheets";
import { useAddSheet } from "../composables/addSheet";
import { nativeDialogs } from "../composables/nativeDialogs";
import { usePopover } from "../composables/popover";
import type { SheetKind } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import AddSheetMenu from "./AddSheetMenu.vue";

const store = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();
const { open: addOpen, toggle: toggleAdd, close: closeAdd } = usePopover();

const kindLabel = computed(() => t(sheetKindLabelKey(store.activeSheet)));

const addSheetOfKind = useAddSheet();

async function addSheet(kind: SheetKind) {
  closeAdd();
  await addSheetOfKind(kind);
}

async function closeSheet(id: string) {
  if ((store.project?.sheets.length ?? 0) <= 1) {
    ui.log(t("fileTabs.lastSheetLog"), "warning");
    return;
  }
  // webviewの`window.confirm`は実装が無く無言でfalseになるので、ネイティブ層を通す
  if (!(await nativeDialogs.confirm(t("fileTabs.deleteConfirm"), { kind: "warning" }))) return;
  await store.execute({ type: "remove_sheet", sheet_id: id });
}

// 表示中のシートの種別に合わせてリボン (パネルタブ) と左ドック (未配置部品) を切り替える
watch(
  () => sheetKind(store.activeSheet),
  (kind) => ui.syncSheetKind(kind),
  { immediate: true },
);
</script>

<template>
  <div class="file-tabs">
    <button
      v-for="s in store.project?.sheets ?? []"
      :key="s.id"
      class="tab"
      :class="{ active: s.id === store.activeSheet?.id }"
      @click="store.activeSheetId = s.id"
    >
      <LayoutPanelTop v-if="isPanelSheet(s)" :size="10" class="kind-icon" />
      {{ s.name }}
      <X
        v-if="s.id === store.activeSheet?.id"
        :size="10"
        class="close"
        @click.stop="closeSheet(s.id)"
      />
    </button>
    <div class="add-wrap">
      <button class="add" :title="t('sheets.addTitle')" @click="toggleAdd()">
        <Plus :size="12" />
      </button>
      <AddSheetMenu v-if="addOpen" @select="addSheet" @close="closeAdd()" />
    </div>
    <span class="spacer" />
    <span v-if="store.activeSheet" class="kind-badge" :class="{ panel: isPanelSheet(store.activeSheet) }">
      {{ t("sheets.kindRow") }}: {{ kindLabel }}
    </span>
  </div>
</template>

<style scoped>
.file-tabs {
  display: flex;
  align-items: flex-end;
  gap: 2px;
  height: 26px;
  padding: 0 6px;
  background: var(--ribbon-strip);
  user-select: none;
  flex: none;
}
.tab {
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--ribbon-line);
  border-bottom: none;
  background: #e9ecef;
  color: var(--ui-muted);
  font-size: 11px;
  padding: 4px 10px;
  border-radius: 4px 4px 0 0;
  cursor: pointer;
}
.tab.active {
  background: var(--model-bg);
  color: #e8eaec;
  border-color: var(--model-bg);
}
.kind-icon { color: var(--ribbon-icon); flex: none; }
.close { color: var(--ui-placeholder); }
.close:hover { color: #fff; }
.spacer { flex: 1; }
/* シート種別 (デザイン「シート種別: 盤レイアウト」) */
.kind-badge {
  align-self: center;
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 10px;
  color: var(--ui-muted);
}
.kind-badge.panel {
  background: var(--sel-blue);
  color: var(--acad-blue);
  font-weight: 600;
}
.add-wrap { position: relative; display: flex; }
.add {
  width: 22px;
  height: 22px;
  margin-bottom: 1px;
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  border-radius: 4px;
}
.add:hover { background: var(--hover-bg); }
</style>
