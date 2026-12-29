<script setup lang="ts">
// プロパティの「電位」(画面39)。ネットラベルと電源・接地の印は入力でき、配線は表示だけ。
// 適用はパネルの「適用」が行う (ほかの変更と1回の操作にまとめる)。
import { computed, reactive, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown } from "lucide-vue-next";
import type { Command, Entity, PotentialFact } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { isUnset, rowOfEntity, usePotentialsStore } from "../stores/potentials";
import {
  defOf,
  draftOf,
  factPlace,
  kindLabel,
  netName,
  POLE_TEXT,
  polesOf,
  potentialText,
  sameDef,
  shortList,
  storedDef,
  suppliesText,
  voltsError,
  type PotentialDraft,
} from "./potential";
import { onEnter } from "../composables/composingKey";

const props = defineProps<{
  sheetId: string;
  entity: Entity & { kind: "net_label" | "symbol" | "wire" };
  /** 印のネット名 (印のときだけ。「ネット」の区分に表示する)。空なら、つながっているネットの名前を表示する。 */
  markName?: string;
}>();
const emit = defineEmits<{ apply: [] }>();
const store = useDocumentStore();
const potentials = usePotentialsStore();
const { t } = useI18n();

const attr = computed(() => (props.entity.kind === "wire" ? undefined : props.entity.attrs?.potential));
const draft = reactive<PotentialDraft>(draftOf(attr.value));
watch(
  () => `${props.entity.id}|${attr.value ?? ""}`,
  () => Object.assign(draft, draftOf(attr.value)),
);
watch(() => store.revision, () => void potentials.ensure(), { immediate: true });

/** 配置案の複製シートは電位の決定に含めないので、決定した電位を表示しない。 */
const loaded = computed(
  () => potentials.revision !== null && !store.project?.sheets.find((s) => s.id === props.sheetId)?.variant_of,
);
const row = computed(() => rowOfEntity(potentials.rows, props.sheetId, props.entity.id));
const stored = computed(() => storedDef(attr.value));
const error = computed(() => voltsError(draft));
const dirty = computed(
  () => props.entity.kind !== "wire" && (stored.value === undefined || !sameDef(defOf(draft), stored.value)),
);
const shownName = computed(() => {
  if (props.markName) return props.markName;
  return row.value && !row.value.unnamed ? row.value.name : t("potential.none");
});
const invalid = computed(() => error.value !== null);
const determined = computed(() => (row.value && !row.value.conflicted && !isUnset(row.value) ? row.value : null));
const originBadge = computed(() => {
  const origin = determined.value?.origin;
  return origin === "supply" || origin === "followed" ? { key: `potential.origin.${origin}`, tone: "info" } : { key: "potential.origin.entered", tone: "off" };
});
const threePhase = computed(() => draft.kind === "ac" && (row.value?.system === "ac3" || ["l1", "l2", "l3"].includes(draft.pole)));

/** この要素ではない指定。値の違うものがあれば、それだけを挙げる。 */
const others = computed(() => {
  const facts = row.value?.facts ?? [];
  const rest = facts.filter((f) => f.entity_id !== props.entity.id);
  const own = stored.value;
  const differs = (f: PotentialFact) =>
    !own || f.kind !== own.kind || f.pole !== (own.pole ?? null) || f.nominal_v !== (own.nominal_v ?? null);
  const list = rest.some(differs) ? rest.filter(differs) : rest;
  const texts = list.map((f) => t("potential.otherFact", { value: potentialText(f, t), sheet: f.sheet_name, place: factPlace(f, t) }));
  return shortList(texts, t, 3);
});

function onKind() {
  if (draft.pole && !polesOf(draft.kind).includes(draft.pole)) draft.pole = "";
}

/** 適用する操作。変更がないときと、入力に誤りがあるときは null。 */
function command(): Command | null {
  if (!dirty.value || invalid.value) return null;
  return { type: "set_potential", sheet_id: props.sheetId, id: props.entity.id, potential: defOf(draft) };
}

defineExpose({ command, dirty, invalid });
</script>

<template>
  <template v-if="entity.kind === 'wire'">
    <template v-if="loaded && row">
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.net") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("properties.netName") }}</span>
        <span class="pvalue muted"><span class="cut" :title="netName(row, t)">{{ shownName }}</span></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("potential.section") }}</span>
        <span class="pvalue">
          <span v-if="row.conflicted" class="err">{{ t("potential.conflict") }}</span>
          <template v-else-if="determined">
            <span class="muted">{{ potentialText(determined, t) }}</span>
            <span class="source" :data-tone="originBadge.tone">{{ t(originBadge.key) }}</span>
          </template>
          <template v-else>
            <span class="muted">{{ t("potential.none") }}</span>
            <span class="source" data-tone="warn">{{ t("potential.unset") }}</span>
          </template>
        </span>
      </div>
      <p v-if="!row.labels.length && !determined && !row.conflicted" class="phint">{{ t("potential.placeLabelHint") }}</p>
      <div v-if="row.conflicted" class="phint">
        <button type="button" class="link" @click="potentials.reveal(row)">{{ t("potential.showInList") }}</button>
      </div>
    </template>
  </template>

  <template v-else>
    <template v-if="markName !== undefined">
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.net") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("properties.netName") }}</span>
        <span class="pvalue"><span class="cut mono" :title="shownName">{{ shownName }}</span></span>
      </div>
    </template>
    <div class="sec"><ChevronDown :size="10" /> {{ t("potential.section") }}</div>
    <div class="prow">
      <span class="plabel">{{ t("potential.kindRow") }}</span>
      <span class="pvalue">
        <select v-model="draft.kind" class="bare" data-field="kind" :aria-label="t('potential.kindRow')" @change="onKind">
          <option value="">{{ t("potential.unspecified") }}</option>
          <option v-for="k in (['dc', 'ac', 'pe', 'signal'] as const)" :key="k" :value="k">{{ kindLabel(k, t) }}</option>
          <!-- 「不明」はコマンドで指定した値を表示するためだけに出す -->
          <option v-if="draft.kind === 'unknown'" value="unknown">{{ kindLabel("unknown", t) }}</option>
        </select>
        <span v-if="draft.kind" class="source" data-tone="off">{{ t("potential.origin.entered") }}</span>
      </span>
    </div>

    <template v-if="draft.kind === 'dc' || draft.kind === 'ac'">
      <div class="prow">
        <span class="plabel">{{ t("potential.poleRow") }}</span>
        <span class="pvalue">
          <select v-model="draft.pole" class="bare" data-field="pole" :aria-label="t('potential.poleRow')">
            <option value="">{{ t("potential.unspecified") }}</option>
            <option v-for="p in polesOf(draft.kind)" :key="p" :value="p">{{ POLE_TEXT[p] }}</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("potential.voltsRow") }}</span>
        <span class="pvalue">
          <input
            v-model="draft.volts"
            class="bare mono"
            :class="{ err: error }"
            data-field="volts"
            spellcheck="false"
            :aria-label="t('potential.voltsRow')"
            :aria-invalid="!!error"
            @keydown.enter="onEnter($event, () => emit('apply'))"
          />
          V
        </span>
      </div>
      <p v-if="error" class="phint err">{{ t(error) }}</p>
      <div v-if="loaded" class="prow">
        <span class="plabel">{{ t("potential.systemRow") }}</span>
        <span class="pvalue muted">{{ row?.system ? t(`potential.system.${row.system}`) : t("potential.none") }}</span>
      </div>
    </template>

    <template v-if="loaded && !draft.kind && !stored && !row?.conflicted">
      <div class="prow">
        <span class="plabel">{{ t("potential.determinedRow") }}</span>
        <span class="pvalue">
          <span class="muted">{{ determined ? potentialText(determined, t) : t("potential.none") }}</span>
          <span v-if="determined" class="source" :data-tone="originBadge.tone">{{ t(originBadge.key) }}</span>
          <span v-else class="source" data-tone="warn">{{ t("potential.unset") }}</span>
        </span>
      </div>
    </template>
    <div v-if="loaded && row?.supplies.length && (draft.kind || determined)" class="prow">
      <span class="plabel">{{ t("potential.supplyRow") }}</span>
      <span class="pvalue muted"><span :title="suppliesText(row.supplies, t)">{{ suppliesText(row.supplies, t, 3) }}</span></span>
    </div>
    <template v-if="loaded && !draft.kind && !stored && !row?.conflicted">
      <p v-if="!determined" class="phint">{{ t("potential.notDecidedHint") }}</p>
      <p v-else-if="determined.origin === 'supply'" class="phint">{{ t("potential.supplyHint") }}</p>
    </template>
    <p v-if="threePhase" class="phint">{{ t("potential.threePhaseHint") }}</p>
    <template v-if="row?.conflicted">
      <p class="phint err">{{ t("potential.conflictNotice") }} {{ others ? t("potential.others", { list: others }) : "" }}</p>
      <div class="phint">
        <button type="button" class="link" @click="potentials.reveal(row)">{{ t("potential.showInList") }}</button>
      </div>
    </template>
  </template>
</template>

<style scoped>
.sec {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 9px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
  background: var(--hover-bg);
}
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  background: var(--card-bg);
  color: var(--ui-text);
}
.bare {
  width: 100%;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: 10px;
  color: var(--ui-text);
  padding: 2px 0;
}
.mono { font-family: var(--mono-font); }
.muted { color: var(--ui-muted); }
.cut { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.err, .bare.err { color: var(--err-fg); }
.source { flex: none; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 8px; white-space: nowrap; }
.source[data-tone="info"] { color: var(--info-fg); background: var(--info-bg); }
.source[data-tone="off"] { color: var(--ui-muted); background: var(--off-bg); }
.source[data-tone="warn"] { color: var(--warn-fg); background: var(--warn-bg); }
.phint { margin: 0; font-size: 10px; line-height: 1.45; padding: 5px 9px; color: var(--ui-muted); }
.phint.err { color: var(--err-fg); }
.link {
  border: none;
  background: transparent;
  padding: 0;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
</style>
