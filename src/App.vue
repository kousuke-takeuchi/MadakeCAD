<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import EditorLayout from "./components/EditorLayout.vue";
import { closeGuard } from "./composables/closeGuard";
import { useFileActions } from "./composables/fileActions";
import { useDocumentStore } from "./stores/document";
import { useProjectFileStore } from "./stores/projectFile";
import { useRecoveryStore } from "./stores/recovery";

const store = useDocumentStore();
const projectFile = useProjectFileStore();
const files = useFileActions();
const recovery = useRecoveryStore();
const { t } = useI18n();
const ready = ref(false);
const error = ref<string | null>(null);
let detachCloseGuard: (() => void) | null = null;

onMounted(async () => {
  try {
    await store.bootstrap();
    // 起動時の図面を「保存済み」の基準にし、最近使ったファイルを読む
    projectFile.attach();
    // 保存先と未保存の有無はアプリ側が持つ (知らせを受け、いまの状態を読む)
    await projectFile.connect();
    // ウィンドウを閉じる / リロードするときも未保存の編集を確認する
    detachCloseGuard = await closeGuard.install({
      dirty: () => projectFile.dirty,
      // 閉じることが決まったら自動保存を消す (残るのは異常終了のときだけにする)
      confirmDiscard: async () => {
        const close = await files.confirmClose();
        if (close) await recovery.closing();
        return close;
      },
    });
    ready.value = true;
    // 自動保存を始め、前回残った自動保存があれば復元のダイアログを出す
    recovery.start();
    void recovery.checkStartup();
  } catch (e) {
    error.value = String(e);
  }
});

onBeforeUnmount(() => {
  recovery.stop();
  detachCloseGuard?.();
  detachCloseGuard = null;
});
</script>

<template>
  <EditorLayout v-if="ready" />
  <div v-else class="boot">
    <p v-if="error" class="boot-error">{{ t("app.bootError", { error }) }}</p>
    <p v-else>{{ t("app.loading") }}</p>
  </div>
</template>

<style>
/* AutoCAD Electrical風ライトテーマのUIトークン (Pencilデザイン準拠) */
:root {
  --tb-bg: #2a2e34;
  --tb-text: #d8dbde;
  --model-bg: #212830;
  --ribbon-strip: #dfe3e7;
  --ribbon-bg: #f2f4f5;
  --ribbon-line: #c6cbd1;
  --ribbon-label: #5a6068;
  --ui-text: #2b2f33;
  --ui-muted: #6b7178;
  --palette-bg: #f7f8f9;
  --palette-head: #d9dde1;
  --sel-blue: #cce4f7;
  --acad-blue: #1f6fbf;
  --status-bg: #d8dce0;
  --hover-bg: #e4e8ec;
  --card-bg: #ffffff;
  --input-bg: #fafafa;
  --ui-placeholder: #8a9099;
  --ok-fg: #1f8a4c;
  --ok-bg: #f0fdf4;
  --warn-fg: #d97706;
  --warn-bg: #fff7ed;
  --err-fg: #dc2626;
  --err-bg: #fef2f2;
  --off-fg: #9ca3af;
  --off-bg: #f3f4f6;
  --info-fg: #1d4ed8;
  --info-bg: #eff6ff;
  /* 注記色トークン (G4) の見本 = 紙に刷られる色。図面の描画色は
     canvas/theme.ts の textColors (画面) と text_style.rs の TEXT_COLORS (紙) */
  --note-default: #202020;
  --note-accent: #0000c0;
  --note-warning: #c00000;
  --note-success: #008040;
  --note-muted: #808080;
  --ribbon-icon: #4a6fa5;
  --icon-wire: #c0392b;
  --icon-edit: #b7791f;
  --mono-font: "JetBrains Mono", "SF Mono", Menlo, monospace;
  /* 作図領域に浮かぶ吹き出し (theme.ts の chipBg / chipBorder / chipText と同じ色。作図領域は常に暗い) */
  --canvas-chip-bg: rgba(46, 51, 59, 0.9);
  --canvas-chip-border: #1f6fbf;
  --canvas-chip-text: #e8eaec;
  --shadow-popup: 0 6px 18px #00000028;
  --shadow-panel: 0 6px 22px #00000030;
  --shadow-panel-lg: 0 8px 28px #00000038;
  --scrim: #00000059;
  /* ロゴ (電球×真竹)。ダーク背景(タイトルバー)用。ライト背景では
     --logo-bulb: #1F6FBF / --logo-bamboo: #1F8A4C を上書きする */
  --logo-bulb: #4a9eff;
  --logo-bamboo: #2ca866;
}
html, body, #app {
  margin: 0;
  padding: 0;
  height: 100%;
  font-family: "Hiragino Kaku Gothic ProN", "Noto Sans JP", sans-serif;
  background: var(--ribbon-bg);
  color: var(--ui-text);
}
* { box-sizing: border-box; }
</style>

<style scoped>
.boot {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100vh;
  font-size: 13px;
  color: var(--ui-muted);
}
.boot-error { color: #c0392b; }
</style>
