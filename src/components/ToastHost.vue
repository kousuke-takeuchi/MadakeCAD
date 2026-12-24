<script setup lang="ts">
// トーストの置き場。高さ0の行として作図領域の直下に置き、そこから上へ積む。
// 更新の通知カードも同じ列の一番下に置く (高さが変わっても、トーストが上に重ならない)。
import { CircleCheck, CircleX, Info, TriangleAlert, X, type LucideIcon } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useToastsStore, type ToastAction, type ToastKind } from "../stores/toasts";
import UpdateNotice from "./UpdateNotice.vue";

const toasts = useToastsStore();
const { t } = useI18n();

const icons: Record<ToastKind, LucideIcon> = {
  err: CircleX,
  warn: TriangleAlert,
  ok: CircleCheck,
  info: Info,
};

function runAction(id: number, action: ToastAction) {
  toasts.dismiss(id);
  action.run();
}
</script>

<template>
  <div class="toast-anchor">
    <div class="toast-stack">
      <div
        v-for="item in toasts.visible"
        :key="item.id"
        class="toast"
        :class="item.kind"
        :role="item.kind === 'err' ? 'alert' : 'status'"
      >
        <component :is="icons[item.kind]" :size="14" class="state-icon" />
        <div class="content">
          <div class="title">{{ item.title }}</div>
          <div v-if="item.body" class="body">{{ item.body }}</div>
          <div v-if="item.actions.length" class="actions">
            <button v-for="a in item.actions" :key="a.label" class="link" @click="runAction(item.id, a)">
              {{ a.label }}
            </button>
          </div>
        </div>
        <button class="close" :title="t('toast.close')" :aria-label="t('toast.close')" @click="toasts.dismiss(item.id)">
          <X :size="12" />
        </button>
      </div>
      <UpdateNotice />
    </div>
  </div>
</template>

<style scoped>
.toast-anchor { position: relative; height: 0; flex: none; }
.toast-stack {
  position: absolute;
  right: 14px;
  bottom: 12px;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  /* カードの間のすき間は、下の作図領域がクリックを受け取る */
  pointer-events: none;
}
/* 重なりの順はカードごとに決める: トーストはダイアログより手前、更新の通知は奥 */
.toast {
  position: relative;
  z-index: 150;
  pointer-events: auto;
  display: flex;
  gap: 10px;
  align-items: flex-start;
  width: 340px;
  padding: 9px 10px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-left: 3px solid var(--err-fg);
  border-radius: 4px;
  box-shadow: var(--shadow-popup);
}
.toast.warn { border-left-color: var(--warn-fg); }
.toast.ok { border-left-color: var(--ok-fg); }
.toast.info { border-left-color: var(--info-fg); }
.state-icon { flex: none; }
.toast.err .state-icon { color: var(--err-fg); }
.toast.warn .state-icon { color: var(--warn-fg); }
.toast.ok .state-icon { color: var(--ok-fg); }
.toast.info .state-icon { color: var(--info-fg); }
.content { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
.body { margin-top: 2px; font-size: 10px; line-height: 1.5; color: var(--ui-muted); }
.actions { display: flex; gap: 10px; margin-top: 5px; }
.link {
  border: none;
  background: transparent;
  padding: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--acad-blue);
  cursor: pointer;
}
.close {
  display: flex;
  flex: none;
  border: none;
  background: transparent;
  padding: 0;
  color: var(--ui-muted);
  cursor: pointer;
}
</style>
