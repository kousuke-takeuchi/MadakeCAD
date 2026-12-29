<script setup lang="ts">
// プロパティパレットの線番の欄 (画面33)。配線1本は番号と状態を編集し、複数の配線は状態だけを変える。
// 番号と状態はパレットの「適用」(複数選択ではこの欄の「適用」) で書く。
import { computed, nextTick, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc, type Command, type Patch, type Wire, type WireNumberInfo } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumberLabelsStore } from "../stores/wireNumberLabels";
import { useWireNumbersStore } from "../stores/wireNumbers";
import WireNumberConfirm from "./WireNumberConfirm.vue";
import { commonValue, planNumberApply, planUnify, refreshed, sharedCommand, type NumberConfirm, type NumberPlan, type NumberState } from "./wireNumberPanel";
import { entriesOf, otherSheetNames } from "./wireNumberStates";
import { onEnter } from "../composables/composingKey";

const props = defineProps<{ wires: Wire[] }>();
const { t } = useI18n();
const store = useDocumentStore();
const ui = useUiStore();
const wireNumbers = useWireNumbersStore();
const labels = useWireNumberLabelsStore();

const STATES: NumberState[] = ["auto", "manual", "issued"];
const BADGES = { auto: "off", manual: "info", issued: "ok" } as const;

const single = computed(() => (props.wires.length === 1 ? props.wires[0] : null));
const info = ref<WireNumberInfo | null>(null);
const draft = reactive({ text: "", shown: "", state: "auto" as NumberState, shownState: "auto" as NumberState, allowDuplicate: false });
const duplicate = ref<string | null>(null);
const confirm = ref<NumberConfirm | null>(null);
const input = ref<HTMLInputElement | null>(null);
/** 複数の配線では番号を入力できないので、F2は状態の欄へ移る。 */
const manyInput = ref<HTMLSelectElement | null>(null);

/** 表示している番号 (番号が2つあるネットでは、図面の答えの先頭) と状態。 */
const entry = computed(() => {
  const project = store.project;
  if (!project || !single.value) return null;
  const shown = info.value?.numbers[0];
  if (!shown) return entriesOf(project, [single.value])[0] ?? null;
  return project.wire_numbers?.[shown.id] ?? shown;
});

// 選択を変えたら入力を捨てる。図面が変わったら、入力していない欄だけ読み直す
watch(
  () => [single.value?.id ?? null, store.revision] as const,
  async ([id], before) => {
    const same = id !== null && before?.[0] === id;
    if (!same) {
      info.value = null;
      Object.assign(draft, { text: "", shown: "", state: "auto", shownState: "auto", allowDuplicate: false });
      duplicate.value = null;
      confirm.value = null;
    }
    if (!id) return;
    const answer = await ipc.getWireNumberInfo(id, "").catch(() => null);
    if (single.value?.id !== id) return;
    info.value = answer;
    Object.assign(draft, refreshed(draft, entry.value));
  },
  { immediate: true },
);
watch(
  () => draft.text,
  () => {
    duplicate.value = null;
    draft.allowDuplicate = false;
  },
);
watch(
  () => wireNumbers.focusRequest,
  async () => {
    await nextTick();
    (input.value ?? manyInput.value)?.focus();
    input.value?.select();
  },
);

const selectedEntries = computed(() => (store.project ? entriesOf(store.project, props.wires, labels.groups) : []));
const manyText = computed(() => {
  const project = store.project;
  if (!project) return null;
  return commonValue(props.wires.map((w) => entriesOf(project, [w], labels.groups)[0]?.text ?? t("wireNumbers.none")));
});
const manyState = ref<NumberState | "">("");
watch(
  () => commonValue(selectedEntries.value.map((e) => e.state)) ?? "",
  (state) => (manyState.value = state),
  { immediate: true },
);

/** 送れたら変更の内容を返す。 */
async function send(command: Command): Promise<Patch | null> {
  try {
    const patch = await store.execute(command);
    const changed = (patch.renumbered?.changed ?? []).map((c) => `${c.old}→${c.new}`);
    if (changed.length) {
      ui.log(t("wireNumbers.changedLog", { count: changed.length, list: changed.join(", ") }), "warning");
    }
    return patch;
  } catch (e) {
    ui.log(String(e), "error");
    return null;
  }
}

async function sendNumber(command: Command) {
  const patch = await send(command);
  if (!patch) return;
  if (command.type === "set_wire_number") {
    const key = command.text ? "wireNumbers.setLog" : "wireNumbers.clearedLog";
    ui.log(t(key, { number: command.text }));
    const sheets = otherSheetNames(patch, store.project?.sheets ?? [], store.activeSheet?.id ?? null);
    if (sheets.length) ui.log(t("wireNumbers.otherChangedLog", { sheets: sheets.join(", ") }));
  }
  draft.allowDuplicate = false;
}

/** ほかの編集と同じ列で順に送る。 */
const queueNumber = (command: Command) => store.inOrder(() => sendNumber(command));

function ask(plan: NumberPlan) {
  if (plan.kind === "duplicate") duplicate.value = plan.number;
  else if (plan.kind === "confirm") confirm.value = plan;
}

async function carryOut(plan: NumberPlan) {
  if (plan.kind === "send") await queueNumber(plan.command);
  else ask(plan);
}

/** パレットの「適用」で呼ぶ。 */
async function apply() {
  const wire = single.value;
  if (!wire) return;
  const typed = { ...draft, wireId: wire.id, current: entry.value?.state ?? null };
  await store.inOrder(async () => {
    const answer = await ipc.getWireNumberInfo(wire.id, typed.text.trim()).catch(() => null);
    if (!answer) return;
    const plan = planNumberApply(typed, answer);
    // 送る内容は対象の配線を持つ。確認を求めるのは、同じ配線を選んでいるときだけ
    if (plan.kind === "send") await sendNumber(plan.command);
    else if (single.value?.id === wire.id) ask(plan);
  });
}

async function confirmed() {
  const pending = confirm.value;
  confirm.value = null;
  if (pending) await queueNumber(pending.command);
}

function cancelled() {
  confirm.value = null;
  draft.text = draft.shown;
  draft.state = draft.shownState;
}

const renumberShared = computed(() =>
  // 電源・接地のネットには、採番で線番を付けない
  single.value && entry.value && !info.value?.supply_name ? sharedCommand(store.activeSheet?.id ?? "", single.value.id, entry.value.state) : null,
);

async function applyMany() {
  const state = manyState.value;
  if (!state) return;
  const wires = [...props.wires];
  // 前の編集で番号が変わることがあるので、順番が来たときの番号を対象にする
  await store.inOrder(async () => {
    const entries = store.project ? entriesOf(store.project, wires, labels.groups) : [];
    const ids = entries.filter((e) => e.state !== state).map((e) => e.id);
    if (ids.length) await send({ type: "set_wire_number_state", ids, state });
  });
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
          @keydown.enter="onEnter($event, apply)"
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
      <button class="link" @click="carryOut(planUnify(single.id, info))">
        {{ t("wireNumbers.unify", { number: info.numbers[0].text }) }}
      </button>
    </div>
    <div v-else-if="entry && info && info.shared_nets > 1" class="phint warn">
      {{ t("wireNumbers.shared", { count: info.shared_nets, number: entry.text }) }}
      <button v-if="renumberShared" class="link" @click="queueNumber(renumberShared)">{{ t("wireNumbers.giveNew") }}</button>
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
        <select ref="manyInput" v-model="manyState" class="bare" :disabled="!selectedEntries.length">
          <option value="" disabled>{{ selectedEntries.length ? t("wireNumbers.varies") : t("wireNumbers.none") }}</option>
          <option v-for="s in STATES" :key="s" :value="s">{{ t(`wireNumbers.state.${s}`) }}</option>
        </select>
      </span>
    </div>
    <div class="apply-row">
      <button class="apply" :disabled="!manyState" @click="applyMany">{{ t("properties.apply") }}</button>
    </div>
  </template>

  <WireNumberConfirm
    v-if="confirm"
    :from="confirm.from"
    :to="confirm.to"
    :wires="confirm.wires"
    :state="confirm.state"
    @change="confirmed" @cancel="cancelled" />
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
