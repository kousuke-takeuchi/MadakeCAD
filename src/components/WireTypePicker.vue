<script setup lang="ts">
// 現在の電線種別 (画面01、02)。「配線」グループの1行目で、次に引く配線の線色と線径を選ぶ。
import { Pipette } from "lucide-vue-next";
import { computed, inject, ref } from "vue";
import { useI18n } from "vue-i18n";
import { schematicToolsAllowed } from "../canvas/panelTools";
import { wireSwatchColors } from "../canvas/theme";
import { autoWirePartNo } from "../canvas/wireParts";
import { anchoredPosition, usePopover } from "../composables/popover";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { WIRE_COLOR_CHOICES, WIRE_SQ_CHOICES, useWireTypeStore } from "../stores/wireType";
import type { EditorController } from "../tools/controller";

/** メニューの幅 (px)。 */
const MENU_WIDTH = 260;

const { t, te } = useI18n();
const doc = useDocumentStore();
const wireType = useWireTypeStore();
const controller = inject<EditorController>("controller")!;
const { open, toggle, close } = usePopover({ closeOnResize: true });
const anchor = ref({ left: "0px", top: "0px" });
const disabled = computed(() => !schematicToolsAllowed(doc.activeSheet));

const colorName = (color: string) => (te(`properties.colors.${color}`) ? t(`properties.colors.${color}`) : color);
const swatch = (color: string) => ({ background: wireSwatchColors[color] ?? color });
const label = (w: { color: string; sq: number }) => `${colorName(w.color)} ${w.sq}sq`;

function onClick(event: MouseEvent) {
  if (disabled.value) {
    useUiStore().log(t("panel.schematicToolLog"), "warning");
    return;
  }
  const r = (event.currentTarget as HTMLElement).getBoundingClientRect();
  const { left, top } = anchoredPosition(r, MENU_WIDTH, window.innerWidth);
  anchor.value = { left: `${left}px`, top: `${top}px` };
  toggle();
}

function pickRecent(w: { color: string; sq: number }) {
  wireType.choose(w);
  close();
}

function pickFromWire() {
  close();
  controller.setTool("wire_pick");
}
</script>

<template>
  <div class="wire-type">
    <button
      class="combo"
      :class="{ disabled }"
      :title="t('placeTools.wireType.title')"
      :aria-label="`${t('placeTools.wireType.title')}: ${label(wireType)}`"
      aria-haspopup="menu"
      :aria-expanded="open"
      @click="onClick"
    >
      <span class="swatch" :style="swatch(wireType.color)" />
      {{ label(wireType) }}
      <span class="caret">▼</span>
    </button>
    <template v-if="open">
      <div class="backdrop" @click="close()" />
      <div class="menu" :style="anchor">
        <template v-if="wireType.recent.length">
          <div class="head">{{ t("placeTools.wireType.recent") }}</div>
          <button v-for="w in wireType.recent" :key="label(w)" class="row recent" @click="pickRecent(w)">
            <span class="swatch" :style="swatch(w.color)" />
            {{ label(w) }}
            <span class="part">{{ autoWirePartNo(doc.project, w.color, w.sq) }}</span>
          </button>
          <div class="sep" />
        </template>
        <div class="head">{{ t("placeTools.wireType.color") }}</div>
        <div class="colors">
          <button
            v-for="c in WIRE_COLOR_CHOICES"
            :key="c"
            class="swatch choice"
            :class="{ on: wireType.color === c }"
            :style="swatch(c)"
            :title="colorName(c)"
            :aria-label="colorName(c)"
            :aria-pressed="wireType.color === c"
            @click="wireType.choose({ color: c })"
          />
        </div>
        <div class="head">{{ t("placeTools.wireType.sq") }}</div>
        <div class="sizes">
          <button
            v-for="v in WIRE_SQ_CHOICES"
            :key="v"
            class="chip"
            :class="{ on: wireType.sq === v }"
            :aria-pressed="wireType.sq === v"
            @click="wireType.choose({ sq: v })"
          >{{ v }}</button>
        </div>
        <div class="sep" />
        <button class="row" @click="pickFromWire">
          <Pipette :size="12" class="icon" />
          {{ t("placeTools.wireType.pick") }}
        </button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.combo {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 20px;
  padding: 0 6px;
  font-size: 10px;
  white-space: nowrap;
  color: var(--ui-text);
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  cursor: pointer;
}
.combo.disabled { color: var(--off-fg); }
.combo.disabled .swatch { opacity: 0.5; }
.caret { margin-left: auto; color: var(--ui-muted); font-size: 8px; }
.swatch { width: 12px; height: 12px; flex: none; border-radius: 2px; border: 1px solid var(--ribbon-line); }
/* 左パネルより手前、ダイアログ (100) より奥 (シート追加のメニューと同じ層) */
.backdrop { position: fixed; inset: 0; z-index: 40; }
.menu {
  position: fixed;
  z-index: 41;
  width: 260px;
  padding: 4px 0;
  text-align: left;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.head { padding: 4px 10px; font-size: 10px; font-weight: 600; color: var(--ui-placeholder); }
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 5px 10px;
  font-size: 11px;
  color: var(--ui-text);
  cursor: pointer;
}
.row:hover { background: var(--hover-bg); }
.part { margin-left: auto; font-family: var(--mono-font); font-size: 10px; color: var(--ui-muted); }
.sep { height: 1px; margin: 4px 0; background: var(--ribbon-line); }
.icon { color: var(--ribbon-icon); }
.colors { display: flex; flex-wrap: wrap; gap: 6px; padding: 4px 10px; }
.choice { padding: 0; cursor: pointer; }
.choice.on { outline: 1.5px solid var(--acad-blue); outline-offset: 1px; }
.sizes { display: flex; flex-wrap: wrap; gap: 4px; padding: 4px 10px; }
.chip {
  font-size: 10px;
  padding: 2px 8px;
  border-radius: 4px;
  background: var(--input-bg);
  border: 1px solid var(--ribbon-line);
  color: var(--ui-muted);
  cursor: pointer;
}
.chip.on { background: var(--sel-blue); border-color: var(--acad-blue); color: var(--ui-text); font-weight: 600; }
</style>
