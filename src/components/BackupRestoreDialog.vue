<script setup lang="ts">
// 「バックアップから復元」ダイアログ (design/opendesign/screens/04-recovery.html)。
import { TriangleAlert, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useFileActions } from "../composables/fileActions";
import type { BackupKind } from "../ipc";
import { fileNameOf } from "../stores/projectFile";
import { useRecoveryStore } from "../stores/recovery";
import { shortDateTime, useDialogKeys } from "./dialogKeys";
import { useModal } from "./modalRegistry";

const recovery = useRecoveryStore();
const files = useFileActions();
const { t } = useI18n();

const dialog = useDialogKeys(
  () => recovery.backup !== null,
  () => recovery.closeBackup(),
);

const kindKey: Record<BackupKind, string> = {
  current: "recovery.kindCurrent",
  bak: "recovery.kindBak",
  autosave: "recovery.kindAutosave",
};

// 開いている間は、図面側のキー操作を止める (Esc はこのダイアログを閉じる)
useModal(() => recovery.backup !== null, () => recovery.closeBackup());
</script>

<template>
  <div v-if="recovery.backup" class="rc-overlay" @click.self="recovery.closeBackup()">
    <div ref="dialog" class="rc-dialog backup" role="dialog" aria-modal="true" aria-labelledby="backup-title">
      <div class="rc-head">
        <span id="backup-title">{{ t("recovery.backupTitle", { name: fileNameOf(recovery.backup.path) }) }}</span>
        <button class="rc-close" :aria-label="t('recovery.close')" @click="recovery.closeBackup()"><X :size="13" /></button>
      </div>
      <div class="rc-body">
        <table class="rc-table">
          <thead>
            <tr>
              <th />
              <th>{{ t("recovery.kind") }}</th>
              <th>{{ t("recovery.time") }}</th>
              <th>{{ t("recovery.content") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="c in recovery.backup.candidates"
              :key="c.kind"
              :class="{ sel: c.kind === recovery.backup.selected, off: !c.readable }"
              @click="recovery.selectBackup(c.kind)"
            >
              <td>
                <input
                  type="radio"
                  name="backup-kind"
                  :aria-label="t(kindKey[c.kind])"
                  :checked="c.kind === recovery.backup.selected"
                  :disabled="!c.readable"
                  @change="recovery.selectBackup(c.kind)"
                />
              </td>
              <td>{{ t(kindKey[c.kind]) }}</td>
              <td class="rc-mono">{{ shortDateTime(c.time) }}</td>
              <td>{{ c.summary ? t("recovery.summaryShort", { ...c.summary }) : t("recovery.unreadable") }}</td>
            </tr>
          </tbody>
        </table>
        <div class="rc-msg warn"><TriangleAlert :size="12" />{{ t("recovery.backupWarning") }}</div>
      </div>
      <div class="rc-foot">
        <button
          class="btn primary"
          :disabled="!recovery.backup.selected || recovery.busy"
          @click="recovery.restoreBackup(() => files.confirmClose())"
        >
          {{ t("recovery.restore") }}
        </button>
        <button class="btn" @click="recovery.closeBackup()">{{ t("recovery.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style src="./recoveryDialog.css"></style>
<style scoped>
.backup { width: min(560px, 94vw); }
</style>
