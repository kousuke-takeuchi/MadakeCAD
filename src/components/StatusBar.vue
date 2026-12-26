<script setup lang="ts">
// ステータスバー (Pencilデザイン準拠): 座標 + トグルアイコン群 + 尺度/ズーム/シート名。
import { CircleX, Grid3x3, List, Magnet, MoveVertical } from "lucide-vue-next";
import { computed, inject, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { EditorController } from "../tools/controller";
import { isPanelSheet, scaleFactor, SHEET_SCALES } from "../canvas/sheets";
import { useModal } from "./modalRegistry";
import { useDocumentStore } from "../stores/document";
import { useSheetPaperStore } from "../stores/sheetPaper";
import { useMessagesStore } from "../stores/messages";
import { useUiStore } from "../stores/ui";

const store = useDocumentStore();
const ui = useUiStore();
const messages = useMessagesStore();
const { t } = useI18n();
const controller = inject<EditorController>("controller")!;
const paper = useSheetPaperStore();

const panel = computed(() => isPanelSheet(store.activeSheet));
const scale = computed(() => scaleFactor(store.activeSheet));
const scaleOpen = ref(false);
function closeScale() {
  scaleOpen.value = false;
}
function pickScale(value: number) {
  closeScale();
  if (store.activeSheet) void paper.applyScale(store.activeSheet.id, value);
}
// 開いている間は図面側のキー操作を止める (Esc は一覧を閉じる)
useModal(() => scaleOpen.value, closeScale);
</script>

<template>
  <div class="statusbar">
    <span class="coords">
      {{ controller.cursorWorld.x.toFixed(4) }}, {{ controller.cursorWorld.y.toFixed(4) }}, 0.0000
    </span>
    <span class="sep" />
    <button
      class="toggle"
      :class="{ on: ui.isClassVisible('grid') }"
      :title="t('statusBar.grid')"
      @click="ui.toggleViewClass('grid')"
    >
      <Grid3x3 :size="13" />
    </button>
    <button
      class="toggle"
      :class="{ on: controller.snapEnabled }"
      :title="t('statusBar.snap')"
      @click="controller.snapEnabled = !controller.snapEnabled"
    >
      <Magnet :size="13" />
    </button>
    <button
      class="toggle"
      :class="{ on: controller.orthoEnabled }"
      :title="t('statusBar.ortho')"
      @click="controller.orthoEnabled = !controller.orthoEnabled"
    >
      <MoveVertical :size="13" />
    </button>
    <span class="sep" />
    <button
      class="toggle"
      :class="{ on: messages.panelOpen }"
      :title="t('messages.show')"
      :aria-label="t('messages.show')"
      :aria-pressed="messages.panelOpen"
      @click="messages.toggle()"
    >
      <List :size="13" />
    </button>
    <span v-if="messages.unreadErrors" class="unread"><CircleX :size="10" />{{ messages.unreadErrors }}</span>
    <button v-if="ui.lastMessage" class="message" :title="ui.lastMessage" @click="messages.toggle()">
      {{ ui.lastMessage }}
    </button>
    <span class="grow" />
    <span v-if="panel" class="scale">
      <button
        class="scalebtn"
        :class="{ open: scaleOpen }"
        :title="t('sheetScale.label')"
        aria-haspopup="menu"
        :aria-expanded="scaleOpen"
        @click="scaleOpen = !scaleOpen"
      >
        {{ t("sheetScale.button", { scale }) }} <span class="caret">▼</span>
      </button>
      <template v-if="scaleOpen">
        <div class="backdrop" @click="closeScale" />
        <div class="scale-menu" role="menu">
          <button
            v-for="s in SHEET_SCALES"
            :key="s"
            class="scale-item"
            :class="{ current: s === scale }"
            role="menuitemradio"
            :aria-checked="s === scale"
            @click="pickScale(s)"
          >
            1:{{ s }}
          </button>
        </div>
      </template>
    </span>
    <span v-else class="info">{{ store.activeSheet?.title_block.scale || "1:1" }}</span>
    <span class="info">{{ t("statusBar.zoom", { percent: Math.round(((controller.vp.scale * scale) / 4) * 100) }) }}</span>
    <span class="info">{{ store.activeSheet?.name ?? "-" }}</span>
  </div>
</template>

<style scoped>
.statusbar {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 26px;
  padding: 0 10px;
  background: var(--status-bg);
  border-top: 1px solid var(--ribbon-line);
  font-size: 10px;
  color: var(--ui-text);
  user-select: none;
  flex: none;
}
.coords { font-family: "SF Mono", Menlo, monospace; min-width: 168px; }
.sep { width: 1px; height: 16px; background: var(--ribbon-line); }
.toggle {
  width: 26px;
  height: 20px;
  border: none;
  background: transparent;
  border-radius: 4px;
  color: var(--ui-muted);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.toggle.on {
  background: var(--sel-blue);
  color: var(--acad-blue);
}
.grow { flex: 1; }
.scale { position: relative; }
.scalebtn {
  height: 20px;
  border: none;
  background: transparent;
  border-radius: 4px;
  padding: 0 6px;
  font: inherit;
  color: var(--ui-text);
  cursor: pointer;
}
.scalebtn:hover, .scalebtn.open { background: var(--hover-bg); }
.caret { color: var(--ui-muted); }
.backdrop { position: fixed; inset: 0; z-index: 20; }
.scale-menu {
  position: absolute;
  right: 0;
  bottom: calc(100% + 2px);
  z-index: 21;
  min-width: 110px;
  padding: 4px 0;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.scale-item {
  display: block;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 5px 10px;
  font-size: 11px;
  color: var(--ui-text);
  cursor: pointer;
}
.scale-item:hover { background: var(--hover-bg); }
.scale-item.current { background: var(--sel-blue); }
.unread {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 1px 8px;
  border-radius: 999px;
  font-weight: 600;
  color: var(--err-fg);
  background: var(--err-bg);
}
.message:hover { background: var(--hover-bg); }
.message {
  border: none;
  background: transparent;
  border-radius: 4px;
  padding: 2px 4px;
  font: inherit;
  cursor: pointer;
  color: var(--ui-muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  max-width: 380px;
  margin-left: 8px;
}
.info { color: var(--ui-muted); }
</style>
