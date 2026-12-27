<script setup lang="ts">
// 図面ファイルタブ行 (Pencilデザイン準拠)。シートをタブとして表示する。
// M4 §8: シートには種別 (回路図 / 盤レイアウト) があり、追加時に選ぶ。表示中のシートの
// 種別は行の右端に出し、盤レイアウトシートを開くとリボン・左ドックも盤の面へ切り替わる。
import { LayoutPanelTop, Plus, X } from "lucide-vue-next";
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { isPanelSheet, sheetKind, sheetKindLabelKey } from "../canvas/sheets";
import { useAddSheet } from "../composables/addSheet";
import { usePopover } from "../composables/popover";
import { useSheetDrag } from "../composables/sheetDrag";
import type { SheetKind } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import { useUiStore } from "../stores/ui";
import AddSheetMenu from "./AddSheetMenu.vue";
import { anyModalOpen } from "./modalRegistry";
import SheetDeleteDialog from "./SheetDeleteDialog.vue";
import SheetMenu from "./SheetMenu.vue";
import SheetNameInput from "./SheetNameInput.vue";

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

const ops = useSheetOpsStore();
const drag = useSheetDrag("tab");
const renaming = (id: string) => ops.renaming?.where === "tab" && ops.renaming.id === id;

/** F2は表示中のシートの名前をプロジェクトツリーで変更する (左ドックを閉じていれば開く)。 */
function onKeyDown(ev: KeyboardEvent) {
  if (ev.key !== "F2" || anyModalOpen() || ev.target instanceof HTMLInputElement || ev.target instanceof HTMLTextAreaElement) return;
  const id = store.activeSheet?.id;
  if (!id) return;
  ev.preventDefault();
  ui.closeAgentTab();
  ui.setLeftPanelTab("project");
  ops.startRename(id, "tree");
}
if (typeof window !== "undefined") window.addEventListener("keydown", onKeyDown);
onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown));

watch(
  () => (store.project?.sheets ?? []).map((s) => s.id).join(),
  () => ops.sheetsChanged(),
);

// 横に収まらないときも、表示中のシートのタブが見えるようにする
const tabsEl = ref<HTMLElement>();
watch(
  () => store.activeSheet?.id,
  async () => {
    await nextTick();
    tabsEl.value?.querySelector(".tab.active")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  },
);

// 表示中のシートの種別に合わせてリボン (パネルタブ) と左ドック (未配置部品) を切り替える
watch(
  () => sheetKind(store.activeSheet),
  (kind) => ui.syncSheetKind(kind),
  { immediate: true },
);
</script>

<template>
  <div class="file-tabs">
    <div ref="tabsEl" class="tabs">
      <template v-for="(s, i) in store.project?.sheets ?? []" :key="s.id">
        <div v-if="ops.drag?.where === 'tab' && ops.drag.gap === i" class="drop-line" />
        <component
          :is="renaming(s.id) ? 'div' : 'button'"
          class="tab"
          data-sheet
          :title="renaming(s.id) ? undefined : s.name"
          :class="{ active: s.id === store.activeSheet?.id, dragging: ops.drag?.id === s.id, renaming: renaming(s.id) }"
          @click="store.activeSheetId = s.id"
          @pointerdown="!renaming(s.id) && drag.start($event, s.id)"
          @contextmenu.prevent="ops.openMenu(s.id, 'tab', $event.clientX, $event.clientY)"
        >
          <LayoutPanelTop v-if="isPanelSheet(s)" :size="10" class="kind-icon" />
          <SheetNameInput v-if="renaming(s.id)" />
          <span v-else class="tab-name">{{ s.name }}</span>
          <span v-if="renaming(s.id) && ops.renameError" class="name-error" role="alert">{{ ops.renameError }}</span>
          <X
            v-if="s.id === store.activeSheet?.id && !renaming(s.id)"
            :size="10"
            class="close"
            @pointerdown.stop
            @click.stop="ops.requestDelete(s.id)"
          />
        </component>
      </template>
      <div v-if="ops.drag?.where === 'tab' && ops.drag.gap === (store.project?.sheets.length ?? 0)" class="drop-line" />
    </div>
    <SheetMenu />
    <SheetDeleteDialog />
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
.tabs { display: flex; align-items: flex-end; gap: 2px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
.tab-name { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.drop-line { width: 2px; align-self: stretch; margin-top: 3px; background: var(--acad-blue); }
.tab.renaming { padding-block: 0; }
.tab.dragging { opacity: 0.6; }
.name-error {
  /* タブの行は横にスクロールするので、切り取られないように fixed にする (位置は元の場所のまま) */
  position: fixed;
  align-self: flex-start;
  margin-top: 25px;
  z-index: 30;
  padding: 2px 6px;
  font-size: 10px;
  white-space: nowrap;
  color: var(--err-fg);
  background: var(--err-bg);
  border-radius: 3px;
}
.tab {
  flex: none;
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
  flex: none;
  white-space: nowrap;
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
.add-wrap { position: relative; display: flex; flex: none; }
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
