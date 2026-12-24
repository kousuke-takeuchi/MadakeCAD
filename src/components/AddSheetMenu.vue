<script setup lang="ts">
// 追加するシートの種別を選ぶポップオーバー (2階層目のモーダルを作らない)。
// 親は`position: relative`の要素で囲み、開いているあいだだけ描画する。
import { LayoutPanelTop } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import type { SheetKind } from "../ipc";

const emit = defineEmits<{ (e: "select", kind: SheetKind): void; (e: "close"): void }>();
const { t } = useI18n();
</script>

<template>
  <div class="backdrop" @click="emit('close')" />
  <div class="add-menu">
    <div class="menu-head">{{ t("sheets.addTitle") }}</div>
    <button class="menu-row" @click="emit('select', 'schematic')">
      {{ t("sheets.addSchematic") }}
    </button>
    <button class="menu-row" @click="emit('select', 'panel')">
      <LayoutPanelTop :size="12" class="menu-icon" />
      {{ t("sheets.addPanel") }}
    </button>
    <div class="menu-hint">{{ t("sheets.addHint") }}</div>
  </div>
</template>

<style scoped>
.backdrop { position: fixed; inset: 0; z-index: 20; }
.add-menu {
  position: absolute;
  top: calc(100% + 2px);
  left: 0;
  z-index: 21;
  width: 190px;
  padding: 4px 0 6px;
  text-align: left;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.menu-head {
  padding: 4px 10px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
}
.menu-row {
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
.menu-row:hover { background: var(--hover-bg); }
.menu-icon { color: var(--ribbon-icon); }
.menu-hint {
  padding: 4px 10px 0;
  font-size: 10px;
  color: var(--ui-muted);
}
</style>
