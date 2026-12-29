<script setup lang="ts">
// 複数選択のプロパティ (画面02): 「対象」で種類を絞り、入力した値を対象のすべてに1回の操作で設定する。
import { ChevronDown } from "lucide-vue-next";
import { computed, inject, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { shownReference } from "../canvas/deviceTag";
import { autoWirePartNo, WIRE_COLORS } from "../canvas/wireParts";
import { ipc } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumberLabelsStore } from "../stores/wireNumberLabels";
import { WIRE_SQ_CHOICES } from "../stores/wireType";
import type { EditorController } from "../tools/controller";
import MultiDeviceAspects from "./MultiDeviceAspects.vue";
import {
  commonValue,
  partNoCommands,
  rotatable,
  rotationChoices,
  selectedEntities,
  targetGroups,
  useTypedText,
  wireCommands,
  withPartNo,
  type TargetKind,
  type WireEntity,
} from "./multiProperties";
import { targetLabel } from "./multiText";
import { lookupPart } from "./partRating";
import type { SymbolEntity } from "./symbolApply";
import WireNumberPanel from "./WireNumberPanel.vue";
import { entriesOf } from "./wireNumberStates";

const SQ_VALUES = [0.2, ...WIRE_SQ_CHOICES];

const store = useDocumentStore();
const ui = useUiStore();
const labels = useWireNumberLabelsStore();
const controller = inject<EditorController>("controller")!;
const { t } = useI18n();

const entities = computed(() => selectedEntities(store.activeSheet, store.selection));
const groups = computed(() => targetGroups(entities.value));

const target = ref<TargetKind | "all">("all");
// 選び直したら「すべて」に戻す
watch(
  () => [...store.selection].join(),
  () => (target.value = "all"),
);
const shownGroups = computed(() => groups.value.filter((g) => target.value === "all" || g.kind === target.value));
/** 2種類以上を一度に表示している (共通の欄と、種類ごとの見出しを出す)。 */
const mixedView = computed(() => shownGroups.value.length > 1);
const targets = computed(() => shownGroups.value.flatMap((g) => g.entities));

const symbols = computed(() => targets.value.filter((e): e is SymbolEntity => e.kind === "symbol"));
const wires = computed(() => targets.value.filter((e): e is WireEntity => e.kind === "wire"));
const turning = computed(() => rotatable(targets.value));
const choices = computed(() => rotationChoices(turning.value));
const rotation = computed(() => commonValue(turning.value.map((e) => e.rotation ?? 0)));
const showRotation = computed(() => turning.value.length > 0);

const reference = computed(() => commonValue(symbols.value.map((e) => shownReference(store.project, e))));
const parts = computed(() => withPartNo(symbols.value, (e) => store.resolveInstance(e)));
const partNo = computed(() => commonValue(parts.value.map((e) => e.value)));
const partNoField = useTypedText(() => partNo.value ?? "", () => [...store.selection].join());
const color = computed(() => commonValue(wires.value.map((w) => w.color)));
const sq = computed(() => commonValue(wires.value.map((w) => w.sq)));
const sqOptions = computed(() => [...new Set([...SQ_VALUES, ...wires.value.map((w) => w.sq)])].sort((a, b) => a - b));
const wireNumber = computed(() => {
  const project = store.project;
  if (!project) return null;
  return commonValue(wires.value.map((w) => entriesOf(project, [w], labels.groups)[0]?.text ?? t("wireNumbers.none")));
});
const wirePartNo = computed(() =>
  commonValue(wires.value.map((w) => w.part_no || autoWirePartNo(store.project, w.color, w.sq) || "—")),
);

/** メーカーは図面に無いので、型番を部品DBで調べて表示する (編集はできない)。 */
const makers = ref<string[]>([]);
watch(
  () => parts.value.map((e) => e.value.trim()).join("\n"),
  async (key) => {
    const values = key ? key.split("\n") : [];
    const found = new Map<string, string>();
    for (const value of new Set(values)) found.set(value, (await lookupPart(value, (q) => ipc.searchParts(q)))?.maker || "—");
    // 調べている間に選び直したら、古い結果は使わない
    if (key !== parts.value.map((e) => e.value.trim()).join("\n")) return;
    makers.value = parts.value.map((e) => found.get(e.value.trim()) ?? "—");
  },
  { immediate: true },
);
const maker = computed(() => commonValue(makers.value));

function failed(e: unknown) {
  ui.log(t("editTools.applyFailedLog", { message: String(e) }), "error");
}

/** 選んだ配線を書き換える。前の編集が反映されてから、そのときの配線に書く。 */
function setWires(patch: Parameters<typeof wireCommands>[2]) {
  const sheet = store.activeSheet;
  if (!sheet) return;
  const sheetId = sheet.id;
  const ids = wires.value.map((w) => w.id);
  void store.inOrder(async () => {
    const entities = store.project?.sheets.find((s) => s.id === sheetId)?.entities ?? {};
    const fresh = ids.map((id) => entities[id]).filter((e): e is (typeof wires.value)[number] => e?.kind === "wire");
    const commands = wireCommands(sheetId, fresh, patch);
    if (!commands.length) return;
    try {
      await store.executeBatch(commands);
    } catch (e) {
      failed(e);
    }
  });
}

function setColor(value: string) {
  setWires({ color: value });
}
function setSq(value: string) {
  setWires({ sq: Number(value) });
}
function setRotation(value: string) {
  void controller.setRotation(turning.value.map((e) => e.id), Number(value)).catch(failed);
}

async function setPartNo(value: string) {
  const sheet = store.activeSheet;
  if (!sheet) return;
  // 部品DBを調べる間に選び直しても、入力したときの対象に設定する
  const picked = parts.value;
  await store.inOrder(() => writePartNo(sheet.id, picked, value));
}

async function writePartNo(sheetId: string, picked: typeof parts.value, value: string) {
  const { commands, flush } = await partNoCommands(
    {
      find: (sheetId, entityId) => {
        const e = store.project?.sheets.find((s) => s.id === sheetId)?.entities[entityId];
        return e?.kind === "symbol" ? e : null;
      },
      resolve: (e) => store.resolveInstance(e),
      search: (q) => ipc.searchParts(q),
      project: () => store.project,
      inputs: (deviceId) => store.project?.devices?.[deviceId]?.electrical,
      t: (key, values) => t(key, values ?? {}),
    },
    sheetId,
    picked,
    value,
  );
  if (!commands.length) return;
  try {
    await store.executeBatch(commands);
  } catch (e) {
    return failed(e);
  }
  flush((line, severity) => ui.log(line, severity));
}

const value = (ev: Event) => (ev.target as HTMLInputElement | HTMLSelectElement).value;
</script>

<template>
  <div class="prow">
    <span class="plabel">{{ t("editTools.target") }}</span>
    <span class="pvalue">
      <select v-model="target" class="bare" :aria-label="t('editTools.target')">
        <option v-if="groups.length > 1" value="all">{{ t("editTools.all", { n: entities.length }) }}</option>
        <option v-for="g in groups" :key="g.kind" :value="groups.length > 1 ? g.kind : 'all'">
          {{ t("editTools.kindCount", { kind: targetLabel(g.kind, t), n: g.entities.length }) }}
        </option>
      </select>
    </span>
  </div>

  <template v-if="mixedView">
    <div class="sec"><ChevronDown :size="10" /> {{ t("editTools.common") }}</div>
    <div class="prow">
      <span class="plabel">{{ t("editTools.kind") }}</span>
      <span class="pvalue varies">{{ t("editTools.varies") }}</span>
    </div>
  </template>
  <div v-else-if="!symbols.length && !wires.length && shownGroups.length" class="prow">
    <span class="plabel">{{ t("editTools.kind") }}</span>
    <span class="pvalue">{{ targetLabel(shownGroups[0].kind, t) }}</span>
  </div>
  <div v-if="showRotation" class="prow">
    <span class="plabel">{{ t("editTools.rotation") }}</span>
    <span class="pvalue">
      <select class="bare" :aria-label="t('editTools.rotation')" :value="rotation ?? ''" @change="setRotation(value($event))">
        <option v-if="rotation === null" value="" disabled>{{ t("editTools.varies") }}</option>
        <option v-for="r in choices" :key="r" :value="r">{{ r }}°</option>
      </select>
    </span>
  </div>

  <template v-if="symbols.length">
    <div v-if="mixedView" class="sec"><ChevronDown :size="10" /> {{ t("editTools.kindCount", { kind: targetLabel("symbol", t), n: symbols.length }) }}</div>
    <div class="prow">
      <span class="plabel">{{ t("properties.reference") }}</span>
      <span class="pvalue mono" :class="{ varies: reference === null }">{{ reference === null ? t("editTools.varies") : reference || "—" }}</span>
    </div>
    <div v-if="parts.length" class="prow">
      <span class="plabel">{{ t("editTools.partNo") }}</span>
      <span class="pvalue">
        <input
          :key="[...store.selection].join()"
          class="bare mono"
          :aria-label="t('editTools.partNo')"
          :value="partNoField.text.value"
          :placeholder="partNo === null ? t('editTools.varies') : ''"
          spellcheck="false"
          @input="partNoField.type(value($event))"
          @change="setPartNo(value($event))"
          @blur="partNoField.clear()"
        />
      </span>
    </div>
    <div v-if="parts.length" class="prow">
      <span class="plabel">{{ t("editTools.maker") }}</span>
      <span class="pvalue" :class="{ varies: maker === null }">{{ maker ?? t("editTools.varies") }}</span>
    </div>
    <MultiDeviceAspects />
  </template>

  <template v-if="wires.length">
    <div v-if="mixedView" class="sec"><ChevronDown :size="10" /> {{ t("editTools.kindCount", { kind: targetLabel("wire", t), n: wires.length }) }}</div>
    <div class="prow">
      <span class="plabel">{{ t("editTools.color") }}</span>
      <span class="pvalue">
        <span v-if="color" class="swatch" :data-color="color" />
        <select class="bare" :aria-label="t('editTools.color')" :value="color ?? ''" @change="setColor(value($event))">
          <option v-if="color === null" value="" disabled>{{ t("editTools.varies") }}</option>
          <option v-for="v in WIRE_COLORS" :key="v" :value="v">{{ t(`properties.colors.${v}`) }}</option>
        </select>
      </span>
    </div>
    <div class="prow">
      <span class="plabel">{{ t("properties.gauge") }}</span>
      <span class="pvalue">
        <select class="bare mono" :aria-label="t('properties.gauge')" :value="sq ?? ''" @change="setSq(value($event))">
          <option v-if="sq === null" value="" disabled>{{ t("editTools.varies") }}</option>
          <option v-for="v in sqOptions" :key="v" :value="v">{{ v }}sq</option>
        </select>
      </span>
    </div>
    <!-- 配線だけを2本以上選んでいるときは、線番の状態もまとめて変えられる (画面33) -->
    <WireNumberPanel v-if="!mixedView && wires.length > 1" :wires="wires" />
    <div v-else class="prow">
      <span class="plabel">{{ t("wireNumbers.propertyLabel") }}</span>
      <span class="pvalue mono" :class="wireNumber === null ? 'varies' : 'fixed'">{{ wireNumber ?? t("editTools.varies") }}</span>
    </div>
    <div class="prow">
      <span class="plabel">{{ t("properties.partNo") }}</span>
      <span class="pvalue mono" :class="wirePartNo === null ? 'varies' : 'fixed'">{{ wirePartNo ?? t("editTools.varies") }}</span>
    </div>
  </template>

  <p class="note">{{ t("editTools.applyNote") }}</p>
</template>

<style scoped src="./deviceRows.css"></style>
<style scoped>
.sec { display: flex; align-items: center; gap: 4px; padding: 4px 9px; font-size: 10px; font-weight: 600; color: var(--ui-text); background: var(--hover-bg); }
.pvalue.varies, .bare::placeholder { color: var(--ui-placeholder); }
.pvalue.fixed { color: var(--ui-muted); }
.note { margin: 0; padding: 6px 9px; font-size: 10px; line-height: 1.45; color: var(--ui-muted); }
</style>
<style scoped src="./wireSwatch.css"></style>
