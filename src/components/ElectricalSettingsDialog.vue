<script setup lang="ts">
// 電気の設定のダイアログ (design/opendesign/screens/42-electrical-settings.html)。
import { ChevronDown, ChevronRight, CircleX, TriangleAlert, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useElectricalSettingsStore, type ElectricalField } from "../stores/electricalSettings";
import { useUiStore } from "../stores/ui";
import { useModal } from "./modalRegistry";

const settings = useElectricalSettingsStore();
const ui = useUiStore();
const { t } = useI18n();

const FIELDS: ElectricalField[] = ["reduction", "drop", "voltage"];

/** 表は2つに分けて並べる。 */
const columns = computed(() => {
  const rows = settings.reference?.ampacity ?? [];
  const half = Math.ceil(rows.length / 2);
  return [rows.slice(0, half), rows.slice(half)];
});
const range = computed(() => {
  const rows = settings.reference?.ampacity ?? [];
  return { min: rows[0]?.sq, max: rows[rows.length - 1]?.sq };
});

const isBad = (field: ElectricalField) => settings.invalid.includes(field);
const input = (field: ElectricalField, event: Event) => settings.update(field, (event.target as HTMLInputElement).value);

async function apply() {
  if (await settings.apply()) ui.log(t("electricalSettings.savedLog"));
}

useModal(() => settings.open, () => settings.cancel());
</script>

<template>
  <div v-if="settings.open" class="overlay" @click.self="settings.cancel()">
    <div class="dialog" role="dialog" :aria-label="t('electricalSettings.title')">
      <div class="dhead">
        <span>{{ t("electricalSettings.title") }}</span>
        <button class="close" :title="t('electricalSettings.close')" @click="settings.cancel()"><X :size="14" /></button>
      </div>

      <div class="dbody">
        <p class="caption">{{ t("electricalSettings.caption") }}</p>

        <fieldset class="gbox">
          <legend>{{ t("electricalSettings.ampacityGroup") }}</legend>
          <div class="frow">
            <span>{{ t("electricalSettings.table") }}</span>
            <span>{{ t("electricalSettings.tableName") }}</span>
            <button class="linkbtn" :aria-expanded="settings.showTable" @click="settings.toggleTable()">
              <component :is="settings.showTable ? ChevronDown : ChevronRight" :size="11" />
              {{ t(settings.showTable ? "electricalSettings.hideTable" : "electricalSettings.showTable") }}
            </button>
          </div>
          <template v-if="settings.showTable">
            <div class="half">
              <table v-for="(rows, n) in columns" :key="n" class="tbl">
                <tr><th>{{ t("electricalSettings.sq") }}</th><th>{{ t("electricalSettings.amps") }}</th></tr>
                <tr v-for="row in rows" :key="row.sq"><td class="mono">{{ row.sq }}</td><td class="mono">{{ row.amps }}</td></tr>
              </table>
            </div>
            <p class="caption">{{ t("electricalSettings.tableNote", range) }}</p>
          </template>
          <div>
            <div class="frow">
              <label for="es-reduction">{{ t("electricalSettings.reduction") }}</label>
              <input id="es-reduction" class="input num mono" :class="{ bad: isBad('reduction') }" inputmode="decimal" :value="settings.draft.reduction" @input="input('reduction', $event)" />
              <span class="muted">{{ t("electricalSettings.reductionRange") }}</span>
            </div>
            <p class="caption hint">{{ t("electricalSettings.reductionHint") }}</p>
          </div>
        </fieldset>

        <fieldset class="gbox">
          <legend>{{ t("electricalSettings.dropGroup") }}</legend>
          <div>
            <div class="frow">
              <label for="es-drop">{{ t("electricalSettings.drop") }}</label>
              <input id="es-drop" class="input num mono" :class="{ bad: isBad('drop') }" inputmode="decimal" :value="settings.draft.drop" @input="input('drop', $event)" />
              <span class="muted">%</span>
            </div>
            <p class="caption hint">{{ t("electricalSettings.dropHint") }}</p>
          </div>
        </fieldset>

        <fieldset class="gbox">
          <legend>{{ t("electricalSettings.sourceGroup") }}</legend>
          <div>
            <div class="frow">
              <label for="es-voltage">{{ t("electricalSettings.voltage") }}</label>
              <input id="es-voltage" class="input num mono" :class="{ bad: isBad('voltage') }" inputmode="decimal" :value="settings.draft.voltage" @input="input('voltage', $event)" />
              <span class="muted">V</span>
            </div>
            <p class="caption hint">{{ t("electricalSettings.voltageHint") }}</p>
          </div>
        </fieldset>

        <div v-if="settings.invalid.length" class="msgbox err">
          <CircleX :size="13" />
          <span><template v-for="(field, n) in FIELDS.filter(isBad)" :key="field"><br v-if="n" />{{ t(`electricalSettings.errors.${field}`) }}</template></span>
        </div>
        <div v-if="settings.outdated" class="msgbox warn">
          <TriangleAlert :size="13" />
          <span>{{ t("electricalSettings.outdated") }}</span>
        </div>
        <div v-if="settings.saveError" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ settings.saveError }}</span>
        </div>
      </div>

      <div class="dfoot">
        <button class="btn reset" :disabled="!settings.canReset" @click="settings.reset()">{{ t("electricalSettings.reset") }}</button>
        <button class="btn primary" :disabled="!settings.canApply" @click="apply">{{ t("electricalSettings.apply") }}</button>
        <button class="btn" @click="settings.cancel()">{{ t("electricalSettings.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped src="./ruleDialogs.css"></style>
<style scoped>
.dialog { width: min(500px, 94vw); }
.gbox { display: flex; flex-direction: column; gap: 8px; margin: 0; padding: 8px 12px 12px; border: 1px solid var(--ribbon-line); border-radius: 4px; min-width: 0; }
.gbox legend { padding: 0 4px; font-size: 11px; font-weight: 600; }
.frow label { width: 120px; flex: none; }
.frow > span:first-child { width: 120px; flex: none; }
.frow > .muted { width: auto; }
.hint { margin-top: 3px; }
.half { display: flex; gap: 12px; align-items: flex-start; }
.half .tbl { flex: 1; }
.half .tbl th, .half .tbl td { padding: 2px 8px; text-align: right; }
.reset { margin-right: auto; }
</style>
