<script setup lang="ts">
// シート名をその場で変更する入力欄 (画面37)。Enterで確定、Escで取り消し。
// 欄の外へ移ると確定し、確定できない名前なら元の名前に戻す。
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useDocumentStore } from "../stores/document";
import { renameKey, useSheetOpsStore } from "../stores/sheetOps";

const ops = useSheetOpsStore();
const { t } = useI18n();
const input = ref<HTMLInputElement | null>(null);

/** 図面の操作は押下を止めることがあり、入力欄のblurが起きないので、押下でも欄を閉じる。 */
function onPointerDown(ev: PointerEvent) {
  if (ev.target !== input.value) void ops.blurRename();
}

function onKeyDown(ev: KeyboardEvent) {
  // ⌘S などのファイル操作は、ほかの入力欄と同じく通す
  if (!ev.metaKey && !ev.ctrlKey) ev.stopPropagation();
  const action = renameKey(ev);
  if (!action) return;
  ev.preventDefault();
  if (action === "commit") void ops.commitRename();
  else ops.cancelRename();
}

// ほかの利用側がシートを並べ替えると、行の移動で入力欄がフォーカスを失う。確定せずに入力を続ける
let moving = false;
const order = () => useDocumentStore().project?.sheets.map((s) => s.id).join();
watch(order, () => (moving = true), { flush: "sync" });
watch(
  order,
  () => {
    moving = false;
    input.value?.focus();
  },
  { flush: "post" },
);
function onBlur() {
  if (!moving) void ops.blurRename();
}

onMounted(async () => {
  window.addEventListener("pointerdown", onPointerDown, true);
  await nextTick();
  input.value?.focus();
  input.value?.select();
});
onBeforeUnmount(() => window.removeEventListener("pointerdown", onPointerDown, true));
</script>

<template>
  <input
    v-if="ops.renaming"
    ref="input"
    v-model="ops.renaming.draft"
    class="sheet-name"
    :class="{ bad: ops.renameError }"
    :aria-label="t('sheetOps.nameLabel')"
    :aria-invalid="!!ops.renameError"
    @click.stop
    @keydown="onKeyDown"
    @blur="onBlur"
  />
</template>

<style scoped>
.sheet-name {
  flex: 1;
  min-width: 0;
  height: 20px;
  padding: 0 5px;
  font: inherit;
  font-size: 11px;
  color: var(--ui-text);
  background: var(--input-bg);
  border: 1px solid var(--acad-blue);
  border-radius: 3px;
  outline: none;
}
.sheet-name.bad { border-color: var(--err-fg); }
</style>
