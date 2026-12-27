<script setup lang="ts">
// 古い形式のファイルを開いた後の確認のダイアログ (画面37)。
import { Info, TriangleAlert, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useConversionStore } from "../stores/conversion";
import { useUiStore } from "../stores/ui";
import { useDialogKeys } from "./dialogKeys";
import { useModal } from "./modalRegistry";

const conversion = useConversionStore();
const ui = useUiStore();
const { t } = useI18n();
const isOpen = () => conversion.fileName !== null;
const dialog = useDialogKeys(isOpen, () => conversion.close());
useModal(isOpen, () => conversion.close());

async function copy() {
  try {
    await navigator.clipboard.writeText(conversion.copyText);
  } catch (e) {
    ui.log(t("messages.copyFailed"), "error", String(e));
  }
}
</script>

<template>
  <div v-if="conversion.fileName !== null" class="overlay">
    <div ref="dialog" class="dialog" role="dialog" aria-modal="true" aria-labelledby="conversion-title">
      <div class="head">
        <span id="conversion-title">{{ t("conversion.title") }}</span>
        <button class="close" :aria-label="t('conversion.close')" @click="conversion.close()"><X :size="13" /></button>
      </div>
      <div class="body">
        <div>{{ t("conversion.intro", { name: conversion.fileName }) }}</div>
        <b>{{ conversion.summary }}</b>
        <div class="list">
          <div v-for="(item, i) in conversion.items" :key="i" class="item">
            <span class="kind">
              <span class="badge" :class="item.kind">
                <component :is="item.kind === 'needs_check' ? TriangleAlert : Info" :size="10" />{{ t(`conversion.kind.${item.kind}`) }}
              </span>
            </span>
            <span class="message">{{ item.message }}</span>
          </div>
        </div>
        <div class="note">
          {{ t("conversion.unchanged") }}<template v-if="conversion.keptCopy">{{ t("conversion.kept", { name: conversion.keptCopy }) }}</template>
          <br />{{ t("conversion.later") }}
        </div>
      </div>
      <div class="dfoot">
        <button class="btn copy" @click="copy">{{ t("conversion.copy") }}</button>
        <button class="btn primary" @click="conversion.close()">{{ t("conversion.ok") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 120;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--scrim);
}
.dialog {
  width: min(640px, 94vw);
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  overflow: hidden;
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
.close { display: flex; border: none; background: transparent; padding: 0; color: var(--ui-muted); cursor: pointer; }
.body { display: flex; flex-direction: column; gap: 8px; padding: 16px; font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
.list { max-height: 240px; overflow-y: auto; background: var(--card-bg); border: 1px solid var(--ribbon-line); user-select: text; -webkit-user-select: text; }
.item { display: flex; align-items: flex-start; gap: 8px; padding: 4px 8px; font-size: 11px; line-height: 1.5; border-bottom: 1px solid var(--ribbon-line); }
.kind { width: 86px; flex: none; }
.badge { display: inline-flex; align-items: center; gap: 4px; padding: 1px 8px; border-radius: 999px; font-size: 10px; font-weight: 600; white-space: nowrap; }
.badge.needs_check { color: var(--warn-fg); background: var(--warn-bg); }
.badge.changed { color: var(--info-fg); background: var(--info-bg); }
.message { flex: 1; min-width: 0; }
.note { font-size: 11px; color: var(--ui-muted); }
.dfoot { display: flex; justify-content: flex-end; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--ribbon-line); }
.btn {
  height: 26px;
  padding: 0 14px;
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  background: var(--card-bg);
  color: var(--ui-text);
  font-size: 11px;
  cursor: pointer;
}
.btn.primary { background: var(--acad-blue); border-color: var(--acad-blue); color: var(--card-bg); }
.btn.copy { margin-right: auto; }
</style>
