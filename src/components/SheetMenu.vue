<script setup lang="ts">
// シートの右クリックメニュー (画面03、37)。プロジェクトツリーと図面タブで同じ操作を出す。
import {
  ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Copy, FilePlus, FolderOpen, Pencil, Settings2, Trash2, type LucideIcon,
} from "lucide-vue-next";
import { computed, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useAddSheet } from "../composables/addSheet";
import { positionInside } from "../composables/popover";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import { useSheetPropertiesStore } from "../stores/sheetProperties";
import { useModal } from "./modalRegistry";

const ops = useSheetOpsStore();
const store = useDocumentStore();
const addSheet = useAddSheet();
const properties = useSheetPropertiesStore();
const { t } = useI18n();

interface Item {
  key: string;
  icon: LucideIcon;
  run: () => void;
  shortcut?: string;
  disabled?: boolean;
  danger?: boolean;
  /** 前に区切り線を置く。 */
  divided?: boolean;
}

const items = computed<Item[]>(() => {
  const menu = ops.menu;
  if (!menu) return [];
  const all = store.project?.sheets ?? [];
  const index = all.findIndex((s) => s.id === menu.id);
  const tree = menu.where !== "tab";
  const open: Item = { key: "open", icon: FolderOpen, run: () => (store.activeSheetId = menu.id) };
  const settings: Item = { key: "properties", icon: Settings2, divided: true, run: () => properties.openFor(menu.id) };
  const add: Item = { key: "add", icon: FilePlus, divided: true, run: () => void addSheet("schematic") };
  const moves: Item[] = [
    {
      key: tree ? "moveUp" : "moveLeft",
      icon: tree ? ArrowUp : ArrowLeft,
      divided: menu.where === "tree",
      disabled: index <= 0,
      run: () => void ops.move(menu.id, -1),
    },
    {
      key: tree ? "moveDown" : "moveRight",
      icon: tree ? ArrowDown : ArrowRight,
      disabled: index >= all.length - 1,
      run: () => void ops.move(menu.id, 1),
    },
  ];
  if (menu.where === "order") return moves;
  return [
    ...(tree ? [open] : []),
    { key: "rename", icon: Pencil, shortcut: tree ? "F2" : undefined, run: () => ops.startRename(menu.id, tree ? "tree" : "tab") },
    { key: "duplicate", icon: Copy, run: () => void ops.duplicate(menu.id) },
    ...moves,
    ...(tree ? [add, settings] : [settings]),
    { key: "delete", icon: Trash2, danger: true, divided: true, disabled: all.length <= 1, run: () => ops.requestDelete(menu.id) },
  ];
});

function pick(item: Item) {
  if (item.disabled) return;
  ops.closeMenu();
  item.run();
}

const element = ref<HTMLElement | null>(null);
const position = ref({ x: 0, y: 0 });
// 画面の端からはみ出さない位置に置く
watch(
  () => ops.menu,
  async (menu) => {
    if (!menu) return;
    position.value = { x: menu.x, y: menu.y };
    await nextTick();
    const box = element.value?.getBoundingClientRect();
    if (box) position.value = positionInside(menu, box, { width: window.innerWidth, height: window.innerHeight });
  },
  { immediate: true },
);

useModal(() => ops.menu !== null, () => ops.closeMenu());
</script>

<template>
  <template v-if="ops.menu">
    <div class="backdrop" @click="ops.closeMenu()" @contextmenu.prevent="ops.closeMenu()" />
    <div ref="element" class="menu" role="menu" :style="{ left: position.x + 'px', top: position.y + 'px' }">
      <template v-for="item in items" :key="item.key">
        <div v-if="item.divided" class="separator" />
        <button
          class="item"
          role="menuitem"
          :class="{ danger: item.danger }"
          :aria-disabled="item.disabled || undefined"
          :title="item.key === 'delete' && item.disabled ? t('sheetOps.lastSheet') : undefined"
          @click="pick(item)"
        >
          <component :is="item.icon" :size="12" />{{ t(`sheetOps.${item.key}`) }}
          <span v-if="item.shortcut" class="shortcut">{{ item.shortcut }}</span>
        </button>
      </template>
    </div>
  </template>
</template>

<style scoped>
.backdrop { position: fixed; inset: 0; z-index: 110; }
.menu {
  position: fixed;
  z-index: 111;
  min-width: 190px;
  padding: 4px 0;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: 5px 12px;
  font-size: 11px;
  color: var(--ui-text);
  cursor: pointer;
}
.item:hover { background: var(--hover-bg); }
.item.danger { color: var(--err-fg); }
.item[aria-disabled="true"] { opacity: 0.4; cursor: default; background: transparent; }
.separator { height: 1px; margin: 4px 0; background: var(--ribbon-line); }
.shortcut { margin-left: auto; font-size: 10px; color: var(--ui-muted); }
</style>
