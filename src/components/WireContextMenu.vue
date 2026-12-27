<script setup lang="ts">
// 配線の右クリックメニュー (画面33)。
import { useI18n } from "vue-i18n";
import type { WireMenuItem } from "./wireNumberStates";

defineProps<{ x: number; y: number; items: WireMenuItem[] }>();
const emit = defineEmits<{ pick: [item: WireMenuItem]; close: [] }>();
const { t } = useI18n();
</script>

<template>
  <div class="backdrop" @click="emit('close')" @contextmenu.prevent="emit('close')" />
  <div class="menu" :style="{ left: x + 'px', top: y + 'px' }">
    <template v-for="item in items" :key="item.kind">
      <div v-if="item.kind === 'auto' || item.kind === 'connections'" class="sep" />
      <button class="item" :disabled="item.disabled" @click="emit('pick', item)">
        <span>{{ t(`wireNumbers.menu.${item.kind}`) }}</span>
        <span v-if="item.kind === 'edit'" class="key">F2</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.backdrop { position: absolute; inset: 0; z-index: 9; }
.menu { position: absolute; z-index: 10; display: flex; flex-direction: column; min-width: 180px; padding: 3px; border-radius: 4px; background: var(--card-bg); border: 1px solid var(--ribbon-line); box-shadow: var(--shadow-panel-lg); }
.item { display: flex; align-items: center; justify-content: space-between; gap: 20px; border: none; background: transparent; border-radius: 4px; padding: 5px 10px; font-size: 11px; color: var(--ui-text); text-align: left; cursor: pointer; }
.item:hover:not(:disabled) { background: var(--hover-bg); }
.item:disabled { color: var(--off-fg); cursor: default; }
.key { color: var(--ui-placeholder); font-family: var(--mono-font); font-size: 10px; }
.sep { height: 1px; margin: 3px 6px; background: var(--ribbon-line); }
</style>
