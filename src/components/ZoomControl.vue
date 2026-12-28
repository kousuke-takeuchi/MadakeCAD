<script setup lang="ts">
// ステータスバー右端のズーム (画面02): 全体表示、選択範囲を表示、縮小、倍率のメニュー、拡大。
import { Maximize, Minus, Plus, ScanSearch, SquareDashedMousePointer } from "lucide-vue-next";
import { computed, inject, ref } from "vue";
import { useI18n } from "vue-i18n";
import { scaleFactor } from "../canvas/sheets";
import { useDocumentStore } from "../stores/document";
import type { EditorController } from "../tools/controller";
import { ZOOM_PRESETS, zoomPercentOf } from "../tools/editActions";
import { useModal } from "./modalRegistry";

/** ボタン1回の拡大と縮小の割合 (+ / - キーと同じ)。 */
const STEP = 1.25;

const store = useDocumentStore();
const { t } = useI18n();
const controller = inject<EditorController>("controller")!;
const percent = computed(() => zoomPercentOf(controller.vp.scale, scaleFactor(store.activeSheet)));
const open = ref(false);
function close() {
  open.value = false;
}
function run(action: () => void) {
  close();
  action();
}
// 開いている間は図面側のキー操作を止める (Esc は一覧を閉じる)
useModal(() => open.value, close);
</script>

<template>
  <span class="zoom">
    <button class="zbtn" :title="t('editTools.fitAll')" :aria-label="t('editTools.fitAll')" @click="controller.fitSheet()">
      <Maximize :size="13" />
    </button>
    <button class="zbtn" :title="t('editTools.revealSelection')" :aria-label="t('editTools.revealSelection')" @click="controller.zoomToSelection()">
      <ScanSearch :size="13" />
    </button>
    <button class="zbtn" :title="t('editTools.zoomOut')" :aria-label="t('editTools.zoomOut')" @click="controller.zoomBy(1 / STEP)">
      <Minus :size="13" />
    </button>
    <button class="zval" :class="{ open }" aria-haspopup="menu" :aria-expanded="open" :aria-label="t('editTools.zoomLevel', { percent })" @click="open = !open">
      {{ percent }}% <span class="caret">▼</span>
    </button>
    <button class="zbtn" :title="t('editTools.zoomIn')" :aria-label="t('editTools.zoomIn')" @click="controller.zoomBy(STEP)">
      <Plus :size="13" />
    </button>
    <template v-if="open">
      <div class="backdrop" @click="close" />
      <div class="zoom-menu" role="menu">
        <button class="item" role="menuitem" @click="run(() => controller.fitSheet())"><Maximize :size="13" />{{ t("editTools.fitAll") }}</button>
        <button class="item" role="menuitem" @click="run(() => controller.zoomToSelection())"><ScanSearch :size="13" />{{ t("editTools.revealSelection") }}</button>
        <button class="item" role="menuitem" @click="run(() => controller.toggleZoomWindow())"><SquareDashedMousePointer :size="13" />{{ t("editTools.windowZoom") }}</button>
        <div class="msep" />
        <button
          v-for="p in ZOOM_PRESETS"
          :key="p"
          class="item"
          :class="{ current: p === percent }"
          role="menuitemradio"
          :aria-checked="p === percent"
          @click="run(() => controller.setZoomPercent(p))"
        >{{ p }}%</button>
      </div>
    </template>
  </span>
</template>

<style scoped>
.zoom { position: relative; display: flex; align-items: center; gap: 2px; }
.zbtn, .zval { height: 20px; border: none; background: transparent; border-radius: 4px; font: inherit; color: var(--ui-text); cursor: pointer; }
.zbtn { width: 22px; display: flex; align-items: center; justify-content: center; }
.zval { padding: 0 6px; min-width: 56px; }
.zbtn:hover, .zval:hover, .zval.open { background: var(--hover-bg); }
.caret { color: var(--ui-muted); }
.backdrop { position: fixed; inset: 0; z-index: 20; }
.zoom-menu { position: absolute; right: 0; bottom: calc(100% + 2px); z-index: 21; min-width: 150px; padding: 4px 0; background: var(--card-bg); border: 1px solid var(--ribbon-line); border-radius: 4px; box-shadow: var(--shadow-popup); }
.item { display: flex; align-items: center; gap: 6px; width: 100%; border: none; background: transparent; text-align: left; padding: 5px 10px; font-size: 11px; color: var(--ui-text); cursor: pointer; white-space: nowrap; }
.item:hover { background: var(--hover-bg); }
.item.current { background: var(--sel-blue); }
.msep { height: 1px; margin: 3px 6px; background: var(--ribbon-line); }
</style>
