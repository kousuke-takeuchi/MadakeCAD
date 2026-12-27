<script setup lang="ts">
// プロジェクトマネージャー (Pencilデザイン準拠): ツールバー + プロジェクトツリー + 詳細ペイン。
import {
  ChevronDown, File, Folder, FolderOpen, FolderPlus, LayoutPanelTop,
} from "lucide-vue-next";
import { useAddSheet } from "../composables/addSheet";
import { useFileActions } from "../composables/fileActions";
import { useSheetDrag } from "../composables/sheetDrag";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import SheetNameInput from "./SheetNameInput.vue";
import { sheetTreeRows } from "./sheetLabel";

const store = useDocumentStore();
const files = useFileActions();
const { t } = useI18n();
const addSheet = useAddSheet();
const ops = useSheetOpsStore();
const drag = useSheetDrag("tree");
const rows = computed(() => sheetTreeRows(store.project?.sheets ?? []));

const renaming = (id: string) => ops.renaming?.where === "tree" && ops.renaming.id === id;

const toolButtons = computed(() => [
  { icon: FolderPlus, title: t("projectPanel.addSheet"), action: () => addSheet("schematic") },
  { icon: FolderOpen, title: t("projectPanel.open"), action: () => files.openProject() },
]);
</script>

<template>
  <aside class="panel">
    <div class="panel-head">
      <span>{{ t("projectPanel.title") }}</span>
    </div>
    <div class="toolbar">
      <button v-for="b in toolButtons" :key="b.title" :title="b.title" @click="b.action()">
        <component :is="b.icon" :size="12" />
      </button>
    </div>
    <div class="tree">
      <div class="project-row">
        <ChevronDown :size="11" class="muted" />
        <Folder :size="13" class="folder" />
        <span class="project-name">{{ store.project?.name ?? t("projectPanel.untitled") }}</span>
      </div>
      <div class="sheet-rows">
        <template v-for="(s, i) in rows" :key="s.id">
          <div v-if="ops.drag?.where === 'tree' && ops.drag.gap === i" class="drop-line" />
          <component
            :is="renaming(s.id) ? 'div' : 'button'"
            class="row"
            data-sheet
            :class="{ active: s.id === store.activeSheet?.id, dragging: ops.drag?.id === s.id }"
            :title="renaming(s.id) ? undefined : s.label"
            @click="store.activeSheetId = s.id"
            @pointerdown="!renaming(s.id) && drag.start($event, s.id)"
            @contextmenu.prevent="ops.openMenu(s.id, 'tree', $event.clientX, $event.clientY)"
          >
            <span class="no">{{ s.no }}</span>
            <component
              :is="s.panel ? LayoutPanelTop : File"
              :size="12"
              class="kind-icon"
              :class="s.id === store.activeSheet?.id ? 'file-active' : 'muted'"
            />
            <SheetNameInput v-if="renaming(s.id)" />
            <span v-else class="name">{{ s.label }}</span>
          </component>
          <div v-if="renaming(s.id) && ops.renameError" class="name-error" role="alert">{{ ops.renameError }}</div>
        </template>
        <div v-if="ops.drag?.where === 'tree' && ops.drag.gap === rows.length" class="drop-line" />
      </div>
    </div>
    <div class="spacer" />
    <div class="detail-head">{{ t("projectPanel.detail") }}</div>
    <div class="detail">
      <div class="detail-row"><span>{{ t("projectPanel.drawing") }}</span><b>{{ store.activeSheet?.name ?? "-" }}</b></div>
      <div class="detail-row"><span>{{ t("projectPanel.drawingNo") }}</span><b>{{ store.activeSheet?.title_block.drawing_no || "-" }}</b></div>
      <div class="detail-row">
        <span>{{ t("projectPanel.paper") }}</span><b>{{ store.activeSheet?.size }} {{ store.activeSheet?.orientation === "Portrait" ? t("projectPanel.portrait") : t("projectPanel.landscape") }}</b>
      </div>
      <div class="detail-row">
        <span>{{ t("projectPanel.sheet") }}</span>
        <b>
          {{ (store.project?.sheets.findIndex((s) => s.id === store.activeSheet?.id) ?? 0) + 1 }} /
          {{ store.project?.sheets.length ?? 0 }}
        </b>
      </div>
      <div class="detail-row">
        <span>{{ t("projectPanel.entities") }}</span><b>{{ Object.keys(store.activeSheet?.entities ?? {}).length }}</b>
      </div>
    </div>
  </aside>
</template>

<style scoped>
/* 左ドック (LeftPanel) のタブ内容。幅と右境界はドック側が持つ */
.panel {
  width: 100%;
  flex: 1;
  min-height: 0;
  background: var(--palette-bg);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  user-select: none;
}
.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 9px;
  background: var(--palette-head);
  font-size: 11px;
  font-weight: 600;
  color: var(--ui-text);
}
.toolbar {
  display: flex;
  gap: 3px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--ribbon-line);
}
.toolbar button {
  width: 22px;
  height: 20px;
  border: none;
  background: transparent;
  border-radius: 4px;
  color: var(--ribbon-icon);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.toolbar button:hover { background: var(--hover-bg); }
.tree { overflow-y: auto; }
.project-row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 9px;
}
.project-name { font-size: 11px; font-weight: 700; color: var(--ui-text); }
.folder { color: #d9a422; }
.muted { color: var(--ui-muted); }
.file-active { color: var(--acad-blue); }
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 3px 9px 3px 28px;
  font-size: 11px;
  color: var(--ui-text);
  cursor: pointer;
}
.no {
  width: 16px;
  flex: none;
  font-family: var(--mono-font);
  font-size: 10px;
  color: var(--ui-muted);
}
.kind-icon { flex: none; }
.name { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.name-error { padding: 2px 9px 4px 46px; font-size: 10px; color: var(--err-fg); }
.drop-line { height: 2px; margin: 0 9px 0 28px; background: var(--acad-blue); }
.row.dragging { opacity: 0.6; }
.row:hover { background: var(--hover-bg); }
.row.active { background: var(--sel-blue); }
.spacer { flex: 1; }
.detail-head {
  padding: 4px 9px;
  background: var(--palette-head);
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
}
.detail { padding: 2px 0 8px; }
.detail-row {
  display: flex;
  gap: 8px;
  padding: 2px 9px;
  font-size: 10px;
  color: var(--ui-muted);
}
.detail-row span { width: 44px; flex: none; }
.detail-row b { color: var(--ui-text); font-weight: 500; }
</style>
