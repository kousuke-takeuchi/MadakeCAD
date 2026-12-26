<script setup lang="ts">
// 会話の行の右クリックメニュー (デザイン: screens/30-chat-delete.html)。
// 応答中の会話は削除できないので「会話を開く」だけを出す。
import { MessageSquare, Trash2 } from "lucide-vue-next";
import { useI18n } from "vue-i18n";

defineProps<{ x: number; y: number; running: boolean }>();
const emit = defineEmits<{ open: []; remove: []; close: [] }>();
const { t } = useI18n();
</script>

<template>
  <div class="menu-backdrop" @click="emit('close')" @contextmenu.prevent="emit('close')" />
  <div class="menu" role="menu" :style="{ left: x + 'px', top: y + 'px' }">
    <button class="mitem" role="menuitem" @click="emit('open')">
      <MessageSquare :size="13" />
      <span>{{ t("chat.history.open") }}</span>
    </button>
    <template v-if="!running">
      <div class="msep" />
      <button class="mitem danger" role="menuitem" @click="emit('remove')">
        <Trash2 :size="13" />
        <span>{{ t("chat.history.menuDelete") }}</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.menu-backdrop {
  position: fixed;
  inset: 0;
  z-index: 40;
}
.menu {
  position: fixed;
  z-index: 41;
  display: flex;
  flex-direction: column;
  min-width: 200px;
  padding: 4px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.mitem {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 5px 10px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--ui-text);
  font: inherit;
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}
.mitem svg {
  color: var(--ribbon-icon);
}
.mitem:hover,
.mitem:focus-visible {
  background: var(--hover-bg);
}
.mitem.danger,
.mitem.danger svg {
  color: var(--err-fg);
}
.msep {
  height: 1px;
  margin: 4px 0;
  background: var(--ribbon-line);
}
</style>
