<script setup lang="ts">
// 起動時の「図面の復元」ダイアログ (design/opendesign/screens/04-recovery.html)。
import { Info, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useFileActions } from "../composables/fileActions";
import { nativeDialogs } from "../composables/nativeDialogs";
import type { AutosaveEntry } from "../ipc";
import { fileNameOf } from "../stores/projectFile";
import { useRecoveryStore } from "../stores/recovery";
import { shortDateTime, useDialogKeys } from "./dialogKeys";
import { useModal } from "./modalRegistry";

const recovery = useRecoveryStore();
const files = useFileActions();
const { t } = useI18n();

const dialog = useDialogKeys(
  () => recovery.dialogOpen,
  () => recovery.later(),
);

const selected = computed(() => recovery.entries.find((e) => e.id === recovery.selectedId));
const targets = computed(() => (recovery.dialogOpen ? recovery.discardTargets() : []));

const nameOf = (e: AutosaveEntry) =>
  e.original_path ? fileNameOf(e.original_path) : e.project_name || t("file.untitled");
const folderOf = (path: string) => path.slice(0, path.length - fileNameOf(path).length);

async function discard() {
  const ids = recovery.discardTargets();
  if (await nativeDialogs.confirm(t("recovery.discardConfirm", { count: ids.length }))) {
    await recovery.discard(ids);
  }
}

async function restore() {
  if (selected.value) await recovery.restore(selected.value.id, () => files.confirmClose());
}

// 開いている間は、図面側のキー操作を止める (Esc はこのダイアログを閉じる)
useModal(() => recovery.dialogOpen, () => recovery.later());
</script>

<template>
  <div v-if="recovery.dialogOpen" class="rc-overlay">
    <div ref="dialog" class="rc-dialog recovery" role="dialog" aria-modal="true" aria-labelledby="recovery-title">
      <div class="rc-head">
        <span id="recovery-title">{{ t("recovery.title") }}</span>
        <button class="rc-close" :aria-label="t('recovery.close')" @click="recovery.later()"><X :size="13" /></button>
      </div>
      <div class="rc-body">
        <div class="rc-msg info"><Info :size="12" />{{ t(recovery.atStartup ? "recovery.lead" : "recovery.leadRemaining") }}</div>
        <table class="rc-table">
          <thead>
            <tr>
              <th />
              <th>{{ t("recovery.file") }}</th>
              <th>{{ t("recovery.autosavedAt") }}</th>
              <th>{{ t("recovery.savedAt") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="e in recovery.entries"
              :key="e.id"
              :class="{ sel: e.id === recovery.selectedId, off: !e.readable }"
              @click="recovery.selectedId = e.id"
            >
              <td>
                <input
                  type="checkbox"
                  :aria-label="nameOf(e)"
                  :checked="recovery.checked.includes(e.id)"
                  :disabled="!e.readable"
                  @change="recovery.toggle(e.id)"
                />
              </td>
              <td>
                {{ nameOf(e) }}
                <div v-if="e.original_path" class="rc-sub rc-mono">{{ folderOf(e.original_path) }}</div>
                <div v-else class="rc-sub">{{ t("recovery.neverSaved") }}</div>
                <div v-if="!e.readable" class="rc-sub">{{ t("recovery.unreadable") }}</div>
              </td>
              <td class="rc-mono">{{ shortDateTime(e.saved_at) }}</td>
              <td class="rc-mono">{{ e.file_time === null ? t("recovery.none") : shortDateTime(e.file_time) }}</td>
            </tr>
          </tbody>
        </table>
        <fieldset v-if="selected" class="rc-group">
          <legend>{{ t("recovery.contentTitle") }}</legend>
          <div class="rc-row">
            <span class="rc-label">{{ t("recovery.autosaveContent") }}</span>
            <span>{{ selected.summary ? t("recovery.summary", { ...selected.summary }) : t("recovery.unreadable") }}</span>
          </div>
          <div class="rc-row">
            <span class="rc-label">{{ t("recovery.savedContent") }}</span>
            <span v-if="selected.file_summary">{{ t("recovery.summary", { ...selected.file_summary }) }}</span>
            <span v-else>{{ selected.file_time === null ? t("recovery.none") : t("recovery.unreadable") }}</span>
          </div>
        </fieldset>
      </div>
      <div class="rc-foot">
        <button class="btn link" :disabled="!targets.length" @click="discard">{{ t("recovery.discard") }}</button>
        <button class="btn primary" :disabled="!selected?.readable || recovery.busy" @click="restore">
          {{ t("recovery.restore") }}
        </button>
        <button class="btn" @click="recovery.later()">{{ t("recovery.later") }}</button>
      </div>
    </div>
  </div>
</template>

<style src="./recoveryDialog.css"></style>
<style scoped>
.recovery { width: min(620px, 94vw); }
</style>
