<script setup lang="ts">
// 部品の並べ直し (画面05)。並び順を保って整列し、全ての配線を引き直す。
import { CircleAlert, Info, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { isPanelSheet } from "../canvas/sheets";
import { useAutoToolsStore } from "../stores/autoTools";
import { useDocumentStore } from "../stores/document";
import { keepImeEscape } from "./autoTools";
import { useModal } from "./modalRegistry";

const tools = useAutoToolsStore();
const doc = useDocumentStore();
const { t } = useI18n();
const isOpen = () => tools.open === "arrange";
useModal(isOpen, () => tools.close());

/** 並べ直せるのは回路図シートだけ。 */
const sheets = computed(() => (doc.project?.sheets ?? []).filter((s) => !isPanelSheet(s)));
</script>

<template>
  <div v-if="tools.open === 'arrange'" class="overlay" @keydown="keepImeEscape" @click.self="tools.close()">
    <div class="dialog auto" role="dialog" aria-modal="true" aria-labelledby="arrange-title">
      <div class="dhead">
        <span id="arrange-title">{{ t("autoTools.arrange") }}</span>
        <button class="close" :aria-label="t('sheetOps.close')" :title="t('sheetOps.close')" :disabled="tools.running" @click="tools.close()"><X :size="13" /></button>
      </div>
      <div class="dbody">
        <fieldset class="gbox">
          <legend>{{ t("autoTools.target") }}</legend>
          <label class="frow">
            <span class="flabel">{{ t("autoTools.sheet") }}</span>
            <select v-model="tools.sheetId" class="input">
              <option v-for="s in sheets" :key="s.id" :value="s.id">
                {{ s.id === doc.activeSheet?.id ? t("autoTools.sheetCurrent", { name: s.name }) : s.name }}
              </option>
            </select>
          </label>
        </fieldset>
        <fieldset class="gbox">
          <legend>{{ t("autoTools.placement") }}</legend>
          <label class="frow">
            <span class="flabel">{{ t("autoTools.width") }}</span>
            <input v-model="tools.width" class="input short mono" :class="{ bad: tools.widthProblem }" inputmode="decimal" />mm
          </label>
          <p class="fhint">{{ t("autoTools.widthHint") }}</p>
        </fieldset>
        <div v-if="tools.widthProblem" class="msgbox err"><CircleAlert :size="12" />{{ t(`autoTools.widthError.${tools.widthProblem}`) }}</div>
        <div v-if="!tools.sheet" class="msgbox err"><CircleAlert :size="12" />{{ t("autoTools.sheetDeleted") }}</div>
        <div class="msgbox info"><Info :size="12" />{{ t("autoTools.arrangeNote") }}</div>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!tools.canArrange" @click="tools.arrange()">
          {{ t(tools.running ? "autoTools.running" : "autoTools.arrangeRun") }}
        </button>
        <button class="btn" :disabled="tools.running" @click="tools.close()">{{ t("sheetOps.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./autoDialog.css"></style>
<style scoped>
.auto { width: min(440px, 94vw); }
</style>
