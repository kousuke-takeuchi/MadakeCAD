<script setup lang="ts">
// 複数の部品を選んだときの機能 (=) と位置 (+) (画面36)。入力した欄だけを、選択した部品のデバイスへ適用する。
import { ChevronDown } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { aspectCommands, invalidAspect, selectedDevices } from "./deviceReference";

const store = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();

const picked = computed(() => selectedDevices(store.project, store.activeSheet, store.selection));
/** 全部が同じ値ならその値、違えば空 (「複数の値」を表示する)。 */
const common = (key: "function" | "location") => {
  const values = new Set(picked.value.devices.map((d) => d.tag[key] ?? ""));
  return values.size === 1 ? [...values][0] : "";
};
const mixed = (key: "function" | "location") => new Set(picked.value.devices.map((d) => d.tag[key] ?? "")).size > 1;
const fn = ref("");
const location = ref("");
watch(
  () => [...store.selection].join(),
  () => {
    fn.value = common("function");
    location.value = common("location");
  },
  { immediate: true },
);

const commands = computed(() =>
  aspectCommands(picked.value.devices, {
    function: fn.value.trim() === common("function") ? "" : fn.value,
    location: location.value.trim() === common("location") ? "" : location.value,
  }),
);
const blocked = computed(() => !commands.value.length || invalidAspect(fn.value) || invalidAspect(location.value));

async function apply() {
  if (blocked.value) return;
  try {
    await store.executeBatch(commands.value);
  } catch (e) {
    ui.log(t("deviceAspects.applyFailedLog", { message: String(e) }), "error");
  }
}
</script>

<template>
  <template v-if="picked.devices.length">
    <div class="sec"><ChevronDown :size="10" /> {{ t("properties.identity") }}</div>
    <div class="prow">
      <span class="plabel">{{ t("deviceAspects.function") }}</span>
      <span class="pvalue">
        <input v-model="fn" class="bare mono" :aria-label="t('deviceAspects.function')" :placeholder="mixed('function') ? t('deviceAspects.mixed') : t('deviceAspects.none')" spellcheck="false" @keyup.enter="apply" />
      </span>
    </div>
    <div v-if="invalidAspect(fn)" class="phint err" role="alert">{{ t("deviceAspects.invalid", { field: t("deviceAspects.functionName") }) }}</div>
    <div class="prow">
      <span class="plabel">{{ t("deviceAspects.location") }}</span>
      <span class="pvalue">
        <input v-model="location" class="bare mono" :aria-label="t('deviceAspects.location')" :placeholder="mixed('location') ? t('deviceAspects.mixed') : t('deviceAspects.none')" spellcheck="false" @keyup.enter="apply" />
      </span>
    </div>
    <div v-if="invalidAspect(location)" class="phint err" role="alert">{{ t("deviceAspects.invalid", { field: t("deviceAspects.locationName") }) }}</div>
    <div class="phint">{{ t("deviceAspects.multiHint", { count: picked.symbols }) }}</div>
    <div class="apply-row">
      <button class="apply" :disabled="blocked" @click="apply">{{ t("properties.apply") }}</button>
    </div>
  </template>
</template>

<style scoped src="./deviceRows.css"></style>
<style scoped>
.sec { display: flex; align-items: center; gap: 4px; padding: 5px 8px; font-size: 10px; font-weight: 600; color: var(--ui-muted); border-bottom: 1px solid var(--ribbon-line); }
.apply-row { display: flex; justify-content: flex-end; padding: 8px; }
.apply { padding: 4px 16px; border: 1px solid var(--acad-blue); border-radius: 4px; background: var(--acad-blue); color: var(--card-bg); font-size: 11px; font-weight: 600; cursor: pointer; }
.apply:disabled { background: var(--off-bg); border-color: var(--off-bg); color: var(--off-fg); cursor: default; }
</style>
