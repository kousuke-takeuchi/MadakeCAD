<script setup lang="ts">
// シミュレーションの右クリックメニュー (デザイン: MadakeCAD.pen「シミュレーション 右クリックメニュー」)。
// 図面の電線・部品の上で開き、短絡・断線を選んでいる計算ケースに足す・外す。Escと外側のクリックで閉じる。
// x, y は画面の座標。下のパネルや画面の端で切れないように、メニュー全体が画面に収まる位置へ寄せる。
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { SimMenuItem } from "../canvas/simMenu";
import { positionInside } from "../composables/popover";

const props = defineProps<{ x: number; y: number; items: SimMenuItem[] }>();
const emit = defineEmits<{ pick: [item: SimMenuItem]; close: [] }>();
const { t } = useI18n();

const menu = ref<HTMLDivElement | null>(null);
const position = ref({ x: props.x, y: props.y });
async function place() {
  position.value = { x: props.x, y: props.y };
  await nextTick();
  const el = menu.value;
  if (!el) return;
  const size = { width: el.offsetWidth, height: el.offsetHeight };
  position.value = positionInside(props, size, { width: window.innerWidth, height: window.innerHeight });
}
watch(() => [props.x, props.y, props.items], () => void place());

/** Escはメニューだけを閉じる (図面側へは渡さない)。 */
function onKeyDown(ev: KeyboardEvent) {
  if (ev.key !== "Escape") return;
  ev.preventDefault();
  ev.stopPropagation();
  emit("close");
}
onMounted(() => {
  window.addEventListener("keydown", onKeyDown, true);
  void place();
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown, true));

function label(item: SimMenuItem): string {
  switch (item.kind) {
    case "short_wire":
      return t("simulation.menu.shortWire");
    case "open_wire":
      return t("simulation.menu.openWire");
    case "short_pin":
      return t("simulation.menu.shortPin", { pin: item.label ?? item.pin });
    case "operate":
      return t("simulation.menu.operate");
    case "release":
      return t("simulation.menu.release");
    case "open_switch":
      return t("simulation.menu.openSwitch");
    case "close_switch":
      return t("simulation.menu.closeSwitch");
    case "remove":
      return t("simulation.menu.remove");
  }
}
</script>

<template>
  <div class="backdrop" @click="emit('close')" @contextmenu.prevent="emit('close')" />
  <div ref="menu" class="menu" :style="{ left: position.x + 'px', top: position.y + 'px' }">
    <button
      v-for="(item, i) in items"
      :key="i"
      class="item"
      :class="item.kind"
      @click="emit('pick', item)"
    >{{ label(item) }}</button>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 40;
}
.menu {
  position: fixed;
  z-index: 41;
  display: flex;
  flex-direction: column;
  min-width: 150px;
  padding: 3px 0;
  border-radius: 4px;
  background: var(--canvas-chip-bg);
  border: 1px solid var(--canvas-chip-border);
}
.item {
  border: none;
  background: transparent;
  text-align: left;
  padding: 4px 12px;
  font-size: 11px;
  color: var(--canvas-chip-text);
  cursor: pointer;
}
.item:hover {
  background: var(--canvas-chip-border);
}
.item.remove {
  border-top: 1px solid var(--canvas-chip-border);
}
</style>
