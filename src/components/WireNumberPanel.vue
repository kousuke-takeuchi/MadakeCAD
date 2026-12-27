<script setup lang="ts">
// プロパティパレットの線番の欄 (画面33)。配線1本は番号と状態を編集し、複数の配線は状態だけを変える。
// 番号と状態はパレットの「適用」(複数選択ではこの欄の「適用」) で書く。
import { computed, nextTick, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc, type Command, type Wire, type WireNumberInfo } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore } from "../stores/wireNumbers";
import WireNumberConfirm from "./WireNumberConfirm.vue";
import { commonValue, planNumberApply, sharedCommand, unifyCommand, type NumberState } from "./wireNumberPanel";
import { entriesOf } from "./wireNumberStates";

const props = defineProps<{ wires: Wire[] }>();
const { t } = useI18n();
const store = useDocumentStore();
const ui = useUiStore();
const wireNumbers = useWireNumbersStore();

const STATES: NumberState[] = ["auto", "manual", "issued"];
const BADGES = { auto: "off", manual: "info", issued: "ok" } as const;

const single = computed(() => (props.wires.length === 1 ? props.wires[0] : null));
const info = ref<WireNumberInfo | null>(null);
const draft = reactive({ text: "", shown: "", state: "auto" as NumberState, allowDuplicate: false });
const duplicate = ref<string | null>(null);
const confirm = ref<{ from: string; to: string; wires: number; command: Command } | null>(null);
const input = ref<HTMLInputElement | null>(null);

/** 表示している番号 (番号の無い配線はネットの番号) と状態。 */
const entry = computed(() => {
  const project = store.project;
  if (!project || !single.value) return null;
  return entriesOf(project, [single.value])[0] ?? info.value?.numbers[0] ?? null;
});

// 選択を変えたら入力を捨てる。図面が変わったら、入力していない欄だけ読み直す
watch(
  () => [single.value?.id ?? null, store.revision] as const,
  async ([id], before) => {
    const same = id !== null && before?.[0] === id;
    if (!same) {
      info.value = null;
      Object.assign(draft, { text: "", shown: "", state: "auto", allowDuplicate: false });
      duplicate.value = null;
      confirm.value = null;
    }
    if (!id) return;
    const answer = await ipc.getWireNumberInfo(id, "").catch(() => null);
    if (single.value?.id !== id) return;
    const untouched = draft.text === draft.shown;
    info.value = answer;
    const shown = entry.value?.text ?? "";
    if (untouched) draft.text = shown;
    draft.shown = shown;
    draft.state = entry.value?.state ?? "auto";
  },
  { immediate: true },
);
watch(
  () => draft.text,
  () => (duplicate.value = null),
);
watch(
  () => wireNumbers.focusRequest,
  async () => {
    await nextTick();
    input.value?.focus();
    input.value?.select();
  },
);

const selectedEntries = computed(() => (store.project ? entriesOf(store.project, props.wires) : []));
const manyText = computed(() => {
  const byId = store.project?.wire_numbers ?? {};
  return commonValue(props.wires.map((w) => (w.number ? (byId[w.number]?.text ?? "") : "")));
});
const manyState = ref<NumberState | "">("");
watch(
  () => commonValue(selectedEntries.value.map((e) => e.state)) ?? "",
  (state) => (manyState.value = state),
  { immediate: true },
);

async function send(command: Command) {
  try {
    const patch = await store.execute(command);
    const changed = (patch.renumbered?.changed ?? []).map((c) => `${c.old}→${c.new}`);
    if (changed.length) {
      ui.log(t("wireNumbers.changedLog", { count: changed.length, list: changed.join(", ") }), "warning");
    }
  } catch (e) {
    ui.log(String(e), "error");
  }
}

async function sendNumber(command: Command) {
  await send(command);
  if (command.type === "set_wire_number") {
    const key = command.text ? "wireNumbers.setLog" : "wireNumbers.clearedLog";
    ui.log(t(key, { number: command.text }));
  }
  draft.allowDuplicate = false;
}

/** パレットの「適用」で呼ぶ。 */
async function apply() {
  const wire = single.value;
  if (!wire) return;
  const answer = await ipc.getWireNumberInfo(wire.id, draft.text.trim()).catch(() => null);
  if (!answer || single.value?.id !== wire.id) return;
  const plan = planNumberApply({ ...draft, wireId: wire.id, current: entry.value?.state ?? null }, answer);
  if (plan.kind === "duplicate") duplicate.value = plan.number;
  else if (plan.kind === "confirm") confirm.value = plan;
  else if (plan.kind === "send") await sendNumber(plan.command);
}

async function confirmed() {
  const pending = confirm.value;
  confirm.value = null;
  if (pending) await sendNumber(pending.command);
}

function cancelled() {
  confirm.value = null;
  draft.text = draft.shown;
}

const renumberShared = computed(() =>
  single.value && entry.value ? sharedCommand(store.activeSheet?.id ?? "", single.value.id, entry.value.state) : null,
);

async function applyMany() {
  const state = manyState.value;
  const ids = selectedEntries.value.filter((e) => e.state !== state).map((e) => e.id);
  if (state && ids.length) await send({ type: "set_wire_number_state", ids, state });
}

defineExpose({ apply });
</script>

<template>
  <template v-if="single">
    <div class="prow">
      <span class="plabel">{{ t("wireNumbers.propertyLabel") }}</span>
      <span class="pvalue">
        <input
          ref="input"
          v-model="draft.text"
          class="bare mono"
          :title="t('wireNumbers.propertyHint')"
          :placeholder="entry ? '' : (info?.supply_name ?? t('wireNumbers.none'))"
          spellcheck="false"
          @keyup.enter="apply"
        />
        <span v-if="entry" class="badge" :class="BADGES[entry.state]">{{ t(`wireNumbers.state.${entry.state}`) }}</span>
        <span v-else-if="info && !info.supply_name" class="badge warn">{{ t("wireNumbers.unnumbered") }}</span>
      </span>
    </div>
    <div v-if="entry" class="prow">
      <span class="plabel">{{ t("wireNumbers.stateRow") }}</span>
      <span class="pvalue">
        <select v-model="draft.state" class="bare">
          <option v-for="s in STATES" :key="s" :value="s">{{ t(`wireNumbers.state.${s}`) }}</option>
        </select>
      </span>
    </div>
    <template v-if="duplicate !== null">
      <div class="phint err">{{ t("wireNumbers.duplicate", { number: duplicate }) }}</div>
      <div class="phint">
        <label class="check">
          <input v-model="draft.allowDuplicate" type="checkbox" />
          {{ t("wireNumbers.allowDuplicate") }}
        </label>
      </div>
    </template>
    <div v-if="info && info.numbers.length > 1" class="phint warn">
      {{ t("wireNumbers.twoNumbers", { first: info.numbers[0].text, second: info.numbers[1].text }) }}
      <button class="link" @click="send(unifyCommand(single.id, info))">
        {{ t("wireNumbers.unify", { number: info.numbers[0].text }) }}
      </button>
    </div>
    <div v-else-if="entry && info && info.shared_nets > 1" class="phint warn">
      {{ t("wireNumbers.shared", { count: info.shared_nets, number: entry.text }) }}
      <button v-if="renumberShared" class="link" @click="send(renumberShared)">{{ t("wireNumbers.giveNew") }}</button>
    </div>
  </template>

  <template v-else>
    <div class="prow">
      <span class="plabel">{{ t("wireNumbers.propertyLabel") }}</span>
      <span class="pvalue mono" :class="{ varies: manyText === null }">{{ manyText ?? t("wireNumbers.varies") }}</span>
    </div>
    <div class="prow">
      <span class="plabel">{{ t("wireNumbers.stateRow") }}</span>
      <span class="pvalue">
        <select v-model="manyState" class="bare" :disabled="!selectedEntries.length">
          <option value="" disabled>{{ selectedEntries.length ? t("wireNumbers.varies") : t("wireNumbers.none") }}</option>
          <option v-for="s in STATES" :key="s" :value="s">{{ t(`wireNumbers.state.${s}`) }}</option>
        </select>
      </span>
    </div>
    <div class="apply-row">
      <button class="apply" :disabled="!manyState" @click="applyMany">{{ t("properties.apply") }}</button>
    </div>
  </template>

  <WireNumberConfirm v-if="confirm" v-bind="confirm" @change="confirmed" @cancel="cancelled" />
</template>

<style scoped>
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue { flex: 1; display: flex; align-items: center; gap: 6px; padding: 3px 8px; background: var(--card-bg); color: var(--ui-text); }
.pvalue.varies { color: var(--ui-placeholder); }
.bare { width: 100%; min-width: 0; border: none; outline: none; background: transparent; font-size: 10px; color: var(--ui-text); padding: 2px 0; }
.mono { font-family: var(--mono-font); }
.badge { flex: none; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 6px; white-space: nowrap; }
.badge.off { color: var(--ui-muted); background: var(--off-bg); }
.badge.info { color: var(--info-fg); background: var(--info-bg); }
.badge.ok { color: var(--ok-fg); background: var(--ok-bg); }
.badge.warn { color: var(--warn-fg); background: var(--warn-bg); }
.phint { font-size: 10px; line-height: 1.45; padding: 5px 9px; color: var(--ui-muted); }
.phint.err { color: var(--err-fg); }
.phint.warn { color: var(--warn-fg); }
.check { display: flex; align-items: center; gap: 5px; color: var(--ui-text); cursor: pointer; }
.link { display: block; border: 0; background: none; padding: 0; font-size: 10px; font-weight: 600; color: var(--acad-blue); cursor: pointer; }
.apply-row { display: flex; justify-content: flex-end; padding: 10px; }
.apply { background: var(--acad-blue); color: var(--card-bg); border: none; border-radius: 4px; padding: 5px 16px; font-size: 12px; cursor: pointer; }
.apply:disabled { background: var(--off-bg); color: var(--off-fg); cursor: default; }
</style>
