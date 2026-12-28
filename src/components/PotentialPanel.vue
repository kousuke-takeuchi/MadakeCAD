<script setup lang="ts">
// 電位の一覧 (デザイン: design/opendesign/screens/39-potentials.html)。下部のパネル。
// 不一致を先頭に表示し、行を選ぶと電位を指定したラベルや印 (なければ配線) を図面で選択する。
import { CircleDashed, CircleX, X } from "lucide-vue-next";
import { computed, inject, nextTick, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { EntityRef, PotentialRow } from "../ipc";
import type { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { isConflict, isUnset, rowKey, usePotentialsStore } from "../stores/potentials";
import { factPlace, kindLabel, netName, POLE_TEXT, potentialText, suppliesText, voltsText } from "./potential";

const potentials = usePotentialsStore();
const store = useDocumentStore();
const { t } = useI18n();
const controller = inject<EditorController>("controller")!;

// 読み込むのは開いている間だけ
watch(
  () => [potentials.panelOpen, store.revision] as const,
  ([open]) => {
    if (open) void potentials.ensure();
  },
  { immediate: true },
);

const conflicts = computed(() => potentials.onSheet.filter(isConflict).length);
const unset = computed(() => potentials.onSheet.filter(isUnset).length);
const hidden = computed(() => potentials.onSheet.length - potentials.visible.length);
/** 絞り込みに出すシート (番号はプロジェクトの並び順)。電位の決定に含めない配置案の複製は出さない。 */
const sheets = computed(() =>
  (store.project?.sheets ?? []).map((s, i) => ({ id: s.id, label: `${i + 1}. ${s.name}`, copy: !!s.variant_of })).filter((s) => !s.copy),
);
/**
 * 行の文字。数千行になるので、同じ文言は1回だけ引き、行を選んだだけでは作り直さない。
 */
const lines = computed(() => {
  const words = new Map<string, string>();
  const word = (key: string, values?: Record<string, unknown>) => {
    if (values) return t(key, values);
    let text = words.get(key);
    if (text === undefined) words.set(key, (text = t(key)));
    return text;
  };
  return potentials.visible.map((r) => {
    const conflict = isConflict(r);
    const unset = isUnset(r);
    const known = !conflict && !unset;
    return {
      r,
      key: rowKey(r),
      conflict,
      unset,
      name: netName(r, word),
      kind: conflict ? word("potential.conflict") : unset ? word("potential.none") : kindLabel(r.kind, word),
      pole: known && r.pole ? POLE_TEXT[r.pole] : "",
      volts: known && r.nominal_v !== null ? voltsText(r.nominal_v) : "",
      system: known && r.system ? word(`potential.system.${r.system}`) : "",
      origin: conflict ? "" : word(`potential.origin.${unset ? "unknown" : r.origin}`),
      tone: unset ? "warn" : r.origin === "entered" ? "plain" : "info",
      supplies: suppliesText(r.supplies, word),
      sheets: r.sheets.join(word("potential.separator")),
    };
  });
});

// 行ごとに読むと、その数だけ反応の記録が増える
const openRow = computed(() => potentials.openRow);

const body = ref<HTMLElement | null>(null);
watch(
  () => [potentials.panelOpen, potentials.selectedKey],
  async () => {
    await nextTick();
    body.value?.querySelector(".row.sel")?.scrollIntoView?.({ block: "nearest" });
  },
);

function show(at: EntityRef) {
  if (at.sheet_id !== store.activeSheetId) store.activeSheetId = at.sheet_id;
  controller.reveal([at.entity_id]);
}

function pick(r: PotentialRow) {
  const key = rowKey(r);
  if (isConflict(r)) potentials.openKey = potentials.openRow === key && potentials.selectedKey === key ? null : key;
  potentials.selectedKey = key;
  const sheet = potentials.shownSheet;
  const target = (sheet ? r.targets.find((x) => x.sheet_id === sheet) : undefined) ?? r.targets[0];
  if (target) show(target);
}

function onSheetSelect(e: Event) {
  potentials.filterSheet((e.target as HTMLSelectElement).value || null);
}
</script>

<template>
  <div v-if="potentials.panelOpen" class="panel potentials">
    <div class="head">
      <span class="title">{{ t("potential.title") }}</span>
      <span v-if="potentials.onSheet.length" class="count">{{ t("potential.netCount", { count: potentials.onSheet.length }) }}</span>
      <button
        v-if="conflicts || potentials.only === 'conflict'"
        class="badge conflict"
        :class="{ sel: potentials.only === 'conflict' }"
        :aria-pressed="potentials.only === 'conflict'"
        :title="t('potential.filterHint')"
        @click="potentials.toggleFilter('conflict')"
      ><CircleX :size="10" />{{ t("potential.conflict") }} {{ conflicts }}</button>
      <button
        v-if="unset || potentials.only === 'unset'"
        class="badge unset"
        :class="{ sel: potentials.only === 'unset' }"
        :aria-pressed="potentials.only === 'unset'"
        :title="t('potential.filterHint')"
        @click="potentials.toggleFilter('unset')"
      >{{ t("potential.unset") }} {{ unset }}</button>
      <span class="spacer" />
      <select class="sheet-filter" :value="potentials.shownSheet ?? ''" :aria-label="t('potential.sheetFilter')" @change="onSheetSelect">
        <option value="">{{ t("potential.allSheets") }}</option>
        <option v-for="s in sheets" :key="s.id" :value="s.id">{{ s.label }}</option>
      </select>
      <button class="close" :title="t('potential.close')" :aria-label="t('potential.close')" @click="potentials.close()"><X :size="12" /></button>
    </div>
    <div ref="body" class="body">
      <div v-if="potentials.revision !== null && !potentials.onSheet.length" class="none">{{ t("potential.empty") }}</div>
      <template v-else-if="potentials.onSheet.length">
        <div class="cols line">
          <span />
          <span>{{ t("properties.netName") }}</span>
          <span>{{ t("potential.kindRow") }}</span>
          <span>{{ t("potential.poleRow") }}</span>
          <span class="num">{{ t("potential.voltsRow") }}</span>
          <span>{{ t("potential.systemRow") }}</span>
          <span>{{ t("potential.originRow") }}</span>
          <span>{{ t("potential.supplyRow") }}</span>
          <span>{{ t("potential.sheetRow") }}</span>
        </div>
        <template v-for="l in lines" :key="l.key">
          <button class="row line" :class="{ sel: potentials.selectedKey === l.key }" @click="pick(l.r)">
            <span class="mark">
              <CircleX v-if="l.conflict" class="err" :size="12" :aria-label="l.kind" />
              <CircleDashed v-else-if="l.unset" class="off" :size="12" :aria-label="l.origin" />
            </span>
            <span class="mono cut" :title="l.name">{{ l.name }}</span>
            <span :class="{ err: l.conflict }">{{ l.kind }}</span>
            <span class="mono">{{ l.pole }}</span>
            <span class="num cut">{{ l.volts }}</span>
            <span class="cut">{{ l.system }}</span>
            <span><span v-if="l.origin" class="tag" :class="l.tone">{{ l.origin }}</span></span>
            <span class="mono cut" :title="l.supplies">{{ l.supplies }}</span>
            <span class="cut" :title="l.sheets">{{ l.sheets }}</span>
          </button>
          <div v-if="l.conflict && openRow === l.key" class="detail">
            <div class="err">{{ t("potential.conflictAction") }}</div>
            <div v-for="(f, i) in l.r.facts" :key="i" class="fact">
              <span class="value">{{ potentialText(f, t) }}</span>
              <span class="where">
                {{ t("potential.factAt", { sheet: f.sheet_name, zone: f.zone, place: factPlace(f, t) }) }}
                <span class="tag" :class="f.entered ? 'plain' : 'info'">{{ t(`potential.origin.${f.entered ? "entered" : "supply"}`) }}</span>
              </span>
              <button type="button" class="link" @click="show(f)">{{ t("potential.showOnDrawing") }}</button>
            </div>
          </div>
        </template>
        <div v-if="hidden" class="hidden-note">{{ t("potential.filterHidden", { count: hidden }) }}</div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.panel {
  flex: none;
  max-height: 200px;
  display: flex;
  flex-direction: column;
  background: var(--palette-bg);
  border-top: 1px solid var(--ribbon-line);
}
.head {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 10px;
  padding: 6px 10px;
  background: var(--palette-head);
}
.title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
.count { font-size: 11px; color: var(--ui-muted); }
.badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 10px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.badge.sel { outline: 1.5px solid currentColor; }
.badge.conflict { color: var(--err-fg); background: var(--err-bg); }
.badge.unset { color: var(--ui-muted); background: var(--off-bg); }
.spacer { flex: 1; }
.sheet-filter {
  width: 150px;
  font-size: 10px;
  padding: 1px 6px;
  border: 1px solid var(--ribbon-line);
  border-radius: 3px;
  background: var(--input-bg);
  color: var(--ui-text);
}
.close { border: none; background: transparent; color: var(--ui-muted); display: flex; cursor: pointer; }
.body { min-height: 0; overflow: auto; }
.line {
  display: grid;
  grid-template-columns: 18px minmax(90px, 1fr) 62px 48px 84px 62px 76px 80px 130px;
  align-items: center;
  min-width: 660px;
  width: 100%;
  text-align: left;
  border: none;
  border-bottom: 1px solid var(--ribbon-line);
  padding: 0 6px;
  font-size: 11px;
  color: var(--ui-text);
}
.line > span { padding: 3px 4px; min-width: 0; }
.cols {
  position: sticky;
  top: 0;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
  background: var(--input-bg);
}
/* 大きな図面でも描画が重くならないように、画面の外の行は描かない */
.row { background: transparent; cursor: pointer; content-visibility: auto; contain-intrinsic-size: auto 24px; }
.row:hover { background: var(--hover-bg); }
.row.sel { background: var(--sel-blue); }
.mark { display: inline-flex; }
.num { text-align: right; }
.mono { font-family: var(--mono-font); }
.cut { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.err { color: var(--err-fg); }
.off { color: var(--off-fg); }
.tag { font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 8px; white-space: nowrap; }
.tag.plain { color: var(--ui-muted); background: var(--off-bg); }
.tag.info { color: var(--info-fg); background: var(--info-bg); }
.tag.warn { color: var(--warn-fg); background: var(--warn-bg); }
.detail {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 660px;
  padding: 4px 10px 6px 28px;
  font-size: 11px;
  color: var(--ui-text);
  border-bottom: 1px solid var(--ribbon-line);
}
.fact { display: flex; align-items: center; gap: 8px; }
.value { width: 110px; flex: none; }
.where { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.link { border: none; background: transparent; padding: 0; color: var(--acad-blue); font-size: 10px; font-weight: 600; cursor: pointer; }
.none { padding: 14px 10px; font-size: 11px; color: var(--ui-muted); }
.hidden-note { padding: 4px 10px; font-size: 10px; color: var(--ui-muted); }
</style>
