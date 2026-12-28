<script setup lang="ts">
// 配線の引き直し (画面05)。接続は変えず、経路だけを引き直す。
import { CircleAlert, Info, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { isPanelSheet } from "../canvas/sheets";
import { useAutoToolsStore } from "../stores/autoTools";
import { keepImeEscape } from "./autoTools";
import { useModal } from "./modalRegistry";

const tools = useAutoToolsStore();
const { t } = useI18n();
const isOpen = () => tools.open === "reroute";
useModal(isOpen, () => tools.close());
</script>

<template>
  <div v-if="tools.open === 'reroute'" class="overlay" @keydown="keepImeEscape" @click.self="tools.close()">
    <div class="dialog auto" role="dialog" aria-modal="true" aria-labelledby="reroute-title">
      <div class="dhead">
        <span id="reroute-title">{{ t("autoTools.reroute") }}</span>
        <button class="close" :aria-label="t('sheetOps.close')" :title="t('sheetOps.close')" :disabled="tools.running" @click="tools.close()"><X :size="13" /></button>
      </div>
      <div class="dbody">
        <fieldset class="gbox">
          <legend>{{ t("autoTools.target") }}</legend>
          <label class="frow" :class="{ muted: !tools.selectedWires.length }">
            <input v-model="tools.target" type="radio" value="selected" :disabled="!tools.selectedWires.length" />
            {{ t("autoTools.selectedWires", { count: tools.selectedWires.length }) }}
          </label>
          <label class="frow">
            <input v-model="tools.target" type="radio" value="sheet" />{{ t("autoTools.currentSheet") }}
          </label>
          <div class="frow">
            <label class="frow"><input v-model="tools.target" type="radio" value="nets" />{{ t("autoTools.namedNets") }}</label>
            <input
              v-model="tools.netsText"
              class="input mono"
              :class="{ bad: tools.badNets.length }"
              :placeholder="t('autoTools.netsExample')"
              :aria-label="t('autoTools.namedNets')"
              @focus="tools.target = 'nets'"
            />
          </div>
        </fieldset>
        <div v-if="tools.badNets.length" class="msgbox err">
          <CircleAlert :size="12" />{{ t("autoTools.unknownNets", { nets: tools.badNets.join(", ") }) }}
        </div>
        <div v-if="!tools.sheet" class="msgbox err"><CircleAlert :size="12" />{{ t("autoTools.sheetDeleted") }}</div>
        <div v-else-if="isPanelSheet(tools.sheet)" class="msgbox err"><CircleAlert :size="12" />{{ t("autoTools.schematicOnly") }}</div>
        <div class="msgbox info"><Info :size="12" />{{ t("autoTools.rerouteNote") }}</div>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!tools.canReroute" @click="tools.reroute()">
          {{ t(tools.running ? "autoTools.running" : "autoTools.rerouteRun") }}
        </button>
        <button class="btn" :disabled="tools.running" @click="tools.close()">{{ t("sheetOps.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./autoDialog.css"></style>
<style scoped>
.auto { width: min(440px, 94vw); }
input[type="radio"] { margin: 0; accent-color: var(--acad-blue); }
</style>
