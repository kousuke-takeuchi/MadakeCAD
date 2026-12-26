<script setup lang="ts">
// 会話の削除の確認 (デザイン: screens/30-chat-delete.html)。開いた直後は「キャンセル」を選択する。
import { Info, X } from "lucide-vue-next";
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { conversationTitle, useChatStore } from "../../stores/chat";
import { modalKeyGuard, nextFocusIndex } from "../modalKeyGuard";
import { useModal } from "../modalRegistry";

const store = useChatStore();
const { t } = useI18n();
const dialog = ref<HTMLElement | null>(null);
const cancelButton = ref<HTMLButtonElement | null>(null);

/** 確認する内容。対象が無くなった (プロジェクトを切り替えた等) ときは出さない。 */
const view = computed(() => {
  const request = store.deleteRequest;
  if (!request) return null;
  if (request.kind === "all") {
    const count = store.deletableIds.length;
    if (!count) return null;
    return {
      all: true,
      message: t("chat.history.delete.confirmAll", { count }),
      kept: store.runningCount,
    };
  }
  const conversation = store.conversations.find((c) => c.id === request.id);
  if (!conversation) return null;
  return {
    all: false,
    message: t("chat.history.delete.confirmOne", { title: conversationTitle(conversation) }),
    kept: 0,
  };
});
const open = computed(() => view.value !== null);

function moveFocus(backward: boolean) {
  const buttons = [...(dialog.value?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
  if (!buttons.length) return;
  const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
  buttons[nextFocusIndex(current, buttons.length, backward)].focus();
}

// setupで登録する: 会話履歴ポップアップのEscより先に呼ばれ、ポップアップは閉じない
const onKeyDown = modalKeyGuard({ isOpen: () => open.value, cancel: () => store.cancelDelete(), moveFocus });
if (typeof window !== "undefined") window.addEventListener("keydown", onKeyDown, true);
onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown, true));

watch(open, async (isOpen) => {
  if (!isOpen) return;
  await nextTick();
  cancelButton.value?.focus();
});

useModal(() => open.value, () => store.cancelDelete());
</script>

<template>
  <div v-if="view" class="overlay" @click.self="store.cancelDelete()">
    <div ref="dialog" class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="chat-delete-title">
      <div class="head">
        <span id="chat-delete-title">{{ t(view.all ? "chat.history.delete.allTitle" : "chat.history.delete.title") }}</span>
        <button class="close" :aria-label="t('chat.history.delete.cancel')" @click="store.cancelDelete()">
          <X :size="14" />
        </button>
      </div>
      <div class="body">
        <p class="message">{{ view.message }}</p>
        <div v-if="view.kept" class="msgbox">
          <Info :size="13" />
          <span>{{ t("chat.history.delete.keep", { count: view.kept }) }}</span>
        </div>
        <p class="note">{{ t("chat.history.delete.note") }}</p>
      </div>
      <div class="dfoot">
        <button class="btn primary" @click="store.confirmDelete()">{{ t(view.all ? "chat.history.delete.okAll" : "chat.history.delete.ok") }}</button>
        <button ref="cancelButton" class="btn" @click="store.cancelDelete()">{{ t("chat.history.delete.cancel") }}</button>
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
  width: min(380px, 94vw);
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  overflow: hidden;
  color: var(--ui-text);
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
.body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 16px;
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.message {
  margin: 0;
  font-size: 12px;
}
.note {
  margin: 0;
  font-size: 10px;
  color: var(--ui-muted);
}
.msgbox {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 7px 9px;
  border-radius: 4px;
  background: var(--info-bg);
  color: var(--info-fg);
  font-size: 10px;
  line-height: 1.5;
}
.dfoot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 10px 16px;
  border-top: 1px solid var(--ribbon-line);
}
.btn {
  min-width: 72px;
  height: 26px;
  padding: 0 14px;
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  background: var(--card-bg);
  color: var(--ui-text);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.btn.primary {
  background: var(--acad-blue);
  border-color: var(--acad-blue);
  color: var(--card-bg);
}
</style>
