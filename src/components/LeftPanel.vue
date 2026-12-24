<script setup lang="ts">
// 左ドック (デザイン: 「左パネル(タブ式)」)。全高。幅は右端のドラッグで変え、折りたためる。
// タブ行 + 「プロジェクト」= ProjectPanel / 「デバイス」= DevicePanel / 「エージェント」= ChatDock。
// プロジェクトとエージェントは v-show で常時マウントし、タブ切替で会話やストリーミングを
// 壊さない (デバイスタブは状態を持たないので v-if でよい)。
//
// chat.panelOpen="expanded" の意味は「左ドックのエージェントタブ表示」。
// 浮き入力カード (CanvasView の ChatPanel) の送信/展開もこの状態を立てるので、
// ここで panelOpen ⇔ leftPanelTab を同期する。
import { ChevronLeft, ChevronRight, History, LoaderCircle, Minus } from "lucide-vue-next";
import { computed, watch } from "vue";
import { useI18n } from "vue-i18n";
import { usePanelWidth } from "../composables/panelWidth";
import { usePopover } from "../composables/popover";
import { useChatStore } from "../stores/chat";
import { useSettingsStore } from "../stores/settings";
import { useUiStore, type LeftPanelTab } from "../stores/ui";
import { isPanelSheet } from "../canvas/sheets";
import { useDocumentStore } from "../stores/document";
import ChatDock from "./chat/ChatDock.vue";
import ChatHistoryPopup from "./chat/ChatHistoryPopup.vue";
import DevicePanel from "./DevicePanel.vue";
import PanelPartsPanel from "./PanelPartsPanel.vue";
import ProjectPanel from "./ProjectPanel.vue";

const { t } = useI18n();
const chat = useChatStore();
const ui = useUiStore();
const settings = useSettingsStore();
const store = useDocumentStore();

const { width, collapsed, setCollapsed, startResize } = usePanelWidth("madake.leftPanel");

const { open: historyOpen, toggle: toggleHistory, close: closeHistory } = usePopover();

/** 盤レイアウトシートを開いているあいだだけ「未配置部品」タブを出す (M4 §8)。 */
const panelSheet = computed(() => isPanelSheet(store.activeSheet));

const tabs = computed<{ id: LeftPanelTab; label: string }[]>(() => [
  { id: "project", label: t("leftPanel.project") },
  // デバイスナビゲータ (spec §10): 参照記号ツリーで機能単位まで展開する
  { id: "devices", label: t("devices.tab") },
  ...(panelSheet.value ? [{ id: "panel" as const, label: t("panel.tab") }] : []),
  { id: "chat", label: t("leftPanel.agent") },
]);

// 接続バッジ: Claude Code CLIならCLIの検出、Anthropic APIならキーの保存状況を見る
const connected = computed(() => settings.agentReady(chat.detect !== null));
const chatTab = computed(() => ui.leftPanelTab === "chat");
// 並列エージェント: 開いていない会話も動くので、実行中の本数をタブ行に出す
const running = computed(() => chat.runningCount);

function selectTab(tab: LeftPanelTab) {
  // エージェント以外のタブへ移ったら浮き入力カードを出す (入力欄の二重表示を避ける)
  if (tab === "chat") {
    ui.openAgentTab();
    return;
  }
  ui.closeAgentTab();
  ui.setLeftPanelTab(tab);
}

function minimize() {
  selectTab("project");
}

// 外からタブが切り替わったら、折りたたんでいても中身を見せる
watch(
  () => ui.leftPanelTab,
  () => setCollapsed(false),
);

// 浮きカードからの送信/展開など、外から panelOpen が変わった場合もタブを合わせる。
watch(
  () => chat.panelOpen,
  (state) => {
    if (state === "expanded") {
      ui.setLeftPanelTab("chat");
      setCollapsed(false);
    }
    else if (ui.leftPanelTab === "chat") ui.setLeftPanelTab("project");
  },
);
</script>

<template>
  <aside class="left-panel" :class="{ collapsed }" :style="collapsed ? undefined : { width: `${width}px` }">
    <button
      v-if="collapsed"
      class="icon-btn reopen"
      :title="t('leftPanel.expandPanel')"
      @click="setCollapsed(false)"
    >
      <ChevronRight :size="13" />
    </button>
    <div
      v-else
      class="resizer"
      :title="t('leftPanel.resizeHint')"
      @pointerdown="startResize"
      @dblclick="setCollapsed(true)"
    />
    <div v-show="!collapsed" class="content">
    <div class="tabs" role="tablist" :aria-label="t('leftPanel.tabsLabel')">
      <button
        v-for="t in tabs"
        :key="t.id"
        class="tab"
        role="tab"
        :aria-selected="ui.leftPanelTab === t.id"
        :class="{ active: ui.leftPanelTab === t.id }"
        @click="selectTab(t.id)"
      >
        <span class="tab-label">{{ t.label }}</span>
        <span class="underline" />
      </button>
      <span class="spacer" />

      <button class="icon-btn" :title="t('leftPanel.collapsePanel')" @click="setCollapsed(true)">
        <ChevronLeft :size="13" />
      </button>

      <template v-if="chatTab">
        <span class="badge" :class="{ off: !connected }">
          <span class="dot" />
          {{ connected ? t("leftPanel.connected") : t("leftPanel.disconnected") }}
        </span>
        <span
          v-if="running > 0"
          class="badge running"
          :title="t('chat.parallel.runningBadgeTitle', { count: running })"
        >
          <LoaderCircle class="spin" :size="10" />
          {{ t("chat.parallel.runningBadge", { count: running }) }}
        </span>
        <button
          class="icon-btn"
          :title="t('leftPanel.history')"
          :aria-expanded="historyOpen"
          @click="toggleHistory()"
        >
          <History :size="13" />
        </button>
        <button class="icon-btn" :title="t('leftPanel.minimize')" @click="minimize">
          <Minus :size="13" />
        </button>
      </template>

      <template v-if="historyOpen">
        <div class="backdrop" @click="closeHistory()" />
        <ChatHistoryPopup class="history-popup" @close="closeHistory()" />
      </template>
    </div>

    <ProjectPanel v-show="ui.leftPanelTab === 'project'" />
    <DevicePanel v-if="ui.leftPanelTab === 'devices'" />
    <PanelPartsPanel v-if="ui.leftPanelTab === 'panel' && panelSheet" />
    <ChatDock v-show="chatTab" />
    </div>
  </aside>
</template>

<style scoped>
.left-panel {
  position: relative;
  flex: none;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--ribbon-bg);
  border-right: 1px solid var(--ribbon-line);
  color: var(--ui-text);
  user-select: none;
}

.left-panel.collapsed {
  width: 22px;
  align-items: center;
  padding-top: 6px;
}
.content {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.resizer {
  position: absolute;
  top: 0;
  bottom: 0;
  right: 0;
  width: 4px;
  cursor: col-resize;
  touch-action: none;
  z-index: 10;
}
.resizer:hover {
  background: var(--acad-blue);
}

/* タブ行 */
.tabs {
  position: relative;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  flex-shrink: 0;
  padding: 0 6px;
  background: var(--palette-head);
}
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 20;
}
/* タブ行の直下、履歴ボタン側 (右端) にぶら下げる */
.history-popup {
  position: absolute;
  top: calc(100% + 4px);
  right: 6px;
  max-width: calc(100% - 12px);
  z-index: 21;
}
.tab {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
  padding: 7px 7px 0;
  border: none;
  background: transparent;
  cursor: pointer;
}
.tab-label {
  font-size: 11px;
  font-weight: 600;
  color: var(--ui-muted);
  white-space: nowrap;
}
.tab.active .tab-label {
  font-weight: 700;
  color: var(--acad-blue);
}
.underline {
  width: 100%;
  height: 2px;
  background: transparent;
}
.tab.active .underline {
  background: var(--acad-blue);
}
.tab:hover .tab-label {
  color: var(--ui-text);
}
.tab.active:hover .tab-label {
  color: var(--acad-blue);
}
.spacer {
  flex: 1;
}
.icon-btn {
  display: flex;
  align-items: center;
  padding: 2px;
  border: none;
  background: transparent;
  color: var(--ui-muted);
  cursor: pointer;
}
.icon-btn:hover {
  color: var(--ui-text);
}
.badge {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--ok-bg);
  font-size: 10px;
  color: var(--ok-fg);
  white-space: nowrap;
}
.badge .dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--ok-fg);
}
.badge.off {
  background: var(--off-bg);
  color: var(--off-fg);
}
.badge.running {
  background: var(--sel-blue);
  color: var(--acad-blue);
  font-weight: 600;
}
.spin {
  animation: badge-spin 1s linear infinite;
}
@keyframes badge-spin {
  to {
    transform: rotate(360deg);
  }
}
.badge.off .dot {
  background: var(--off-fg);
}
</style>
