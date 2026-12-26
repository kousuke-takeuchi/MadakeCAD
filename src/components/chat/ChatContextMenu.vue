<script setup lang="ts">
// 「コンテキストに追加」メニュー (デザイン: 「AIチャット - ポップアップ集」Pコンテキスト)。
// 入力フッタの+ボタンから開く。開閉は親が usePopover で持つ。
//
// 「図面から追加...」が挿し込むのはタグ文字列であって、
// 図面そのものには一切触れない (document storeは読み取りのみ)。
import { FileText, Paperclip } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { appendContextTag, drawingContextTag } from "../../composables/drawingContext";
import { pickAttachments } from "../../composables/chatDrop";
import { useDocumentStore } from "../../stores/document";
import { useUiStore } from "../../stores/ui";

const emit = defineEmits<{ close: [] }>();

const doc = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();

/** メニュー項目。並びはデザイン通り: 画像/ファイル → 図面。 */
const items = computed<{ icon: typeof Paperclip; label: string; action?: "attach" }[]>(() => [
  { icon: Paperclip, label: t("chat.context.attach"), action: "attach" },
  { icon: FileText, label: t("chat.context.fromDrawing") },
]);

function onFromDrawing() {
  const tag = drawingContextTag(doc.activeSheet, doc.selection);
  ui.setChatDraft(appendContextTag(ui.chatDraft, tag));
  emit("close");
}

/** 「画像/ファイルを追加...」: OSのファイル選択から添付する (.pen「添付デザイン」⑤)。 */
async function onAttach() {
  emit("close");
  try {
    await pickAttachments(t("chat.attach.filterName"));
  } catch (e) {
    ui.log(`AGENT   ${String(e)}`, "error");
  }
}

function onPick(item: { action?: "attach" }) {
  if (item.action === "attach") void onAttach();
  else onFromDrawing();
}
</script>

<template>
  <div class="context-menu">
    <div class="body">
      <div class="head">{{ t("chat.context.head") }}</div>

      <button
        v-for="item in items"
        :key="item.label"
        class="item"
        @click="onPick(item)"
      >
        <component :is="item.icon" :size="14" class="icon" />
        <span class="label">{{ item.label }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.context-menu {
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
}
.head {
  padding: 0 2px 2px;
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 1px;
  color: var(--ui-placeholder);
  white-space: nowrap;
}
.item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  padding: 8px 10px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--ui-text);
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.item:hover {
  background: var(--hover-bg);
}
.icon {
  flex-shrink: 0;
}
.label {
  font-size: 12px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
