<script setup lang="ts">
// 会話履歴ポップアップ (デザイン: 「AIチャット - ポップアップ集」P会話履歴)。
// 左ドックのタブ行の履歴ボタンから開く。開閉は親が usePopover で持ち、
// ここは中身と「選んだ / 新規」の通知だけを担当する。
//
// 各行の色ドットは、その会話が図面へ入れる編集のハイライト色 (並列エージェント:
// 複数の会話が同時に走るので色で見分ける)。応答中の会話にはスピナーが付き、
// 開いていない会話が動いていることもここで分かる。
import { LoaderCircle, Plus, Trash2 } from "lucide-vue-next";
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import {
  conversationMeta,
  conversationTitle,
  sortedConversations,
  useChatStore,
} from "../../stores/chat";
import ChatHistoryMenu from "./ChatHistoryMenu.vue";

const emit = defineEmits<{ close: [] }>();

const { t } = useI18n();
const store = useChatStore();

// 「N分前」の基準時刻はポップアップを開いた瞬間で固定する
// (再描画のたびに Date.now() を読むと、リストの表示が理由もなく揺れる)。
const now = Date.now();

const rows = computed(() =>
  sortedConversations(store.conversations).map((conversation) => ({
    id: conversation.id,
    title: conversationTitle(conversation),
    meta: conversationMeta(conversation, now),
    active: conversation.id === store.activeId,
    color: store.conversationColors[conversation.id],
    running: !!store.running[conversation.id],
  })),
);

function onNew() {
  store.newConversation();
  emit("close");
}

function onPick(id: string) {
  store.setActive(id);
  emit("close");
}

// 削除は確認してから。ポップアップは開いたままにし、会話も切り替えない
const menu = ref<{ id: string; x: number; y: number } | null>(null);

function onContextMenu(event: MouseEvent, id: string) {
  menu.value = { id, x: event.clientX, y: event.clientY };
}

function onMenuOpen(id: string) {
  menu.value = null;
  onPick(id);
}

function onDelete(id: string) {
  menu.value = null;
  store.requestDelete({ kind: "one", id });
}
</script>

<template>
  <div class="history-popup">
    <div class="body">
      <div class="head-row">
        <span class="head">{{ t("chat.history.head") }}</span>
        <button class="new" @click="onNew">
          <Plus :size="11" />
          <span>{{ t("chat.history.new") }}</span>
        </button>
      </div>

      <div
        v-for="row in rows"
        :key="row.id"
        class="row"
        :class="{ active: row.active }"
        @contextmenu.prevent="onContextMenu($event, row.id)"
      >
        <button class="row-open" @click="onPick(row.id)">
          <span class="row-head">
            <span
              class="row-dot"
              :style="{ background: row.color }"
              :title="t('chat.history.colorDot')"
            />
            <span class="row-title">{{ row.title }}</span>
            <LoaderCircle
              v-if="row.running"
              class="row-spin"
              :size="11"
              :style="{ color: row.color }"
              :aria-label="t('chat.history.runningRow')"
            />
          </span>
          <span class="row-meta">{{ row.meta }}</span>
        </button>
        <button
          v-if="!row.running"
          class="row-delete"
          :title="t('chat.history.delete.row')"
          :aria-label="t('chat.history.delete.row')"
          @click="onDelete(row.id)"
        >
          <Trash2 :size="12" />
        </button>
      </div>
      <div v-if="!rows.length" class="empty">{{ t("chat.history.empty") }}</div>
    </div>
    <div v-if="store.deletableIds.length" class="foot">
      <button class="delete-all" @click="store.requestDelete({ kind: 'all' })">
        <Trash2 :size="11" />
        <span>{{ t("chat.history.delete.all") }}</span>
      </button>
    </div>
    <ChatHistoryMenu
      v-if="menu"
      :x="menu.x"
      :y="menu.y"
      :running="!!store.running[menu.id]"
      @open="onMenuOpen(menu.id)"
      @remove="onDelete(menu.id)"
      @close="menu = null"
    />
  </div>
</template>

<style scoped>
.history-popup {
  width: 300px;
  display: flex;
  flex-direction: column;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 12px;
  box-shadow: var(--shadow-popup);
  overflow: hidden;
}
.body {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 10px 8px;
  max-height: 360px;
  overflow-y: auto;
}
.head-row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 2px;
}
.head {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 1px;
  color: var(--ui-placeholder);
  white-space: nowrap;
}
.new {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
  padding: 3px 8px;
  border: none;
  border-radius: 4px;
  background: var(--hover-bg);
  color: var(--ui-text);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.new:hover {
  background: var(--palette-head);
}
.row {
  position: relative;
  border-radius: 8px;
}
.row:hover {
  background: var(--off-bg);
}
.row.active {
  background: var(--hover-bg);
}
.row-open {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  width: 100%;
  padding: 8px 10px;
  border: none;
  border-radius: 8px;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}
/* ごみ箱はポインタを重ねた行と、キー操作で選択した行だけに見せる (Tabで届くように透明で置く) */
.row-delete {
  position: absolute;
  top: 8px;
  right: 10px;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  background: var(--card-bg);
  color: var(--ui-muted);
  cursor: pointer;
  opacity: 0;
}
.row:hover .row-delete,
.row:focus-within .row-delete {
  opacity: 1;
}
.row:hover .row-head,
.row:focus-within .row-head {
  padding-right: 26px;
}
.foot {
  margin: 0 8px;
  padding: 8px 4px;
  border-top: 1px solid var(--ribbon-line);
}
.delete-all {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--err-fg);
  font: inherit;
  font-size: 11px;
  cursor: pointer;
}
/* 色ドット + タイトル + 応答中スピナー */
.row-head {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  min-height: 20px;
}
.row-dot {
  width: 8px;
  height: 8px;
  flex-shrink: 0;
  border-radius: 50%;
}
.row-title {
  flex: 1;
  font-size: 12px;
  color: var(--ui-text);
  overflow-wrap: anywhere;
}
.row.active .row-title {
  font-weight: 600;
}
.row-spin {
  flex-shrink: 0;
  animation: row-spin 1s linear infinite;
}
@keyframes row-spin {
  to {
    transform: rotate(360deg);
  }
}
.row-meta {
  font-size: 10px;
  color: var(--ui-placeholder);
  white-space: nowrap;
}
.empty {
  padding: 8px 10px;
  font-size: 11px;
  color: var(--ui-muted);
}
</style>
