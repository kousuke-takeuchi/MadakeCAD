<script setup lang="ts">
// 未保存の変更の確認ダイアログ (CAD調)。ネイティブの確認は2択しか出せないので自前で描く。
import { X } from "lucide-vue-next";
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useUnsavedConfirmStore } from "../stores/unsavedConfirm";
import { modalKeyGuard, nextFocusIndex } from "./modalKeyGuard";

import { useModal } from "./modalRegistry";
const confirm = useUnsavedConfirmStore();
const { t } = useI18n();
const dialog = ref<HTMLElement | null>(null);
const saveButton = ref<HTMLButtonElement | null>(null);

function moveFocus(backward: boolean) {
  const buttons = [...(dialog.value?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
  if (!buttons.length) return;
  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  buttons[nextFocusIndex(current, buttons.length, backward)].focus();
}

const onKeyDown = modalKeyGuard({
  isOpen: () => confirm.name !== null,
  cancel: () => confirm.answer("cancel"),
  moveFocus,
});

// onMountedではなくsetupで登録する。ほかの画面の捕捉リスナーはマウント後か、開いたときに
// 登録されるので、これが必ず先に呼ばれる
if (typeof window !== "undefined") window.addEventListener("keydown", onKeyDown, true);
onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown, true));

/** 開く前にフォーカスがあった要素 (閉じたら戻す)。 */
let previousFocus: HTMLElement | null = null;
watch(
  () => confirm.name !== null,
  async (open) => {
    if (open) previousFocus = document.activeElement as HTMLElement | null;
    await nextTick();
    if (open) {
      saveButton.value?.focus();
      return;
    }
    if (previousFocus?.isConnected) previousFocus.focus();
    previousFocus = null;
  },
);

// 開いている間は、図面側のキー操作を止める (Esc はこのダイアログを閉じる)
useModal(() => confirm.name !== null, () => confirm.answer("cancel"));
</script>

<template>
  <div v-if="confirm.name !== null" class="overlay" @click.self="confirm.answer('cancel')">
    <div ref="dialog" class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="unsaved-changes-title">
      <div class="head">
        <span id="unsaved-changes-title">{{ t("file.unsavedTitle") }}</span>
        <button class="close" :aria-label="t('file.unsavedCancel')" @click="confirm.answer('cancel')">
          <X :size="13" />
        </button>
      </div>
      <div class="body">
        <div>{{ t("file.unsavedMessage", { name: confirm.name }) }}</div>
        <div class="note">{{ t("file.unsavedNote") }}</div>
      </div>
      <div class="foot">
        <button ref="saveButton" class="btn primary" @click="confirm.answer('save')">{{ t("file.save") }}</button>
        <button class="btn" @click="confirm.answer('discard')">{{ t("file.unsavedDiscard") }}</button>
        <button class="btn" @click="confirm.answer('cancel')">{{ t("file.unsavedCancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 200;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.dialog {
  width: min(420px, 94vw);
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  overflow: hidden;
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  background: var(--palette-head);
  font-size: 12px;
  font-weight: 600;
}
.close {
  display: flex;
  border: none;
  background: transparent;
  padding: 0;
  color: var(--ui-muted);
  cursor: pointer;
}
.body { padding: 16px; font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
.note { font-size: 11px; color: var(--ui-muted); }
.foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 10px 16px;
  border-top: 1px solid var(--ribbon-line);
}
.btn {
  height: 26px;
  padding: 0 14px;
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  background: var(--card-bg);
  color: var(--ui-text);
  font-size: 11px;
  white-space: nowrap;
  cursor: pointer;
}
.btn.primary { background: var(--acad-blue); border-color: var(--acad-blue); color: var(--card-bg); }
</style>
