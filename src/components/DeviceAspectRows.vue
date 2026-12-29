<script setup lang="ts">
// プロパティの機能 (=) と位置 (+) の行 (画面36)。
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { designation, tagText } from "../canvas/deviceTag";
import type { Entity } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { invalidAspect, placedSymbols, referenceState, type ReferenceScope } from "./deviceReference";
import { onEnter } from "../composables/composingKey";

const props = defineProps<{ entity: Extract<Entity, { kind: "symbol" }>; reference: string; scope: ReferenceScope }>();
const fn = defineModel<string>("functionName", { required: true });
const location = defineModel<string>("location", { required: true });
const emit = defineEmits<{ enter: [] }>();

const { t } = useI18n();
const store = useDocumentStore();

const device = computed(() => (props.entity.device ? store.project?.devices?.[props.entity.device] : undefined));
const tag = computed(() => ({ function: fn.value.trim(), location: location.value.trim(), product: props.reference.trim() }));
const shown = computed(() => tagText(store.project?.tag_style, tag.value));
const duplicate = computed(() => {
  if (!store.project) return null;
  const state = referenceState(store.project, props.entity, props.reference, props.scope, tag.value);
  return state.error?.key === "deviceAspects.duplicate" ? String(state.error.values.name) : null;
});
/** 参照記号だけの形式で、同じ参照記号のほかのデバイス。 */
const lookalike = computed(() => {
  const project = store.project;
  if (!project || project.tag_style === "aspects" || !device.value || duplicate.value) return null;
  const others = placedSymbols(project)
    .map((p) => (p.symbol.device ? project.devices?.[p.symbol.device] : undefined))
    .find((d) => d && d.id !== device.value!.id && d.tag.product === tag.value.product && designation(d.tag) !== designation(tag.value));
  return others ?? null;
});
const lookalikeText = computed(() => {
  const d = lookalike.value;
  if (!d) return "";
  const aspects = designation(d.tag).slice(0, -(d.tag.product.length + 1));
  return aspects
    ? t("deviceAspects.lookalike", { aspects, reference: d.tag.product })
    : t("deviceAspects.lookalikeBare", { reference: d.tag.product });
});
const hidden = computed(() => store.project?.tag_style !== "aspects" && !!(tag.value.function || tag.value.location));
</script>

<template>
  <template v-if="device">
    <div class="prow">
      <span class="plabel">{{ t("deviceAspects.function") }}</span>
      <span class="pvalue">
        <input v-model="fn" class="bare mono" data-field="function" :aria-label="t('deviceAspects.function')" :placeholder="t('deviceAspects.none')" spellcheck="false" @keydown.enter="onEnter($event, () => emit('enter'))" />
      </span>
    </div>
    <div v-if="invalidAspect(fn)" class="phint err" role="alert">{{ t("deviceAspects.invalid", { field: t("deviceAspects.functionName") }) }}</div>
    <div class="prow">
      <span class="plabel">{{ t("deviceAspects.location") }}</span>
      <span class="pvalue">
        <input v-model="location" class="bare mono" data-field="location" :aria-label="t('deviceAspects.location')" :placeholder="t('deviceAspects.none')" spellcheck="false" @keydown.enter="onEnter($event, () => emit('enter'))" />
      </span>
    </div>
    <div v-if="invalidAspect(location)" class="phint err" role="alert">{{ t("deviceAspects.invalid", { field: t("deviceAspects.locationName") }) }}</div>
    <div v-if="duplicate" class="phint err" role="alert">{{ t("deviceAspects.duplicate", { name: duplicate }) }}</div>
    <div class="prow">
      <span class="plabel">{{ t("deviceAspects.shown") }}</span>
      <span class="pvalue mono">{{ shown }}</span>
    </div>
    <div v-if="lookalike" class="phint warn">{{ lookalikeText }}</div>
    <div v-else-if="hidden" class="phint">{{ t("deviceAspects.hidden") }}</div>
  </template>
</template>

<style scoped src="./deviceRows.css"></style>
