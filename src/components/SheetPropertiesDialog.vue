<script setup lang="ts">
// 「シートのプロパティ」ダイアログ (画面03)。シート名、用紙、図枠、このシートの表題欄を変更する。
// 表題欄の空欄は空欄のまま印字するので、ほかの値を薄く表示することはしない。
import { CircleAlert, TriangleAlert, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { frameTemplateName, DEFAULT_FRAME_TEMPLATE, DEFAULT_FRAME_TEMPLATE_ID } from "../canvas/frameTemplate";
import { panelMisfit } from "../canvas/sheetFit";
import { isPanelSheet, SHEET_SCALES, sheetKindLabelKey } from "../canvas/sheets";
import type { Orientation, PaperSize } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useRevisionsStore } from "../stores/revisions";
import { useSheetPropertiesStore } from "../stores/sheetProperties";
import { keepImeEscape } from "./autoTools";
import { useModal } from "./modalRegistry";
import { freeFieldLabel, freeFieldNames, type SheetKey } from "./sheetProperties";

const props = useSheetPropertiesStore();
const doc = useDocumentStore();
const revisions = useRevisionsStore();
const { t, locale } = useI18n();

const sheet = computed(() => props.sheet);
const panel = computed(() => isPanelSheet(sheet.value));
const sizes: PaperSize[] = ["A4", "A3", "A2", "A1", "A0"];
const orientations: { value: Orientation; key: string }[] = [
  { value: "Landscape", key: "sheetPaper.landscape" },
  { value: "Portrait", key: "sheetPaper.portrait" },
];

const byId = (id: string) => doc.frameTemplates.find((f) => f.id === id);
const projectTemplate = computed(
  () => byId(doc.project?.frame_template ?? "") ?? byId(DEFAULT_FRAME_TEMPLATE_ID) ?? DEFAULT_FRAME_TEMPLATE,
);
/** 下書きの図枠 (見つからない指定はプロジェクトの図枠と同じ扱い)。 */
const template = computed(() => byId(props.value("frame")) ?? projectTemplate.value);
const missingFrame = computed(() => {
  const id = props.value("frame");
  return id && !byId(id) ? id : "";
});
const fields = computed(() => freeFieldNames(template.value).map((name) => ({ name, label: freeFieldLabel(template.value, name) })));

/** 下書きの用紙と尺度で盤が図枠に収まらないときの警告 (適用は止めない)。 */
const warning = computed(() => {
  const s = sheet.value;
  if (!s || !panel.value) return "";
  const scale = Number(props.value("scale"));
  const orientation = props.value("orientation") as Orientation;
  const size = props.value("size") as PaperSize;
  const misfit = panelMisfit({ ...s, size, orientation }, template.value, scale);
  if (!misfit) return "";
  const list = misfit.fitting.map((v) => `1:${v}`).join(t("sheetScale.listSeparator"));
  const key = misfit.fitting.length === 0 ? "none" : misfit.fitting.length === 1 ? "one" : "many";
  const paper = `${size} ${t(orientation === "Portrait" ? "sheetPaper.portrait" : "sheetPaper.landscape")}`;
  return t(`sheetScale.warn.${key}`, { w: misfit.w, h: misfit.h, scale, paper, list });
});

const input = (key: SheetKey, event: Event) => props.set(key, (event.target as HTMLInputElement).value);

function editRevisions() {
  if (sheet.value) revisions.openFor(sheet.value);
}

useModal(() => props.open, () => props.close());
</script>

<template>
  <div v-if="props.open" class="overlay" @keydown="keepImeEscape" @click.self="props.close()">
    <div class="dialog sheet-props" role="dialog" aria-modal="true" aria-labelledby="sheet-props-title">
      <div class="dhead">
        <span id="sheet-props-title" class="dtitle">{{ t("sheetProps.title", { sheet: sheet?.name ?? props.openedName }) }}</span>
        <button class="close" :aria-label="t('sheetOps.close')" :title="t('sheetOps.close')" @click="props.close()"><X :size="13" /></button>
      </div>
      <div class="dbody">
        <div v-if="!sheet" class="msgbox err"><CircleAlert :size="12" />{{ t("sheetProps.deleted") }}</div>
        <template v-else>
          <fieldset class="gbox">
            <legend>{{ t("sheetProps.sheetGroup") }}</legend>
            <label class="frow">
              <span class="flabel">{{ t("sheetProps.name") }}</span>
              <input class="input" :class="{ bad: props.nameError }" :value="props.value('name')" @input="input('name', $event)" />
            </label>
            <div v-if="props.nameError" class="msgbox err"><CircleAlert :size="12" />{{ props.nameError }}</div>
            <div class="frow">
              <span class="flabel">{{ t("sheetProps.kind") }}</span>
              <span class="muted">{{ t(sheetKindLabelKey(sheet)) }}</span>
            </div>
            <div class="frow">
              <span class="flabel">{{ t("sheetProps.paper") }}</span>
              <select class="input short" :aria-label="t('sheetPaper.size')" :value="props.value('size')" @change="input('size', $event)">
                <option v-for="s in sizes" :key="s" :value="s">{{ s }}</option>
              </select>
              <select class="input short" :aria-label="t('sheetPaper.orientation')" :value="props.value('orientation')" @change="input('orientation', $event)">
                <option v-for="o in orientations" :key="o.value" :value="o.value">{{ t(o.key) }}</option>
              </select>
            </div>
            <label class="frow">
              <span class="flabel">{{ t("sheetProps.frame") }}</span>
              <select class="input" :value="props.value('frame')" @change="input('frame', $event)">
                <option value="">{{ t("sheetProps.projectFrame", { name: frameTemplateName(projectTemplate, locale) }) }}</option>
                <option v-if="missingFrame" :value="missingFrame">{{ t("sheetProps.missingFrame", { id: missingFrame }) }}</option>
                <option v-for="f in doc.frameTemplates" :key="f.id" :value="f.id">{{ frameTemplateName(f, locale) }}</option>
              </select>
            </label>
            <div v-if="warning" class="msgbox warn"><TriangleAlert :size="12" />{{ warning }}</div>
          </fieldset>

          <fieldset class="gbox">
            <legend>{{ t("sheetProps.titleGroup") }}</legend>
            <label class="frow">
              <span class="flabel">{{ t("sheetProps.tb.title") }}</span>
              <input class="input" :value="props.value('tb.title')" @input="input('tb.title', $event)" />
            </label>
            <label class="frow">
              <span class="flabel">{{ t("sheetProps.tb.drawing_no") }}</span>
              <input class="input mono" :value="props.value('tb.drawing_no')" @input="input('tb.drawing_no', $event)" />
            </label>
            <div class="frow">
              <span class="flabel">{{ t("sheetProps.tb.scale") }}</span>
              <!-- 盤レイアウトシートの表題欄は、シートの尺度を印字する -->
              <select v-if="panel" class="input short mono" :aria-label="t('sheetProps.tb.scale')" :value="props.value('scale')" @change="input('scale', $event)">
                <option v-for="s in SHEET_SCALES" :key="s" :value="String(s)">1:{{ s }}</option>
              </select>
              <input v-else class="input short mono" :aria-label="t('sheetProps.tb.scale')" :value="props.value('tb.scale')" @input="input('tb.scale', $event)" />
              <span class="flabel second">{{ t("sheetProps.tb.date") }}</span>
              <input class="input mid mono" :aria-label="t('sheetProps.tb.date')" :value="props.value('tb.date')" @input="input('tb.date', $event)" />
            </div>
            <div v-for="pair in [['designed', 'drawn'], ['checked', 'approved']] as const" :key="pair[0]" class="frow">
              <span class="flabel">{{ t(`sheetProps.tb.${pair[0]}`) }}</span>
              <input class="input mid" :aria-label="t(`sheetProps.tb.${pair[0]}`)" :value="props.value(`tb.${pair[0]}`)" @input="input(`tb.${pair[0]}`, $event)" />
              <span class="flabel second">{{ t(`sheetProps.tb.${pair[1]}`) }}</span>
              <input class="input mid" :aria-label="t(`sheetProps.tb.${pair[1]}`)" :value="props.value(`tb.${pair[1]}`)" @input="input(`tb.${pair[1]}`, $event)" />
            </div>
            <label class="frow">
              <span class="flabel">{{ t("sheetProps.tb.company") }}</span>
              <input class="input" :value="props.value('tb.company')" @input="input('tb.company', $event)" />
            </label>
            <p class="fhint">{{ t("sheetProps.titleHint") }}</p>
          </fieldset>

          <fieldset v-if="fields.length" class="gbox">
            <legend>{{ t("sheetProps.fieldGroup") }}</legend>
            <label v-for="{ name, label } in fields" :key="name" class="frow" :title="`{field.${name}}`">
              <span class="flabel">{{ label }}</span>
              <input class="input" :value="props.value(`field.${name}`)" @input="input(`field.${name}`, $event)" />
            </label>
            <p class="fhint">{{ t("sheetProps.fieldHint") }}</p>
          </fieldset>
        </template>
        <div v-if="props.error" class="msgbox err"><CircleAlert :size="12" />{{ props.error }}</div>
      </div>
      <div class="dfoot">
        <button class="btn link left" :disabled="!sheet" @click="editRevisions">{{ t("sheetProps.editRevisions") }}</button>
        <button class="btn primary" :disabled="!props.canApply" @click="props.ok()">{{ t("sheetProps.ok") }}</button>
        <button class="btn" @click="props.close()">{{ t("sheetOps.cancel") }}</button>
        <button class="btn" :disabled="!props.canApply" @click="props.apply()">{{ t("sheetProps.apply") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./autoDialog.css"></style>
<style scoped>
.sheet-props { width: min(560px, 94vw); }
</style>
