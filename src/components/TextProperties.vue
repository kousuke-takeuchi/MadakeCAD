<script setup lang="ts">
// 「文字 1 個」のプロパティ (画面02)。文字、文字高、色、回転と、基準位置、太字。
// どの欄も変更した時点で図面に反映する (元に戻す1回で戻る)。
import { ChevronDown } from "lucide-vue-next";
import { computed, onBeforeUnmount, reactive, watch } from "vue";
import { useI18n } from "vue-i18n";
import { TEXT_ANCHORS, TEXT_COLOR_TOKENS } from "../canvas/textStyle";
import type { Entity } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { textEdit } from "./textEdit";

type Text = Extract<Entity, { kind: "text" }>;
const props = defineProps<{ sheetId: string; entity: Text }>();
const { t } = useI18n();
const doc = useDocumentStore();
const draft = reactive({ text: "", height: "" });
/** 図面にある値と、反映を始めた値。同じ変更を2回送らないようにする。 */
const sent = { text: "", height: "" };

/** 改行のある文字 (DXFから読み込んだものなど) は、改行を残すため複数行の欄で入力する。 */
const multiline = computed(() => /[\r\n]/.test(props.entity.text));

const resetText = () => void (draft.text = sent.text = props.entity.text);
const resetHeight = () => void (draft.height = sent.height = String(props.entity.height));
// 欄ごとに合わせ直す (文字の反映が、入力中の文字高を元に戻さないように)
watch(() => props.entity.text, resetText, { immediate: true });
watch(() => props.entity.height, resetHeight, { immediate: true });

/** 変更を1つずつ順に反映する (前の変更が図面に届く前の内容から、次の変更を作らない)。 */
let queue: Promise<void> = Promise.resolve();
const apply = (patch: Partial<Text>): Promise<void> => (queue = queue.then(() => applyNow(patch)));

async function applyNow(patch: Partial<Text>) {
  // 削除した文字は書き戻さない
  const current = doc.project?.sheets.find((s) => s.id === props.sheetId)?.entities[props.entity.id];
  if (current?.kind !== "text") return;
  const command = textEdit(props.sheetId, current, patch);
  if (!command) return;
  try {
    await doc.execute(command);
  } catch (e) {
    useUiStore().log(String(e), "error");
    // 反映できなかった欄は、図面にある値に戻す
    if (patch.text !== undefined) resetText();
    if (patch.height !== undefined) resetHeight();
  }
}

/** 入力欄の内容を反映する (Enter と欄を離れたとき)。空の文字と、0以下や数値でない文字高は元の値に戻す。 */
async function applyInputs() {
  const patch: Partial<Text> = {};
  if (draft.text !== sent.text) patch.text = draft.text;
  if (draft.height !== sent.height) patch.height = Number(draft.height);
  if (!Object.keys(patch).length) return;
  if (patch.text !== undefined && !patch.text.trim()) {
    delete patch.text;
    resetText();
  }
  if (patch.height !== undefined && !(Number.isFinite(patch.height) && patch.height > 0)) {
    delete patch.height;
    resetHeight();
  }
  if (!Object.keys(patch).length) return;
  sent.text = draft.text;
  sent.height = draft.height;
  await apply(patch);
}

// 入力欄を離れる前に選択が変わっても、入力した内容を失わない
onBeforeUnmount(() => void applyInputs());

const value = (ev: Event) => (ev.target as HTMLInputElement).value;
const checked = (ev: Event) => (ev.target as HTMLInputElement).checked;
</script>

<template>
  <div class="sec"><ChevronDown :size="10" /> {{ t("note.section") }}</div>
  <div class="prow">
    <span class="plabel">{{ t("note.textRow") }}</span>
    <span class="pvalue">
      <textarea v-if="multiline" v-model="draft.text" class="bare text-content" rows="3" :aria-label="t('note.textRow')" @change="applyInputs" />
      <input v-else v-model="draft.text" class="bare text-content" :aria-label="t('note.textRow')" @change="applyInputs" />
    </span>
  </div>
  <div class="prow">
    <span class="plabel">{{ t("note.heightRow") }}</span>
    <span class="pvalue">
      <input v-model="draft.height" class="bare mono text-height" inputmode="decimal" :aria-label="t('note.heightRow')" @change="applyInputs" />
      <span class="unit">mm</span>
    </span>
  </div>
  <div class="prow">
    <span class="plabel">{{ t("note.colorRow") }}</span>
    <span class="pvalue" :title="t('note.colorHint')">
      <span class="swatch" :data-note-color="entity.color ?? 'default'" />
      <select class="bare text-color" :value="entity.color ?? 'default'" :aria-label="t('note.colorRow')" @change="(e) => apply({ color: value(e) as Text['color'] })">
        <option v-for="c in TEXT_COLOR_TOKENS" :key="c" :value="c">{{ t(`note.color.${c}`) }}</option>
      </select>
    </span>
  </div>
  <div class="prow">
    <span class="plabel">{{ t("note.rotationRow") }}</span>
    <span class="pvalue">
      <select class="bare text-rotation" :value="entity.rotation" :aria-label="t('note.rotationRow')" @change="(e) => apply({ rotation: Number(value(e)) })">
        <option v-for="deg in [0, 90, 180, 270]" :key="deg" :value="deg">{{ deg }}°</option>
      </select>
    </span>
  </div>
  <div class="prow">
    <span class="plabel">{{ t("note.anchorRow") }}</span>
    <span class="pvalue" :title="t('note.anchorHint')">
      <select class="bare" :value="entity.anchor ?? 'start'" :aria-label="t('note.anchorRow')" @change="(e) => apply({ anchor: value(e) as Text['anchor'] })">
        <option v-for="a in TEXT_ANCHORS" :key="a" :value="a">{{ t(`note.anchor.${a}`) }}</option>
      </select>
    </span>
  </div>
  <div class="prow">
    <span class="plabel">{{ t("note.boldRow") }}</span>
    <span class="pvalue" :title="t('note.boldHint')">
      <label class="check">
        <input type="checkbox" :checked="entity.bold ?? false" @change="(e) => apply({ bold: checked(e) })" />
        {{ t("note.boldLabel") }}
      </label>
    </span>
  </div>
</template>

<style scoped>
.sec { display: flex; align-items: center; gap: 4px; padding: 4px 9px; font-size: 10px; font-weight: 600; color: var(--ui-text); background: var(--hover-bg); }
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 3px 8px; background: var(--card-bg); color: var(--ui-text); }
.bare { width: 100%; min-width: 0; border: none; outline: none; background: transparent; font-size: 10px; color: var(--ui-text); padding: 2px 0; }
textarea.bare { font-family: inherit; resize: vertical; }
.mono { font-family: var(--mono-font); }
.unit { color: var(--ui-muted); }
.check { display: flex; align-items: center; gap: 5px; font-size: 10px; cursor: pointer; }
.swatch { width: 11px; height: 11px; border-radius: 2px; flex: none; }
/* 注記色トークンの見本 (印刷色。画面のキャンバスは canvas/theme.ts の textColors) */
.swatch[data-note-color="default"] { background: var(--note-default); }
.swatch[data-note-color="accent"] { background: var(--note-accent); }
.swatch[data-note-color="warning"] { background: var(--note-warning); }
.swatch[data-note-color="success"] { background: var(--note-success); }
.swatch[data-note-color="muted"] { background: var(--note-muted); }
</style>
