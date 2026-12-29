<script setup lang="ts">
// プロパティの参照記号の行 (画面32): 参照記号、変更の対象、案内、番号の確定。
import { Lock } from "lucide-vue-next";
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { Entity } from "../ipc";
import { useDeviceReferenceStore } from "../stores/deviceReference";
import { useDocumentStore } from "../stores/document";
import { productOf, referenceState, type Aspects, type ReferenceScope } from "./deviceReference";
import { onEnter } from "../composables/composingKey";

const props = defineProps<{ entity: Extract<Entity, { kind: "symbol" }>; aspects?: Aspects }>();
const reference = defineModel<string>({ required: true });
const scope = defineModel<ReferenceScope>("scope", { required: true });
const emit = defineEmits<{ enter: [] }>();

const { t } = useI18n();
const store = useDocumentStore();
const requests = useDeviceReferenceStore();

const device = computed(() => (props.entity.device ? store.project?.devices?.[props.entity.device] : undefined));
/** 参照記号の入力中は、すぐに反映される番号の確定を表示しない (画面32)。 */
const editing = computed(() => reference.value.trim() !== productOf(store.project, props.entity));
const state = computed(() => (store.project ? referenceState(store.project, props.entity, reference.value, scope.value, props.aspects) : null));

function message(m: { key: string; values: Record<string, unknown> }): string {
  const contact = m.values.contact as string | undefined;
  return t(m.key, contact ? { ...m.values, contact: t(`deviceRef.contact.${contact}`) } : m.values);
}

async function setFixed(event: Event) {
  if (!device.value) return;
  const tag_fixed = (event.target as HTMLInputElement).checked;
  const id = device.value.id;
  await store.inOrder(() => store.execute({ type: "update_device", id, tag_fixed }));
}

const input = ref<HTMLInputElement | null>(null);
let handled = 0;
async function focus() {
  if (requests.focusRequest === handled) return;
  handled = requests.focusRequest;
  await nextTick();
  input.value?.focus();
  input.value?.select();
}
watch(() => requests.focusRequest, focus);
onMounted(focus);
</script>

<template>
  <div class="prow">
    <span class="plabel">{{ t("properties.reference") }}</span>
    <span class="pvalue">
      <input ref="input" v-model="reference" class="bare" data-field="reference" @keydown.enter="onEnter($event, () => emit('enter'))" />
      <span v-if="device?.tag_fixed" class="badge"><Lock :size="9" />{{ t("deviceRef.fixedBadge") }}</span>
    </span>
  </div>
  <div v-if="state?.showScope" class="prow">
    <span class="plabel">{{ t("deviceRef.scope") }}</span>
    <span class="pvalue">
      <select v-model="scope" class="bare">
        <option value="all">{{ t("deviceRef.scopeAll", { reference: productOf(store.project, entity), count: state.count }) }}</option>
        <option value="one">{{ t("deviceRef.scopeOne") }}</option>
      </select>
    </span>
  </div>
  <div v-if="state?.error && state.error.key !== 'deviceAspects.duplicate'" class="phint err" role="alert">{{ message(state.error) }}</div>
  <div v-else-if="state?.hint" class="phint">{{ message(state.hint) }}</div>
  <div v-if="state?.suggestion" class="phint tight">
    <button class="link" @click="reference = state.suggestion!">{{ t("deviceRef.useNumber", { reference: state.suggestion }) }}</button>
  </div>
  <div v-if="device && !editing" class="prow">
    <span class="plabel">{{ t("deviceRef.fixed") }}</span>
    <span class="pvalue">
      <input type="checkbox" :checked="!!device.tag_fixed" :aria-label="t('deviceRef.fixed')" @change="setFixed" />
    </span>
  </div>
</template>

<style scoped>
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 3px 8px; background: var(--card-bg); color: var(--ui-text); }
.bare { width: 100%; border: none; outline: none; background: transparent; font-size: 10px; color: var(--ui-text); padding: 2px 0; }
.badge { display: inline-flex; align-items: center; gap: 3px; flex: none; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 6px; color: var(--ok-fg); background: var(--ok-bg); }
.phint { font-size: 10px; line-height: 1.45; padding: 5px 9px; color: var(--ui-muted); border-bottom: 1px solid var(--ribbon-line); }
.phint.err { color: var(--err-fg); }
.phint.tight { padding-top: 0; }
.link { border: 0; background: none; padding: 0; font-size: 10px; color: var(--acad-blue); cursor: pointer; }
.link:hover { text-decoration: underline; }
input[type="checkbox"] { accent-color: var(--acad-blue); margin: 0; }
</style>
