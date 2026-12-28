<script setup lang="ts">
// 作図領域の右クリックメニュー (画面01)。画面の端では内側へ開き、Escと外側のクリックで閉じる。
import {
  Check, Clipboard, Copy, CopyPlus, FlipHorizontal2, FlipVertical2, Maximize, RotateCw, ScanSearch,
  Scissors, Settings2, SquareDashedMousePointer, Trash2, Undo2, X, type LucideIcon,
} from "lucide-vue-next";
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { menuPosition, type CanvasMenuItem } from "./canvasMenu";

const props = defineProps<{ x: number; y: number; groups: CanvasMenuItem[][] }>();
const emit = defineEmits<{ pick: [item: CanvasMenuItem]; close: [] }>();
const { t } = useI18n();

const icons: Partial<Record<CanvasMenuItem["id"], LucideIcon>> = {
  rotate: RotateCw, mirrorX: FlipHorizontal2, mirrorY: FlipVertical2, cut: Scissors, copy: Copy,
  duplicate: CopyPlus, delete: Trash2, revealSelection: ScanSearch, properties: Settings2, confirm: Check,
  backOne: Undo2, cancel: X, paste: Clipboard, selectAll: SquareDashedMousePointer, fitAll: Maximize,
};

const menu = ref<HTMLDivElement | null>(null);
const position = ref({ left: props.x, top: props.y });

async function place() {
  position.value = { left: props.x, top: props.y };
  await nextTick();
  const el = menu.value;
  if (el) position.value = menuPosition(props.x, props.y, el.offsetWidth, el.offsetHeight, window.innerWidth, window.innerHeight);
}

/**
 * Escはメニューだけを閉じる。ほかのキーはメニューを閉じて、図面の操作として扱う
 * (メニューに出しているショートカットがそのまま効く)。
 */
function onKeyDown(ev: KeyboardEvent) {
  if (["Shift", "Control", "Alt", "Meta"].includes(ev.key)) return;
  if (ev.key === "Escape") {
    ev.preventDefault();
    ev.stopPropagation();
  }
  // Enter と Space は、選んでいる項目の操作にする
  if ((ev.key === "Enter" || ev.key === " ") && menu.value?.contains(document.activeElement)) return;
  emit("close");
}

onMounted(() => {
  window.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("resize", onResize);
  void place();
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown, true);
  window.removeEventListener("resize", onResize);
});
function onResize() {
  emit("close");
}
watch(() => [props.x, props.y, props.groups], () => void place());
</script>

<template>
  <div class="backdrop" @click="emit('close')" @contextmenu.prevent="emit('close')" />
  <div ref="menu" class="menu" role="menu" :style="{ left: position.left + 'px', top: position.top + 'px' }">
    <template v-for="(group, i) in groups" :key="i">
      <div v-if="i > 0" class="sep" />
      <button
        v-for="item in group"
        :key="item.id"
        class="item"
        :class="{ danger: item.danger }"
        role="menuitem"
        :disabled="item.disabled"
        @click="emit('pick', item)"
      >
        <component :is="icons[item.id]" v-if="icons[item.id]" :size="13" class="icon" />
        <span v-else class="icon" />
        <span class="label">{{ t(item.label) }}</span>
        <span v-if="item.key" class="key">{{ t("editTools.shortcut", { key: item.key }) }}</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.backdrop { position: fixed; inset: 0; z-index: 40; }
.menu { position: fixed; z-index: 41; display: flex; flex-direction: column; min-width: 190px; max-height: calc(100vh - 8px); overflow-y: auto; padding: 3px; border-radius: 4px; background: var(--card-bg); border: 1px solid var(--ribbon-line); box-shadow: var(--shadow-panel-lg); user-select: none; }
.item { display: flex; align-items: center; gap: 8px; border: none; background: transparent; border-radius: 4px; padding: 5px 10px; font-size: 11px; color: var(--ui-text); text-align: left; cursor: pointer; }
.item:hover:not(:disabled), .item:focus-visible { background: var(--hover-bg); }
.item:disabled { color: var(--off-fg); cursor: default; }
.item.danger:not(:disabled) { color: var(--err-fg); }
.icon { width: 13px; flex: none; }
.label { flex: 1; white-space: nowrap; }
.key { margin-left: 16px; color: var(--ui-placeholder); font-family: var(--mono-font); font-size: 10px; }
.sep { height: 1px; margin: 3px 6px; background: var(--ribbon-line); }
</style>
