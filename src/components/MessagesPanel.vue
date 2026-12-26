<script setup lang="ts">
// メッセージの一覧 (デザイン: design/opendesign/screens/27-log-list.html)。
// 作図領域下部にドッキングするパネル。重要度のバッジは絞り込みのボタンを兼ねる。
import { CircleX, Info, TriangleAlert, X, type LucideIcon } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { copyText, formatTime, useMessagesStore, type Message } from "../stores/messages";
import type { Severity } from "../stores/severity";
import { useUiStore } from "../stores/ui";

const { t } = useI18n();
const messages = useMessagesStore();
const ui = useUiStore();

const SEVERITIES: readonly Severity[] = ["error", "warning", "info"];
const icons: Record<Severity, LucideIcon> = { error: CircleX, warning: TriangleAlert, info: Info };
const kindLabel = (severity: Severity) => t(`messages.${severity}`);

/** 押した位置。ドラッグで文字を選択したときは、行の選択を変えない。 */
let pressedAt: { x: number; y: number } | null = null;

function onMouseDown(ev: MouseEvent) {
  pressedAt = { x: ev.clientX, y: ev.clientY };
}

function onClick(ev: MouseEvent, message: Message) {
  const moved = pressedAt && Math.hypot(ev.clientX - pressedAt.x, ev.clientY - pressedAt.y) > 3;
  pressedAt = null;
  // ダブルクリックの2回目は語の選択なので、行の選択はそのまま
  if (moved || window.getSelection()?.toString()) return;
  messages.select(message.id);
}

/** 文字を選択しているあいだのCmd+Cは、図面の要素ではなく文字のコピーにする。 */
function onKeyDown(ev: KeyboardEvent) {
  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "c" && window.getSelection()?.toString()) {
    ev.stopPropagation();
  }
}

async function copy(rows: readonly Message[]) {
  try {
    await navigator.clipboard.writeText(copyText(rows, kindLabel));
  } catch (e) {
    ui.log(t("messages.copyFailed"), "error", String(e));
  }
}
</script>

<template>
  <div v-if="messages.panelOpen" class="panel messages" @keydown="onKeyDown">
    <div class="head">
      <span class="title">{{ t("messages.title") }}</span>
      <button
        v-for="sv in SEVERITIES"
        :key="sv"
        class="badge"
        :class="[sv, { sel: !messages.hidden.has(sv) }]"
        :aria-pressed="!messages.hidden.has(sv)"
        @click="messages.toggleSeverity(sv)"
      >
        <component :is="icons[sv]" :size="10" />{{ t("messages.count", { kind: kindLabel(sv), count: messages.counts[sv] }) }}
      </button>
      <span class="spacer" />
      <button v-if="messages.selected" class="link" @click="copy([messages.selected])">{{ t("messages.copy") }}</button>
      <template v-if="messages.rows.length">
        <button class="link" @click="copy(messages.rows)">{{ t("messages.copyAll") }}</button>
        <button class="link" @click="ui.clearLog()">{{ t("messages.clear") }}</button>
      </template>
      <button class="close" :title="t('messages.close')" :aria-label="t('messages.close')" @click="messages.close()">
        <X :size="12" />
      </button>
    </div>
    <div v-if="messages.rows.length" class="cols">
      <span class="time">{{ t("messages.time") }}</span>
      <span class="kind">{{ t("messages.kind") }}</span>
      <span class="text">{{ t("messages.text") }}</span>
    </div>
    <div class="rows">
      <!-- ボタン要素は文字をドラッグで選択できないので、role="button"の行にする -->
      <div
        v-for="m in messages.rows"
        :key="m.id"
        class="row"
        :class="{ on: m.id === messages.selectedId }"
        role="button"
        tabindex="0"
        :aria-pressed="m.id === messages.selectedId"
        :title="m.detail"
        @mousedown="onMouseDown"
        @click="onClick($event, m)"
        @keydown.enter.prevent="messages.select(m.id)"
        @keydown.space.prevent="messages.select(m.id)"
      >
        <span class="time">{{ formatTime(m.time) }}</span>
        <span class="kind" :class="m.severity">
          <component :is="icons[m.severity]" :size="12" />{{ kindLabel(m.severity) }}
        </span>
        <span class="text">{{ m.text }}</span>
      </div>
      <div v-if="!messages.rows.length" class="empty">
        {{ t(messages.items.length ? "messages.filtered" : "messages.empty") }}
      </div>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  max-height: 180px;
  display: flex;
  flex-direction: column;
  background: var(--palette-bg);
  border-top: 1px solid var(--ribbon-line);
}
.head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  background: var(--palette-head);
}
.title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
.badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 10px;
  font-weight: 600;
  white-space: nowrap;
  border: none;
  border-radius: 999px;
  padding: 1px 8px;
  cursor: pointer;
}
.badge.sel { outline: 1.5px solid currentColor; }
.badge.error { color: var(--err-fg); background: var(--err-bg); }
.badge.warning { color: var(--warn-fg); background: var(--warn-bg); }
.badge.info { color: var(--info-fg); background: var(--info-bg); }
.spacer { flex: 1; }
.link {
  border: none;
  background: transparent;
  padding: 0 4px;
  font-size: 11px;
  font-weight: 600;
  color: var(--acad-blue);
  cursor: pointer;
}
.close {
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
}
.cols {
  display: flex;
  gap: 8px;
  padding: 3px 10px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
  background: var(--input-bg);
  border-bottom: 1px solid var(--ribbon-line);
}
.rows { overflow-y: auto; }
.row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 4px 10px;
  font-size: 11px;
  color: var(--ui-text);
  border-bottom: 1px solid var(--ribbon-line);
  user-select: text;
  -webkit-user-select: text;
  cursor: default;
}
.row:hover { background: var(--hover-bg); }
.row.on { background: var(--sel-blue); }
.time { width: 56px; flex: none; }
.row .time { font-family: var(--mono-font); font-size: 10px; color: var(--ui-muted); }
.kind { width: 72px; flex: none; }
.row .kind { display: flex; align-items: center; gap: 4px; }
.kind.error { color: var(--err-fg); }
.kind.warning { color: var(--warn-fg); }
.kind.info { color: var(--info-fg); }
.text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.empty { padding: 4px 10px; font-size: 11px; color: var(--ui-muted); }
</style>
