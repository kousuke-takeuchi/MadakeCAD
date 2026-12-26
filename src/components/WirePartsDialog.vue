<script setup lang="ts">
// 電線品番表ダイアログ (design/opendesign/screens/28-wire-part-table.html)。
// 編集は下書きの上だけで行い、「保存」で set_wire_parts コマンドを1回実行する。
import { CircleX, Download, Info, Plus, Trash2, TriangleAlert, Upload, X } from "lucide-vue-next";
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { WIRE_COLORS } from "../canvas/wireParts";
import { nativeDialogs } from "../composables/nativeDialogs";
import { useUiStore } from "../stores/ui";
import { colorKeyOf, colorValueOf, useWirePartTableStore, type WirePartField } from "../stores/wireParts";
import { useModal } from "./modalRegistry";

const table = useWirePartTableStore();
const ui = useUiStore();
const { t } = useI18n();
const fileInput = ref<HTMLInputElement | null>(null);
/** 線色を手で入力している行と、その文字列 (入力の途中で一覧の表記に置き換えない)。 */
const typing = ref<{ row: number; text: string } | null>(null);

const invalid = computed(() => table.errors.length > 0);

const colorLabel = (key: string) => t(`properties.colors.${key}`);

function shownColor(row: number, color: string): string {
  if (typing.value?.row === row) return typing.value.text;
  const key = colorKeyOf(color);
  return key ? colorLabel(key) : color;
}

function typeColor(row: number, text: string) {
  typing.value = { row, text };
  const wanted = text.trim().toLowerCase();
  const key = WIRE_COLORS.find((c) => colorLabel(c).toLowerCase() === wanted);
  table.updateRow(row, { color: key ? colorValueOf(key) : text });
}

function pickColor(row: number, value: string) {
  if (value !== "") table.updateRow(row, { color: colorValueOf(value) });
}

const isBad = (row: number, field: WirePartField) =>
  table.errors.some((e) => e.row === row && e.field === field) ||
  (field !== "partNo" && table.duplicates.some((d) => d.row === row));

function errorLine(e: { row: number; field: WirePartField }): string {
  const key = { color: "errColor", sq: "errSq", partNo: "errPartNo" }[e.field];
  return t(`wireParts.${key}`, { row: e.row + 1 });
}

function cancel() {
  if (table.open) table.cancel();
}

async function onCsvPicked(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (file) await table.importCsv(await file.text());
}

async function exportCsv() {
  const path = await nativeDialogs.save(
    "wire-parts.csv",
    [{ name: "CSV", extensions: ["csv"] }],
    t("wireParts.exportPrompt"),
  );
  if (path && (await table.exportCsv(path))) ui.log(t("wireParts.exportedLog", { path }));
}

async function save() {
  const count = await table.save();
  if (table.saveError) ui.log(table.saveError, "error");
  else if (count !== null) ui.log(t("wireParts.savedLog", { count }));
  else if (!table.open) ui.log(t("wireParts.unchangedLog"));
}

useModal(() => table.open, cancel);
</script>

<template>
  <div v-if="table.open" class="overlay" @click.self="cancel">
    <div class="dialog">
      <div class="titlebar">
        <span class="title">{{ t("wireParts.title") }}</span>
        <button class="close" :title="t('wireParts.close')" @click="cancel"><X :size="14" /></button>
      </div>

      <div class="body">
        <p class="caption">{{ t("wireParts.caption") }}</p>

        <div class="tools">
          <button class="btn small" @click="table.addRow()">
            <Plus :size="11" />{{ t("wireParts.addRow") }}
          </button>
          <span class="grow" />
          <button class="btn small" @click="fileInput?.click()">
            <Upload :size="11" />{{ t("wireParts.importCsv") }}
          </button>
          <input ref="fileInput" type="file" accept=".csv,text/csv" class="file-input" @change="onCsvPicked" />
          <button class="btn small" :disabled="invalid" @click="exportCsv">
            <Download :size="11" />{{ t("wireParts.exportCsv") }}
          </button>
        </div>

        <div class="egrid">
          <div class="er head">
            <span class="c">{{ t("wireParts.color") }}</span>
            <span class="s">{{ t("wireParts.sq") }}</span>
            <span class="n">{{ t("wireParts.partNo") }}</span>
            <span class="m">{{ t("wireParts.note") }}</span>
            <span class="u">{{ t("wireParts.used") }}</span>
            <span class="op" />
          </div>
          <div v-if="table.draft.length === 0" class="empty">{{ t("wireParts.empty") }}</div>
          <div
            v-for="(row, i) in table.draft"
            :key="i"
            class="er"
            :class="{ sel: table.selected === i }"
            @focusin="table.selected = i"
          >
            <span class="c" :class="{ bad: isBad(i, 'color') }">
              <input
                class="cell-input"
                :aria-label="t('wireParts.color')"
                :value="shownColor(i, row.color)"
                spellcheck="false"
                @input="typeColor(i, ($event.target as HTMLInputElement).value)"
                @blur="typing = null"
              />
              <span class="pick">
                <span class="caret">▼</span>
                <select
                  :title="t('wireParts.chooseColor')"
                  :value="colorKeyOf(row.color) ?? row.color"
                  @change="pickColor(i, ($event.target as HTMLSelectElement).value)"
                >
                  <option v-if="!colorKeyOf(row.color)" :value="row.color" disabled>{{ row.color }}</option>
                  <option v-for="key in WIRE_COLORS" :key="key" :value="key">{{ colorLabel(key) }}</option>
                </select>
              </span>
            </span>
            <span class="s" :class="{ bad: isBad(i, 'sq') }">
              <input
                class="cell-input mono"
                inputmode="decimal"
                :aria-label="t('wireParts.sq')"
                :value="row.sq"
                @input="table.updateRow(i, { sq: ($event.target as HTMLInputElement).value })"
              />
            </span>
            <span class="n" :class="{ bad: isBad(i, 'partNo') }">
              <input
                class="cell-input mono"
                :aria-label="t('wireParts.partNo')"
                :value="row.partNo"
                spellcheck="false"
                @input="table.updateRow(i, { partNo: ($event.target as HTMLInputElement).value })"
              />
            </span>
            <span class="m">
              <input
                class="cell-input"
                :aria-label="t('wireParts.note')"
                :value="row.note"
                @input="table.updateRow(i, { note: ($event.target as HTMLInputElement).value })"
              />
            </span>
            <span class="u ro">{{ table.used[i] ? t("wireParts.usedYes") : "" }}</span>
            <span class="op">
              <button class="icon-btn" :title="t('wireParts.deleteRow')" @click="table.removeRow(i)">
                <Trash2 :size="12" />
              </button>
            </span>
          </div>
        </div>

        <div v-if="table.importError" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ t("wireParts.importFailed", { reason: table.importError }) }}</span>
        </div>
        <div v-if="table.imported !== null" class="msgbox info">
          <Info :size="13" />
          <span>{{ t("wireParts.imported", { count: table.imported }) }}</span>
        </div>
        <div v-if="invalid" class="msgbox err">
          <CircleX :size="13" />
          <span><template v-for="(e, n) in table.errors" :key="`${e.row}-${e.field}`"><br v-if="n" />{{ errorLine(e) }}</template></span>
        </div>
        <div v-if="table.duplicates.length" class="msgbox warn">
          <TriangleAlert :size="13" />
          <span><template v-for="(d, n) in table.duplicates" :key="d.row"><br v-if="n" />{{ t("wireParts.duplicate", { row: d.row + 1, first: d.first + 1 }) }}</template></span>
        </div>
        <div v-if="table.outdated" class="msgbox warn">
          <TriangleAlert :size="13" />
          <span>{{ t("wireParts.outdated") }}</span>
        </div>
        <div v-if="table.exportError || table.saveError" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ table.exportError ?? table.saveError }}</span>
        </div>
      </div>

      <div class="footer">
        <button class="btn primary" :disabled="invalid || table.saving" @click="save">
          {{ table.saving ? t("wireParts.saving") : t("wireParts.save") }}
        </button>
        <button class="btn secondary" @click="cancel">{{ t("wireParts.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: var(--scrim);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.dialog {
  width: min(720px, 94vw);
  max-height: 90vh;
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  background: var(--palette-head);
  flex: none;
}
.title { font-size: 12px; font-weight: 600; color: var(--ui-text); }
.close {
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
  padding: 0;
}
.body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px 16px;
  overflow-y: auto;
}
.caption { margin: 0; font-size: 10px; line-height: 15px; color: var(--ui-muted); }
.tools { display: flex; gap: 6px; }
.grow { flex: 1; }
.file-input { display: none; }

.egrid {
  flex: none;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  overflow: hidden;
}
.er { display: flex; align-items: stretch; border-bottom: 1px solid var(--ribbon-line); }
.er:last-child { border-bottom: none; }
.er.head { background: var(--input-bg); }
.er.head > span { font-size: 10px; font-weight: 600; color: var(--ui-placeholder); padding: 6px 8px; }
.er.sel { background: var(--sel-blue); }
.er > span { display: flex; align-items: center; min-width: 0; padding: 2px 4px; font-size: 11px; color: var(--ui-text); }
.c { width: 110px; flex: none; }
.s { width: 74px; flex: none; }
.n { width: 150px; flex: none; }
.m { flex: 1; min-width: 0; }
.u { width: 80px; flex: none; }
.er > .u { padding: 2px 8px; }
.er > .ro { color: var(--ui-muted); }
.op { width: 40px; flex: none; justify-content: center; }
.er > .bad { box-shadow: inset 0 0 0 1px var(--err-fg); border-radius: 4px; }
.cell-input {
  width: 100%;
  min-width: 0;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  padding: 3px;
  font-size: 11px;
  color: var(--ui-text);
  outline: none;
}
.cell-input:hover { border-color: var(--ribbon-line); }
.cell-input:focus { border-color: var(--acad-blue); background: var(--card-bg); }
.mono { font-family: var(--mono-font); }
/* ▼の上に透明なselectを重ねて、一覧からの選択と手入力を両立する */
.pick { position: relative; flex: none; display: flex; align-items: center; padding: 0 3px; }
.pick:focus-within { outline: 1px solid var(--acad-blue); border-radius: 4px; }
.caret { font-size: 8px; color: var(--ui-muted); }
.pick select { position: absolute; inset: 0; width: 100%; opacity: 0; cursor: pointer; }
.empty { padding: 10px 8px; font-size: 11px; color: var(--ui-muted); }
.icon-btn {
  display: flex;
  border: none;
  background: transparent;
  color: var(--ui-muted);
  border-radius: 4px;
  padding: 3px;
  cursor: pointer;
}
.icon-btn:hover { background: var(--hover-bg); color: var(--err-fg); }

.msgbox {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  padding: 7px 9px;
  border-radius: 4px;
  font-size: 10px;
  line-height: 1.5;
}
.msgbox svg { flex: none; }
.msgbox.err { background: var(--err-bg); color: var(--err-fg); }
.msgbox.warn { background: var(--warn-bg); color: var(--warn-fg); }
.msgbox.info { background: var(--info-bg); color: var(--info-fg); }

.btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 72px;
  border-radius: 4px;
  padding: 5px 14px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.btn:disabled { opacity: 0.5; cursor: default; }
.btn.small {
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  color: var(--ui-text);
  padding: 4px 10px;
  font-weight: 400;
}
.btn.small:hover:not(:disabled), .btn.secondary:hover { background: var(--hover-bg); }
.btn.primary { background: var(--acad-blue); border: 1px solid var(--acad-blue); color: var(--card-bg); }
.btn.secondary { background: var(--card-bg); border: 1px solid var(--ribbon-line); color: var(--ui-text); }
.footer {
  flex: none;
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--ribbon-line);
}
</style>
