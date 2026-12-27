<script setup lang="ts">
// 参照記号の形式 (画面36): 図面の表示と、新しい部品の接頭文字。プロジェクト全体の設定。
import { CircleAlert, Info, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { tagText } from "../canvas/deviceTag";
import { useTagStyleStore } from "../stores/tagStyle";
import { useUiStore } from "../stores/ui";
import { useModal } from "./modalRegistry";

const store = useTagStyleStore();
const ui = useUiStore();
const { t } = useI18n();

/** プレビューの見本 (画面36)。 */
const SAMPLES = [
  { part: "relay", tag: { location: "MP1", product: "K1" } },
  { part: "motor", tag: { function: "A1", location: "FD1", product: "M1" } },
  { part: "none", tag: { product: "PB1" } },
];
const rows = computed(() => SAMPLES.map((s) => ({ ...s, shown: tagText(store.style, s.tag) })));
const conflictText = computed(() => {
  const pairs = store.conflicts.map((list) => list.join(t("tagStyle.pairJoin"))).join(t("tagStyle.listJoin"));
  return t("tagStyle.conflicts", { count: store.conflicts.length, pairs });
});

async function save() {
  if (await store.save()) ui.log(t("tagStyle.savedLog"));
  else if (store.error) ui.log(store.error, "error");
}

function cancel() {
  if (store.open) store.cancel();
}
useModal(() => store.open, cancel);
</script>

<template>
  <div v-if="store.open" class="overlay" @click.self="cancel">
    <div class="dialog tag-style" role="dialog" :aria-label="t('tagStyle.title')">
      <div class="dhead">
        <span>{{ t("tagStyle.title") }}</span>
        <button class="close" :title="t('tagStyle.close')" @click="cancel"><X :size="13" /></button>
      </div>
      <div class="dbody">
        <fieldset class="gbox">
          <legend>{{ t("tagStyle.shown") }}</legend>
          <label class="choice">
            <input v-model="store.style" type="radio" value="plain" />
            {{ t("tagStyle.plain") }}
            <span class="sub">{{ t("tagStyle.example", { text: "K1" }) }}</span>
          </label>
          <label class="choice">
            <input v-model="store.style" type="radio" value="aspects" />
            {{ t("tagStyle.aspects") }}
            <span class="sub">{{ t("tagStyle.aspectsExample", { text: "=A1+MP1-K1" }) }}</span>
          </label>
        </fieldset>
        <fieldset class="gbox">
          <legend>{{ t("tagStyle.prefixGroup") }}</legend>
          <label class="frow">
            <span>{{ t("tagStyle.prefixLabel") }}</span>
            <select v-model="store.prefixSet" class="field prefix">
              <option value="standard">{{ t("tagStyle.prefixStandard") }}</option>
              <option value="japanese">{{ t("tagStyle.prefixJapanese") }}</option>
            </select>
          </label>
        </fieldset>
        <fieldset class="gbox">
          <legend>{{ t("tagStyle.preview") }}</legend>
          <table class="tbl">
            <thead>
              <tr>
                <th>{{ t("tagStyle.part") }}</th>
                <th>{{ t("tagStyle.reference") }}</th>
                <th>{{ t("tagStyle.shown") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in rows" :key="row.part">
                <td>{{ t(`tagStyle.sample.${row.part}`) }}</td>
                <td class="mono">{{ row.tag.product }}</td>
                <td class="mono">{{ row.shown }}</td>
              </tr>
            </tbody>
          </table>
        </fieldset>
        <p v-if="store.conflicts.length" class="msgbox err" role="alert"><CircleAlert :size="12" />{{ conflictText }}</p>
        <p v-else-if="store.style === 'aspects'" class="msgbox info"><Info :size="12" />{{ t("tagStyle.longer") }}</p>
        <p v-if="store.error" class="error">{{ store.error }}</p>
        <p class="caption">{{ t("tagStyle.note") }}</p>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!store.canSave" @click="save">{{ t("tagStyle.save") }}</button>
        <button class="btn" @click="cancel">{{ t("tagStyle.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.tag-style { width: min(640px, 94vw); }
.gbox { margin: 0; display: flex; flex-direction: column; gap: 6px; padding: 8px 10px; border: 1px solid var(--ribbon-line); border-radius: 4px; font-size: 11px; }
.gbox legend { padding: 0 4px; font-weight: 600; color: var(--ui-muted); }
.frow { align-items: center; }
.field.prefix { flex: none; width: 300px; }
.msgbox { display: flex; gap: 8px; align-items: flex-start; }
.msgbox svg { flex: none; margin-top: 1px; }
.mono { font-family: var(--mono-font); }
</style>
