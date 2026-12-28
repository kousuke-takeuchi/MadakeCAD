<script setup lang="ts">
// 作図領域の入力欄。ネットラベルの名前と文字の内容を、置く位置で入力する。
// Enter で確定、Esc で取り消し。ほかの場所をクリックしたときは入力した内容を確定する。
import { computed, inject, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { isComposingKey } from "../composables/composingKey";
import { useTextEntryStore } from "../stores/textEntry";
import type { EditorController } from "../tools/controller";

const entry = useTextEntryStore();
const controller = inject<EditorController>("controller")!;
const { t } = useI18n();
const input = ref<HTMLInputElement | null>(null);
let timer: ReturnType<typeof setTimeout> | undefined;

/** 入力欄の位置。表示の移動と拡大に追従する。 */
const style = computed(() => {
  if (!entry.session) return {};
  const s = controller.vp.toScreen(entry.session.at);
  return { left: `${s.x}px`, top: `${s.y}px` };
});

watch(
  () => entry.session?.id,
  async (id) => {
    clearTimeout(timer);
    if (id === undefined) return;
    await nextTick();
    // クリックの処理がキャンバスへフォーカスを移した後で、入力欄へ移す
    timer = setTimeout(() => {
      input.value?.focus();
      input.value?.select();
    });
  },
  { immediate: true },
);
onBeforeUnmount(() => clearTimeout(timer));

function onKeyDown(ev: KeyboardEvent) {
  if (ev.key !== "Enter" && ev.key !== "Escape") return;
  ev.stopPropagation();
  // 日本語入力の変換中の Enter と Esc は、変換の操作
  if (isComposingKey(ev)) return;
  ev.preventDefault();
  if (ev.key === "Enter") void entry.confirm();
  else entry.cancel();
}

function onBlur(ev: FocusEvent) {
  const el = ev.target as HTMLInputElement;
  // ウィンドウを切り替えただけのときは、入力を続ける
  if (document.activeElement === el) return;
  void entry.commit(Number(el.dataset.session));
}
</script>

<template>
  <div v-if="entry.session" class="text-entry" :style="style">
    <input
      :key="entry.session.id"
      ref="input"
      v-model="entry.value"
      :data-session="entry.session.id"
      :placeholder="t(`placeTools.placeholder.${entry.session.kind}`)"
      :aria-label="t(`placeTools.placeholder.${entry.session.kind}`)"
      @input="entry.error = null"
      @keydown="onKeyDown"
      @blur="onBlur"
    />
    <div v-if="entry.error" class="error" role="alert">{{ entry.error }}</div>
  </div>
</template>

<style scoped>
/* 置く位置 (文字の基準の点) が入力欄の左下になるように置く */
.text-entry { position: absolute; transform: translateY(-100%); z-index: 6; }
input {
  width: 200px;
  padding: 3px 6px;
  font-size: 12px;
  color: var(--ui-text);
  background: var(--card-bg);
  border: 1px solid var(--acad-blue);
  border-radius: 4px;
  outline: none;
  box-shadow: var(--shadow-popup);
}
.error { margin-top: 2px; padding: 2px 6px; font-size: 10px; color: var(--err-fg); background: var(--card-bg); border-radius: 4px; }
</style>
