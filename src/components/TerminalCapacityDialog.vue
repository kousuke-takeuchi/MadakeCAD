<script setup lang="ts">
// 端子の容量のダイアログ (画面38)。保存先は部品DBの型番。
import { CircleX, Info, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useTerminalCapacityStore } from "../stores/terminalCapacity";
import { useUiStore } from "../stores/ui";
import { useModal } from "./modalRegistry";

const capacity = useTerminalCapacityStore();
const ui = useUiStore();
const { t } = useI18n();

const value = (event: Event) => (event.target as HTMLInputElement).value;

async function save() {
  const partNo = capacity.partNo;
  if ((await capacity.save()) !== null) ui.log(t("terminalCapacity.savedLog", { partNo }));
}

useModal(() => capacity.open, () => capacity.cancel());
</script>

<template>
  <div v-if="capacity.open" class="overlay" @click.self="capacity.cancel()">
    <div class="dialog" role="dialog" :aria-label="t('terminalCapacity.title')">
      <div class="dhead">
        <span>{{ t("terminalCapacity.title") }}</span>
        <button class="close" :title="t('terminalCapacity.close')" @click="capacity.cancel()"><X :size="14" /></button>
      </div>

      <div class="dbody">
        <div class="frow">
          <label for="tc-part">{{ t("terminalCapacity.partNo") }}</label>
          <input id="tc-part" class="input ro mono" :value="capacity.partNo" :title="capacity.partNo" readonly />
        </div>
        <div class="frow">
          <label for="tc-wires">{{ t("terminalCapacity.wires") }}</label>
          <input id="tc-wires" class="input num mono" :class="{ bad: capacity.wiresBad }" inputmode="numeric" :value="capacity.wires" @input="capacity.edit({ wires: value($event) })" />
          <span class="muted">{{ t("terminalCapacity.wiresUnit") }}</span>
        </div>
        <div class="frow">
          <label for="tc-sq">{{ t("terminalCapacity.sq") }}</label>
          <input id="tc-sq" class="input num mono" :class="{ bad: capacity.sqBad }" inputmode="decimal" :value="capacity.sq" @input="capacity.edit({ sq: value($event) })" />
          <span class="muted">sq</span>
        </div>
        <p class="caption">{{ t("terminalCapacity.note") }}</p>
        <label class="frow opt">
          <input type="checkbox" :checked="capacity.reflect" @change="capacity.edit({ reflect: ($event.target as HTMLInputElement).checked })" />
          {{ t("terminalCapacity.reflect", { count: capacity.count }) }}
        </label>
        <div v-if="capacity.wiresBad || capacity.sqBad" class="msgbox err">
          <CircleX :size="13" />
          <span><template v-if="capacity.wiresBad">{{ t("terminalCapacity.errWires") }}</template><br v-if="capacity.wiresBad && capacity.sqBad" /><template v-if="capacity.sqBad">{{ t("terminalCapacity.errSq") }}</template></span>
        </div>
        <div v-if="capacity.saveFailed" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ t("terminalCapacity.saveFailed") }}</span>
        </div>
        <div v-if="capacity.applyFailed" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ t("terminalCapacity.applyFailed") }}</span>
        </div>
        <div class="msgbox info">
          <Info :size="13" />
          <span>{{ t("terminalCapacity.dbNotice") }}</span>
        </div>
      </div>

      <div class="dfoot">
        <button class="btn primary" :disabled="!capacity.canSave" @click="save">{{ t("terminalCapacity.save") }}</button>
        <button class="btn" @click="capacity.cancel()">{{ t("terminalCapacity.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped src="./ruleDialogs.css"></style>
<style scoped>
.dialog { width: min(460px, 94vw); }
.frow label:not(.opt) { width: 160px; flex: none; }
.opt { cursor: pointer; }
.opt input { margin: 0; accent-color: var(--acad-blue); }
</style>
