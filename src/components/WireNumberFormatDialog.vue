<script setup lang="ts">
// 「線番の書式」ダイアログ (画面33)。保存すると set_wire_numbering を1回送る (付いている線番は変えない)。
import { X } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc, type NumberingPreviewRow } from "../ipc";
import { moved, useChipDrag } from "../composables/chipDrag";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore } from "../stores/wireNumbers";
import { useModal } from "./modalRegistry";
import {
  DEFAULT_RULE,
  draftOf,
  repeatsAcrossSheets,
  ruleOf,
  withPreset,
  type NumberToken,
  type Preset,
} from "./numberingRule";

const wireNumbers = useWireNumbersStore();
const store = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();

const PRESETS: Preset[] = ["sequential", "sheet_line", "custom"];
const ELEMENTS: NumberToken["type"][] = ["counter", "sheet", "zone_row", "zone_col", "text"];

const draft = ref(draftOf(DEFAULT_RULE));
const current = ref(0);
const adding = ref(false);
const preview = ref<NumberingPreviewRow[]>([]);

const checked = computed(() => ruleOf(draft.value));
const selected = computed(() => draft.value.format[current.value]);

watch(
  () => wireNumbers.formatOpen,
  (open) => {
    if (!open) return;
    draft.value = draftOf(store.project?.wire_numbering ?? DEFAULT_RULE);
    current.value = draft.value.format.length - 1;
    adding.value = false;
  },
  { immediate: true },
);

watch(
  () => [wireNumbers.formatOpen, JSON.stringify(checked.value.rule)] as const,
  async ([open, asked]) => {
    const rule = checked.value.rule;
    if (!open || !rule) return;
    const rows = await ipc.previewWireNumbering(rule).catch(() => []);
    if (JSON.stringify(checked.value.rule) === asked) preview.value = rows;
  },
  { immediate: true },
);

function elementLabel(token: NumberToken): string {
  if (token.type === "text") return token.text;
  if (token.type === "sheet") return t("wireNumbers.formatDialog.sheetElement", { digits: token.digits });
  return t(`wireNumbers.formatDialog.element.${token.type}`);
}

function choose(preset: Preset) {
  draft.value = withPreset(draft.value, preset);
  current.value = draft.value.format.length - 1;
}

/** 要素を変えた書式はカスタム。 */
function setFormat(format: NumberToken[], at: number) {
  draft.value = { ...draft.value, format, preset: "custom" };
  current.value = Math.max(0, Math.min(at, format.length - 1));
}

function add(type: NumberToken["type"]) {
  adding.value = false;
  const token: NumberToken =
    type === "text"
      ? { type, text: "-" }
      : type === "sheet"
        ? { type, digits: 2 }
        : type === "counter"
          ? { type, digits: 1 }
          : { type };
  setFormat([...draft.value.format, token], draft.value.format.length);
}

function remove(index: number) {
  setFormat(
    draft.value.format.filter((_, i) => i !== index),
    current.value > index ? current.value - 1 : current.value,
  );
}

/** 要素のドラッグ。移した要素を選択したままにする。 */
const chips = useChipDrag((from, to) => setFormat(moved(draft.value.format, from, to), to));
const dragged = chips.drag;

function change(patch: { digits?: number; text?: string }) {
  const format = draft.value.format.map((token, i) => (i === current.value ? ({ ...token, ...patch } as NumberToken) : token));
  setFormat(format, current.value);
}

function cancel() {
  wireNumbers.formatOpen = false;
}

async function save() {
  const rule = checked.value.rule;
  if (!rule) return;
  try {
    await store.execute({ type: "set_wire_numbering", rule });
    wireNumbers.formatOpen = false;
    ui.log(t("wireNumbers.formatDialog.savedLog"));
  } catch (e) {
    ui.log(String(e), "error");
  }
}

useModal(() => wireNumbers.formatOpen, cancel);
</script>

<template>
  <div v-if="wireNumbers.formatOpen" class="overlay" @click.self="cancel">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("wireNumbers.formatDialog.title") }}</span>
        <button class="close" :title="t('wireNumbers.close')" @click="cancel"><X :size="14" /></button>
      </div>
      <div class="dbody columns">
        <div class="presets">
          <button
            v-for="p in PRESETS"
            :key="p"
            class="preset"
            :class="{ active: draft.preset === p }"
            @click="choose(p)"
          >
            {{ t(`wireNumbers.preset.${p}`) }}
          </button>
        </div>

        <div class="fields">
          <span class="gtitle">{{ t("wireNumbers.formatDialog.format") }}</span>
          <div class="fmtrow" :class="{ bad: checked.errors.format }">
            <span
              v-for="(token, i) in draft.format"
              :key="i"
              class="fmtel"
              data-chip
              :class="{
                cur: i === current,
                text: token.type === 'text',
                dragging: dragged?.from === i,
                before: dragged?.gap === i,
                after: dragged?.gap === i + 1 && i === draft.format.length - 1,
              }"
              @pointerdown="chips.start($event, i)"
              @click="current = i"
            >
              {{ elementLabel(token) }}
              <button class="close" :title="t('wireNumbers.formatDialog.remove')" @pointerdown.stop @click.stop="remove(i)">
                <X :size="10" />
              </button>
            </span>
            <button class="link" @click="adding = !adding">+ {{ t("wireNumbers.formatDialog.add") }}</button>
          </div>
          <div v-if="adding" class="addlist">
            <button
              v-for="type in ELEMENTS"
              :key="type"
              class="preset"
              :disabled="type === 'counter' && draft.format.some((e) => e.type === 'counter')"
              @click="add(type)"
            >
              {{ t(`wireNumbers.formatDialog.element.${type}`) }}
            </button>
          </div>
          <p v-if="checked.errors.format" class="error">
            {{ t(`wireNumbers.formatDialog.errors.${checked.errors.format}`) }}
          </p>
          <label v-if="selected && (selected.type === 'counter' || selected.type === 'sheet')" class="frow">
            <span class="flabel">{{ t(`wireNumbers.formatDialog.digits.${selected.type}`) }}</span>
            <input
              class="field mono short"
              type="number"
              min="1"
              max="10"
              :value="selected.digits"
              @input="change({ digits: Number(($event.target as HTMLInputElement).value) })"
            />
            <span class="sub">{{ t("wireNumbers.formatDialog.padding") }}</span>
          </label>
          <label v-else-if="selected?.type === 'text'" class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.textRow") }}</span>
            <input class="field mono" :value="selected.text" @input="change({ text: ($event.target as HTMLInputElement).value })" />
          </label>

          <span class="gtitle">{{ t("wireNumbers.formatDialog.counterGroup") }}</span>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.start") }}</span>
            <input v-model="draft.start" class="field mono short" :class="{ bad: checked.errors.start }" inputmode="numeric" />
          </label>
          <p v-if="checked.errors.start" class="error">{{ t("wireNumbers.formatDialog.errors.positive") }}</p>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.step") }}</span>
            <input v-model="draft.step" class="field mono short" :class="{ bad: checked.errors.step }" inputmode="numeric" />
          </label>
          <p v-if="checked.errors.step" class="error">{{ t("wireNumbers.formatDialog.errors.positive") }}</p>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.reset") }}</span>
            <select v-model="draft.reset" class="field" @change="draft.preset = 'custom'">
              <option value="project">{{ t("wireNumbers.formatDialog.resetProject") }}</option>
              <option value="sheet">{{ t("wireNumbers.formatDialog.bySheet") }}</option>
              <!-- 電位ごとは、その書式を読み込んだときだけ表示する (指定する画面は未設計) -->
              <option v-if="draft.reset === 'potential'" value="potential">{{ t("wireNumbers.formatDialog.byPotential") }}</option>
            </select>
          </label>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.exclude") }}</span>
            <input v-model="draft.exclude" class="field mono short" :class="{ bad: checked.errors.exclude }" />
            <span class="sub">{{ t("wireNumbers.formatDialog.excludeExample") }}</span>
          </label>
          <p v-if="checked.errors.exclude" class="error">{{ t("wireNumbers.formatDialog.errors.exclude") }}</p>

          <span class="gtitle">{{ t("wireNumbers.formatDialog.duplicateGroup") }}</span>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.unique") }}</span>
            <select v-model="draft.unique_in" class="field">
              <option value="project">{{ t("wireNumbers.scopes.project") }}</option>
              <option value="sheet">{{ t("wireNumbers.formatDialog.bySheet") }}</option>
            </select>
          </label>
          <label class="frow">
            <span class="flabel">{{ t("wireNumbers.formatDialog.show") }}</span>
            <select v-model="draft.show" class="field">
              <option value="once_per_sheet">{{ t("wireNumbers.formatDialog.showOnce") }}</option>
              <option value="every_wire">{{ t("wireNumbers.formatDialog.showEvery") }}</option>
            </select>
          </label>
          <p v-if="repeatsAcrossSheets(draft)" class="msgbox warn">{{ t("wireNumbers.formatDialog.repeats") }}</p>
        </div>

        <div class="preview">
          <span class="gtitle">{{ t("wireNumbers.formatDialog.preview") }}</span>
          <p v-if="!checked.rule" class="caption">{{ t("wireNumbers.formatDialog.checkFormat") }}</p>
          <table v-else class="tbl">
            <thead>
              <tr>
                <th>{{ t("wireNumbers.formatDialog.position") }}</th>
                <th>{{ t("wireNumbers.propertyLabel") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(row, i) in preview" :key="i">
                <td>{{ row.sheet }} · {{ row.zone }}</td>
                <td class="mono">{{ row.number }}</td>
              </tr>
            </tbody>
          </table>
          <p class="caption">{{ t("wireNumbers.formatDialog.exampleNote") }}</p>
          <p class="caption">{{ t("wireNumbers.formatDialog.keepNote") }}</p>
        </div>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!checked.rule" @click="save">{{ t("wireNumbers.formatDialog.save") }}</button>
        <button class="btn" @click="cancel">{{ t("wireNumbers.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.dialog { width: min(720px, 96vw); }
.columns { flex-direction: row; align-items: flex-start; }
.presets { display: flex; flex-direction: column; flex: none; width: 120px; border: 1px solid var(--ribbon-line); background: var(--card-bg); padding: 3px; }
.preset { border: none; background: transparent; border-radius: 4px; padding: 5px 8px; font-size: 11px; color: var(--ui-text); text-align: left; cursor: pointer; }
.preset.active { background: var(--sel-blue); }
.preset:disabled { color: var(--off-fg); cursor: default; }
.fields { display: flex; flex: 1; flex-direction: column; gap: 9px; min-width: 0; }
.preview { display: flex; flex: none; flex-direction: column; gap: 6px; width: 190px; }
.gtitle { font-size: 11px; font-weight: 600; }
.fmtrow { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; min-height: 34px; padding: 4px; background: var(--card-bg); border: 1px solid var(--ribbon-line); border-radius: 4px; }
.fmtrow.bad, .field.field.bad { border-color: var(--err-fg); }
.fmtel { position: relative; display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 6px 0 8px; background: var(--input-bg); border: 1px solid var(--ribbon-line); border-radius: 4px; font-size: 11px; white-space: nowrap; cursor: pointer; user-select: none; touch-action: none; }
.fmtel.dragging { opacity: 0.6; }
.fmtel.before::before, .fmtel.after::after { content: ""; position: absolute; top: 0; bottom: 0; width: 2px; background: var(--acad-blue); }
.fmtel.before::before { left: -4px; }
.fmtel.after::after { right: -4px; }
.fmtel.cur { background: var(--sel-blue); border-color: var(--acad-blue); }
.fmtel.text { font-family: var(--mono-font); }
.addlist { display: flex; flex-wrap: wrap; gap: 4px; }
.addlist .preset { border: 1px solid var(--ribbon-line); background: var(--card-bg); }
.link { border: 0; background: none; padding: 0 4px; font-size: 11px; font-weight: 600; color: var(--acad-blue); cursor: pointer; }
.frow { align-items: center; }
.field.short { flex: none; width: 90px; }
.mono { font-family: var(--mono-font); }
</style>
