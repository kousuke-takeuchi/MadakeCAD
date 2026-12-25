<script setup lang="ts">
import { FilePlus, FolderOpen, Save, Settings, Undo2, Redo2 } from "lucide-vue-next";
import AppLogo from "./AppLogo.vue";
import { documentName, saveStateOf } from "./saveState";
import { computed, inject } from "vue";
import { useI18n } from "vue-i18n";
import { inTauri } from "../ipc";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { useRecoveryStore } from "../stores/recovery";
import { useFileActions } from "../composables/fileActions";
import { useProjectFileStore } from "../stores/projectFile";
import { useUiStore } from "../stores/ui";

const store = useDocumentStore();
const ui = useUiStore();
const projectFile = useProjectFileStore();
const controller = inject<EditorController>("controller")!;
const { t } = useI18n();

const emit = defineEmits<{ (e: "new"): void; (e: "open"): void; (e: "save"): void }>();

const documentTitle = computed(() =>
  documentName(projectFile.fileName, store.project?.name, t("file.untitled")),
);
const recovery = useRecoveryStore();
const files = useFileActions();
const saveState = computed(() =>
  saveStateOf(projectFile.path, projectFile.dirty, {
    failed: recovery.saveFailed,
    autosaved: recovery.autosaved?.revision === store.revision,
  }),
);
const autosavedAt = computed(() => {
  const at = new Date((recovery.autosaved?.time ?? 0) * 1000);
  return [at.getHours(), at.getMinutes()].map((n) => String(n).padStart(2, "0")).join(":");
});

async function undo() {
  await store.undo();
  controller.requestRedraw();
}
async function redo() {
  await store.redo();
  controller.requestRedraw();
}
</script>

<template>
  <div class="titlebar" data-tauri-drag-region>
    <!-- macOSのトラフィックライト分の余白 (Tauri実行時のみ) -->
    <div v-if="inTauri" class="traffic-space" />
    <div class="logo"><AppLogo :size="20" /></div>
    <div class="qat">
      <button :title="t('file.titleNew')" @click="emit('new')"><FilePlus :size="14" /></button>
      <button :title="t('file.titleOpen')" @click="emit('open')"><FolderOpen :size="14" /></button>
      <button :title="t('file.titleSave')" @click="emit('save')"><Save :size="14" /></button>
      <span class="qat-sep" />
      <button :title="t('titleBar.undo')" :disabled="!store.canUndo" @click="undo"><Undo2 :size="14" /></button>
      <button :title="t('titleBar.redo')" :disabled="!store.canRedo" @click="redo"><Redo2 :size="14" /></button>
    </div>
    <div class="doc-name" data-tauri-drag-region>
      <span class="name" :title="documentTitle" data-tauri-drag-region>MadakeCAD - [{{ documentTitle }}]</span>
      <button
        v-if="saveState === 'failed'"
        class="save-state failed"
        :title="t('file.saveAs')"
        @click="files.saveProjectAs()"
      >
        <span class="dot" />{{ t("recovery.stateFailed") }}
      </button>
      <button
        v-else-if="saveState === 'autosaved'"
        class="save-state"
        :title="t('file.titleSave')"
        @click="emit('save')"
      >
        <span class="dot" />{{ t("recovery.stateAutosaved", { time: autosavedAt }) }}
      </button>
      <button
        v-else-if="saveState === 'unsaved'"
        class="save-state unsaved"
        :title="t('file.titleSave')"
        @click="emit('save')"
      >
        <span class="dot" />{{ t("file.stateUnsaved") }}
      </button>
      <span v-else-if="saveState === 'saved'" class="save-state">
        <span class="dot" />{{ t("file.stateSaved") }}
      </span>
    </div>
    <div class="right-space">
      <button class="gear" :title="t('titleBar.settings')" @click="ui.settingsOpen = true"><Settings :size="14" /></button>
    </div>
  </div>
</template>

<style scoped>
.titlebar {
  display: flex;
  align-items: center;
  gap: 2px;
  height: 34px;
  padding: 0 8px;
  background: var(--tb-bg);
  user-select: none;
  flex: none;
}
.traffic-space { width: 70px; flex: none; }
.logo {
  width: 26px;
  height: 22px;
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 8px;
}
.qat { display: flex; align-items: center; gap: 2px; }
.qat button {
  width: 26px;
  height: 24px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tb-text);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.qat button:hover { background: rgba(255, 255, 255, 0.1); }
.qat button:disabled { opacity: 0.35; cursor: default; }
.qat-sep { width: 1px; height: 16px; background: rgba(255, 255, 255, 0.15); margin: 0 4px; }
.doc-name {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  color: var(--tb-text);
  white-space: nowrap;
}
/* 長いファイル名だけを省略し、保存状態は常に全体を表示する */
.name { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.save-state {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-left: 8px;
  padding: 0;
  border: none;
  background: transparent;
  font: inherit;
  font-size: 10px;
  color: var(--tb-text);
  opacity: 0.85;
}
button.save-state { cursor: pointer; }
.dot { width: 6px; height: 6px; border-radius: 50%; background: var(--ok-fg); }
.save-state.unsaved .dot { background: var(--warn-fg); }
.save-state.failed .dot { background: var(--err-fg); }
.right-space {
  width: 120px;
  flex: none;
  display: flex;
  justify-content: flex-end;
  align-items: center;
}
.gear {
  width: 26px;
  height: 24px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tb-text);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.gear:hover { background: rgba(255, 255, 255, 0.1); }
</style>
