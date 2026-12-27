<script setup lang="ts">
// 「線番の状態の変更」ダイアログ (画面33)。選んだ状態の線番をまとめて別の状態にする (undo一発で戻る)。
import { X } from "lucide-vue-next";
import { computed, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumberLabelsStore } from "../stores/wireNumberLabels";
import { useWireNumbersStore, type NumberingScope } from "../stores/wireNumbers";
import { useModal } from "./modalRegistry";
import { numbersToChange, type NumberState } from "./wireNumberStates";

const wireNumbers = useWireNumbersStore();
const labels = useWireNumberLabelsStore();
const store = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();

const SCOPES: NumberingScope[] = ["project", "sheet", "selection"];
const STATES: NumberState[] = ["auto", "manual", "issued"];
const scope = ref<NumberingScope>("project");
const from = reactive<Record<NumberState, boolean>>({ auto: false, manual: true, issued: false });
const digitsOnly = ref(true);
const to = ref<NumberState>("auto");

watch(
  () => wireNumbers.stateOpen,
  (open) => {
    if (!open) return;
    scope.value = "project";
    Object.assign(from, { auto: false, manual: true, issued: false });
    digitsOnly.value = true;
    to.value = "auto";
  },
);

const ids = computed(() => {
  if (!wireNumbers.stateOpen || !store.project) return [];
  return numbersToChange(store.project, {
    sheetId: scope.value === "project" ? null : wireNumbers.sheetId,
    wireIds: scope.value === "selection" ? wireNumbers.selected : null,
    from,
    digitsOnly: digitsOnly.value,
    to: to.value,
  }, labels.groups);
});

const summary = computed(() =>
  t("wireNumbers.stateDialog.summary", {
    states: STATES.filter((s) => from[s] && s !== to.value)
      .map((s) => t(`wireNumbers.state.${s}`))
      .join(t("wireNumbers.stateDialog.separator")),
    count: ids.value.length,
    to: t(`wireNumbers.state.${to.value}`),
  }),
);

function cancel() {
  wireNumbers.stateOpen = false;
}

async function run() {
  const count = ids.value.length;
  try {
    await store.execute({ type: "set_wire_number_state", ids: ids.value, state: to.value });
    wireNumbers.stateOpen = false;
    ui.log(t("wireNumbers.stateDialog.doneLog", { count }));
  } catch (e) {
    ui.log(String(e), "error");
  }
}

useModal(() => wireNumbers.stateOpen, cancel);
</script>

<template>
  <div v-if="wireNumbers.stateOpen" class="overlay" @click.self="cancel">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("wireNumbers.stateDialog.title") }}</span>
        <button class="close" :title="t('wireNumbers.close')" @click="cancel"><X :size="14" /></button>
      </div>
      <div class="dbody">
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.scope") }}</span>
          <span class="choices inline">
            <label v-for="s in SCOPES" :key="s" class="choice" :class="{ off: s === 'selection' && !wireNumbers.selected.length }">
              <input v-model="scope" type="radio" :value="s" :disabled="s === 'selection' && !wireNumbers.selected.length" />
              {{ t(`wireNumbers.scopes.${s}`) }}
            </label>
          </span>
        </div>
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.stateDialog.from") }}</span>
          <span class="choices">
            <label v-for="s in STATES" :key="s" class="choice">
              <input v-model="from[s]" type="checkbox" />
              {{ t(`wireNumbers.state.${s}`) }}
            </label>
            <label class="choice">
              <input v-model="digitsOnly" type="checkbox" />
              {{ t("wireNumbers.stateDialog.digitsOnly") }}
            </label>
          </span>
        </div>
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.stateDialog.to") }}</span>
          <select v-model="to" class="field state">
            <option v-for="s in STATES" :key="s" :value="s">{{ t(`wireNumbers.state.${s}`) }}</option>
          </select>
        </div>
        <p v-if="ids.length" class="msgbox info">{{ summary }}</p>
        <p v-else class="caption">{{ t("wireNumbers.stateDialog.none") }}</p>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!ids.length" @click="run">{{ t("wireNumbers.confirm.change") }}</button>
        <button class="btn" @click="cancel">{{ t("wireNumbers.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.field.state { flex: none; width: 140px; }
.dialog { width: min(480px, 94vw); }
.choices.inline { flex-flow: row wrap; gap: 6px 12px; }
</style>
