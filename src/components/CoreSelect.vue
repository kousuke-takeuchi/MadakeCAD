<script setup lang="ts">
// 芯の選択 (画面35の「芯の選択肢」)。使用中の芯は選べず、接続先を右に表示する。
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useWireColorName } from "../composables/wireColorName";
import { useDocumentStore } from "../stores/document";
import { coreChangeCommand, type CoreChoice, type CoreSelection } from "./cableCores";

const props = defineProps<{ selection: CoreSelection }>();
const store = useDocumentStore();
const { t } = useI18n();
const colorName = useWireColorName();

const chosen = ref(props.selection.current);
watch(
  () => [props.selection.drawing.id, props.selection.current],
  () => (chosen.value = props.selection.current),
);
const changed = computed(() => chosen.value !== props.selection.current);

function label(choice: CoreChoice): string {
  const name = t("connections.coreSelect.option", { core: choice.key });
  const core = choice.color ? `${name} (${colorName(choice.color)})` : name;
  if (choice.key === props.selection.current) return core;
  if (!choice.used) return `${core}  ${t("connections.coreSelect.free")}`;
  const where = choice.usedBy
    ? t("connections.coreSelect.usedBy", { end: choice.usedBy })
    : t("connections.coreSelect.used");
  return `${core}  ${where}`;
}

async function apply() {
  const choice = props.selection.choices.find((c) => c.key === chosen.value);
  if (choice) await store.execute(coreChangeCommand(props.selection, choice));
}
</script>

<template>
  <span class="core-select">
    <select v-model="chosen" class="bare" data-action="choose-core" :title="t('connections.coreSelect.hint')">
      <option v-for="c in selection.choices" :key="c.key" :value="c.key" :disabled="c.used">{{ label(c) }}</option>
    </select>
    <button class="apply" data-action="apply-core" :disabled="!changed" @click="apply">{{ t("connections.apply") }}</button>
  </span>
</template>

<style scoped>
.core-select { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 3px 8px; background: var(--card-bg); color: var(--ui-text); }
.bare { flex: 1; min-width: 0; border: none; background: transparent; font-size: 10px; color: var(--ui-text); }
.apply { flex: none; border: none; background: transparent; padding: 0; font-size: 10px; color: var(--acad-blue); cursor: pointer; }
.apply:disabled { color: var(--ui-placeholder); cursor: default; }
</style>
