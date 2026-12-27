<script setup lang="ts">
// 線番の自動採番ダイアログ (画面33)。件数を見て方式を選び、renumber_wires を1回だけ送る (undo一発で戻る)。
import { X } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore, type NumberingScope, type RenumberMode } from "../stores/wireNumbers";

import { useModal } from "./modalRegistry";
import { DEFAULT_RULE, presetOf } from "./numberingRule";
const wireNumbers = useWireNumbersStore();
const ui = useUiStore();
const { t } = useI18n();

const SCOPES: NumberingScope[] = ["project", "sheet", "selection"];
const MODES: RenumberMode[] = ["append", "except_manual", "renumber"];

const store = useDocumentStore();
/** 書式の名前と、この図面での番号の例。 */
const example = ref("");
const formatSummary = computed(() => {
  const preset = presetOf(store.project?.wire_numbering ?? DEFAULT_RULE);
  return [t(`wireNumbers.preset.${preset}`), example.value].filter(Boolean).join(" ");
});
watch(
  () => wireNumbers.open,
  async (open) => {
    if (!open) return;
    const rule = store.project?.wire_numbering ?? DEFAULT_RULE;
    const rows = await ipc.previewWireNumbering(rule).catch(() => []);
    example.value = rows.slice(0, 3).map((r) => r.number).join(", ");
  },
  { immediate: true },
);

const rows = computed(() => {
  const c = wireNumbers.counts;
  if (!c) return [];
  const mode = wireNumbers.mode;
  const kept = t("wireNumbers.after.keep");
  const redo = t("wireNumbers.after.renumber");
  return [
    { state: t("wireNumbers.unnumbered"), badge: "", count: c.unnumbered, after: c.unnumbered ? t("wireNumbers.after.number") : t("wireNumbers.none") },
    { state: t("wireNumbers.state.auto"), badge: "off", count: c.auto, after: mode === "append" ? kept : redo },
    { state: t("wireNumbers.state.manual"), badge: "info", count: c.manual, after: mode === "renumber" ? redo : kept },
    { state: t("wireNumbers.state.issued"), badge: "ok", count: c.issued, after: kept },
  ];
});

/** 未採番がないとき、番号を付け直せる方式の名前 (付け直せる線番がなければ空)。 */
const again = computed(() => {
  const c = wireNumbers.counts;
  if (c?.auto) return t("wireNumbers.modes.except_manual");
  return c?.manual ? t("wireNumbers.modes.renumber") : "";
});

watch(
  () => [wireNumbers.open, wireNumbers.scope],
  () => {
    if (wireNumbers.open) void wireNumbers.refreshCounts();
  },
);

function cancel() {
  if (wireNumbers.open) wireNumbers.cancel();
}

async function run() {
  const scope = wireNumbers.scope;
  const sheet = wireNumbers.sheetName;
  const count = await wireNumbers.run();
  if (wireNumbers.error) {
    ui.log(wireNumbers.error, "error");
    return;
  }
  if (count === null) return;
  ui.log(
    scope === "project"
      ? t("wireNumbers.doneProjectLog", { count })
      : t("wireNumbers.doneSheetLog", { count, sheet }),
  );
  if (wireNumbers.otherSheets.length) {
    ui.log(t("wireNumbers.otherSheetsLog", { sheets: wireNumbers.otherSheets.join(", ") }));
  }
  // 図面に付いていた線番が変わったことは、必ず前後の番号で知らせる
  const { changed } = wireNumbers;
  if (changed.length) {
    ui.log(t("wireNumbers.changedLog", { count: changed.length, list: changed.join(", ") }), "warning");
  }
}

// 開いている間は、図面側のキー操作を止める (Esc はこのダイアログを閉じる)
useModal(() => wireNumbers.open, cancel);
</script>

<template>
  <div v-if="wireNumbers.open" class="overlay" @click.self="cancel">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("wireNumbers.title") }}</span>
        <button class="close" :title="t('wireNumbers.close')" @click="cancel"><X :size="14" /></button>
      </div>

      <div class="dbody">
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.format") }}</span>
          <span>{{ formatSummary }}</span>
          <button class="link" @click="wireNumbers.openFormat()">{{ t("wireNumbers.changeFormat") }}</button>
        </div>
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.scope") }}</span>
          <span class="choices inline">
            <label
              v-for="s in SCOPES"
              :key="s"
              class="choice"
              :class="{ off: s === 'selection' && !wireNumbers.selected.length }"
            >
              <input
                v-model="wireNumbers.scope"
                type="radio"
                :value="s"
                :disabled="s === 'selection' && !wireNumbers.selected.length"
              />
              {{ t(`wireNumbers.scopes.${s}`) }}
            </label>
          </span>
        </div>
        <div class="frow">
          <span class="flabel">{{ t("wireNumbers.existing") }}</span>
          <span class="choices">
            <label v-for="m in MODES" :key="m" class="choice">
              <input v-model="wireNumbers.mode" type="radio" :value="m" />
              {{ t(`wireNumbers.modes.${m}`) }}
              <span class="sub">{{ t(`wireNumbers.modeHints.${m}`) }}</span>
            </label>
          </span>
        </div>

        <table v-if="rows.length" class="tbl">
          <thead>
            <tr>
              <th>{{ t("wireNumbers.table.state") }}</th>
              <th>{{ t("wireNumbers.table.count") }}</th>
              <th>{{ t("wireNumbers.table.after") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="row.state">
              <td><span :class="row.badge && ['badge', row.badge]">{{ row.state }}</span></td>
              <td>{{ row.count }}</td>
              <td>{{ row.after }}</td>
            </tr>
          </tbody>
        </table>

        <p v-if="wireNumbers.mode === 'renumber' && wireNumbers.counts?.manual" class="msgbox warn">
          {{ t("wireNumbers.replaceManual", { count: wireNumbers.counts.manual }) }}
        </p>
        <p v-if="wireNumbers.mode === 'append' && wireNumbers.counts && !wireNumbers.counts.changes" class="caption">
          {{ t("wireNumbers.nothingToNumber") }}<template v-if="again">{{ t("wireNumbers.renumberHint", { mode: again }) }}</template>
        </p>
        <p v-if="wireNumbers.error" class="error">{{ wireNumbers.error }}</p>
      </div>

      <div class="dfoot">
        <button class="btn primary" :disabled="wireNumbers.running || !wireNumbers.canRun" @click="run">
          {{ wireNumbers.running ? t("wireNumbers.running") : t("wireNumbers.run") }}
        </button>
        <button class="btn" @click="cancel">{{ t("wireNumbers.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.choices.inline { flex-flow: row wrap; gap: 6px 12px; }
.dialog { width: min(480px, 94vw); }
.link { border: 0; background: none; padding: 0; font-size: 11px; font-weight: 600; color: var(--acad-blue); cursor: pointer; }
</style>
