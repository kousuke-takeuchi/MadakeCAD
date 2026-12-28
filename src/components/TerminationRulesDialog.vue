<script setup lang="ts">
// 端末処理のルールのダイアログ (design/opendesign/screens/38-termination-rules.html)。
import { ArrowDown, ArrowUp, CircleX, Plus, Trash2, TriangleAlert, X } from "lucide-vue-next";
import { nextTick, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { EndKind } from "../ipc";
import { useTerminationRulesStore, type RuleError, type RuleField } from "../stores/terminationRules";
import { useUiStore } from "../stores/ui";
import { useModal } from "./modalRegistry";

const rules = useTerminationRulesStore();
const ui = useUiStore();
const { t } = useI18n();

const TERMINAL_KINDS = ["feed_through", "multi_level", "fuse", "disconnect"];
const END_KINDS: EndKind[] = ["none", "ferrule", "twin_ferrule", "ring", "fork", "pin", "other"];

const isBad = (row: number, field: RuleField) => rules.errors.some((e) => e.row === row && e.fields.includes(field));

const ERROR_KEYS: Record<RuleError["kind"], string> = { range: "errRange", sq: "errSq", strip: "errStrip" };
const errorLine = (e: RuleError) => t(`terminationRules.${ERROR_KEYS[e.kind]}`, { row: e.row + 1 });

const value = (event: Event) => (event.target as HTMLInputElement | HTMLSelectElement).value;

const grid = ref<HTMLElement | null>(null);
/** 行を移動し、移動した行のボタンにフォーカスを残す (同じキーで続けて移動できるように。接続順の編集と同じ)。 */
async function moveRow(index: number, step: -1 | 1) {
  rules.moveRow(index, step);
  await nextTick();
  const row = grid.value?.querySelectorAll(".er:not(.head)")[index + step];
  const buttons = [...(row?.querySelectorAll<HTMLButtonElement>(".m button") ?? [])];
  if (step > 0) buttons.reverse();
  buttons.find((b) => !b.disabled)?.focus();
}

async function save() {
  const count = await rules.save();
  if (count !== null) ui.log(t("terminationRules.savedLog", { count }));
}

useModal(() => rules.open, () => rules.cancel());
</script>

<template>
  <div v-if="rules.open" class="overlay" @click.self="rules.cancel()">
    <div class="dialog" role="dialog" :aria-label="t('terminationRules.title')">
      <div class="dhead">
        <span>{{ t("terminationRules.title") }}</span>
        <button class="close" :title="t('terminationRules.close')" @click="rules.cancel()"><X :size="14" /></button>
      </div>

      <div class="dbody">
        <p class="caption">{{ t("terminationRules.caption") }}</p>
        <div class="frow">
          <button class="btn small" @click="rules.addRow()"><Plus :size="11" />{{ t("terminationRules.addRow") }}</button>
          <span class="muted">{{ t("terminationRules.units") }}</span>
          <span class="grow" />
          <span class="muted">{{ t("terminationRules.count", { count: rules.draft.length }) }}</span>
        </div>

        <div ref="grid" class="egrid">
          <div class="er head">
            <span class="o">{{ t("terminationRules.order") }}</span>
            <span class="s">{{ t("terminationRules.sqMin") }}</span>
            <span class="s">{{ t("terminationRules.sqMax") }}</span>
            <span class="k">{{ t("terminationRules.terminalKind") }}</span>
            <span class="e">{{ t("terminationRules.treatment") }}</span>
            <span class="n">{{ t("terminationRules.partNo") }}</span>
            <span class="l">{{ t("terminationRules.strip") }}</span>
            <span class="m">{{ t("terminationRules.move") }}</span>
            <span class="d" />
          </div>
          <div v-if="rules.draft.length === 0" class="empty">{{ t("terminationRules.empty") }}</div>
          <div
            v-for="(row, i) in rules.draft"
            :key="i"
            class="er"
            :class="{ sel: rules.selected === i }"
            @focusin="rules.selected = i"
          >
            <span class="o">{{ i + 1 }}</span>
            <span class="s" :class="{ bad: isBad(i, 'sqMin') }">
              <input class="cell mono" inputmode="decimal" :aria-label="t('terminationRules.sqMin')" :value="row.sqMin" @input="rules.updateRow(i, { sqMin: value($event) })" />
            </span>
            <span class="s" :class="{ bad: isBad(i, 'sqMax') }">
              <input class="cell mono" inputmode="decimal" :aria-label="t('terminationRules.sqMax')" :value="row.sqMax" @input="rules.updateRow(i, { sqMax: value($event) })" />
            </span>
            <span class="k">
              <select class="cell" :aria-label="t('terminationRules.terminalKind')" :value="row.terminalKind" @change="rules.updateRow(i, { terminalKind: value($event) })">
                <option value="">{{ t("terminationRules.allKinds") }}</option>
                <option v-for="kind in TERMINAL_KINDS" :key="kind" :value="kind">{{ t(`terminals.terminalKind.${kind}`) }}</option>
                <option v-if="row.terminalKind && !TERMINAL_KINDS.includes(row.terminalKind)" :value="row.terminalKind">{{ row.terminalKind }}</option>
              </select>
            </span>
            <span class="e">
              <select class="cell" :aria-label="t('terminationRules.treatment')" :value="row.treatment" @change="rules.updateRow(i, { treatment: value($event) as EndKind })">
                <option v-for="kind in END_KINDS" :key="kind" :value="kind">{{ t(`connections.kinds.${kind}`) }}</option>
              </select>
            </span>
            <span class="n">
              <input class="cell mono" spellcheck="false" :aria-label="t('terminationRules.partNo')" :title="row.partNo" :value="row.partNo" @input="rules.updateRow(i, { partNo: value($event) })" />
            </span>
            <span class="l" :class="{ bad: isBad(i, 'strip') }">
              <input class="cell mono" inputmode="decimal" :aria-label="t('terminationRules.strip')" :value="row.strip" @input="rules.updateRow(i, { strip: value($event) })" />
            </span>
            <span class="m">
              <button class="ibtn boxed" :title="t('terminationRules.moveUp')" :disabled="i === 0" @click="moveRow(i, -1)"><ArrowUp :size="11" /></button>
              <button class="ibtn boxed" :title="t('terminationRules.moveDown')" :disabled="i === rules.draft.length - 1" @click="moveRow(i, 1)"><ArrowDown :size="11" /></button>
            </span>
            <span class="d">
              <button class="ibtn" :title="t('terminationRules.deleteRow')" @click="rules.removeRow(i)"><Trash2 :size="12" /></button>
            </span>
          </div>
        </div>

        <div v-if="rules.errors.length" class="msgbox err">
          <CircleX :size="13" />
          <span><template v-for="(e, n) in rules.errors" :key="`${e.row}-${e.kind}`"><br v-if="n" />{{ errorLine(e) }}</template></span>
        </div>
        <div v-if="rules.unused.length" class="msgbox warn">
          <TriangleAlert :size="13" />
          <span><template v-for="(u, n) in rules.unused" :key="u.row"><br v-if="n" />{{ t(u.all ? "terminationRules.unusedAll" : "terminationRules.unusedCovered", { row: u.row + 1, first: u.first + 1 }) }}</template></span>
        </div>
        <div v-if="rules.outdated" class="msgbox warn">
          <TriangleAlert :size="13" />
          <span>{{ t("terminationRules.outdated") }}</span>
        </div>
        <div v-if="rules.saveError" class="msgbox err">
          <CircleX :size="13" />
          <span>{{ rules.saveError }}</span>
        </div>
      </div>

      <div class="dfoot">
        <button class="btn primary" :disabled="!rules.canSave" @click="save">{{ t("terminationRules.save") }}</button>
        <button class="btn" @click="rules.cancel()">{{ t("terminationRules.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped src="./ruleDialogs.css"></style>
<style scoped>
.dialog { width: min(800px, 94vw); }
.btn.small { display: inline-flex; flex: none; align-items: center; gap: 4px; padding: 4px 10px; font-weight: 400; }
.egrid { flex: none; border: 1px solid var(--ribbon-line); border-radius: 4px; background: var(--card-bg); overflow: hidden; }
.er { display: flex; align-items: stretch; border-bottom: 1px solid var(--ribbon-line); }
.er:last-child { border-bottom: none; }
.er.head { background: var(--input-bg); }
.er.head > span { padding: 6px 8px; font-size: 10px; font-weight: 600; color: var(--ui-placeholder); }
.er.sel { background: var(--sel-blue); }
.er > span { display: flex; align-items: center; min-width: 0; padding: 2px 4px; font-size: 11px; }
.o { width: 44px; flex: none; }
.er > .o { padding-left: 8px; }
.s { width: 78px; flex: none; }
.k { width: 104px; flex: none; }
.e { width: 134px; flex: none; }
.n { flex: 1; min-width: 0; }
.l { width: 86px; flex: none; }
.m { width: 66px; flex: none; gap: 4px; }
.d { width: 36px; flex: none; justify-content: center; }
.er > .bad { box-shadow: inset 0 0 0 1px var(--err-fg); border-radius: 4px; }
.cell { width: 100%; min-width: 0; padding: 3px; border: 1px solid transparent; border-radius: 4px; background: transparent; color: var(--ui-text); font-size: 11px; text-overflow: ellipsis; outline: none; }
.cell:hover { border-color: var(--ribbon-line); }
.cell:focus { border-color: var(--acad-blue); background: var(--card-bg); }
.ibtn { display: flex; padding: 3px; border: 1px solid transparent; border-radius: 4px; background: transparent; color: var(--ui-muted); cursor: pointer; }
.ibtn.boxed { border-color: var(--ribbon-line); background: var(--card-bg); }
.ibtn:hover:not(:disabled) { background: var(--hover-bg); }
.ibtn:disabled { color: var(--off-fg); cursor: default; }
.empty { padding: 10px 8px; font-size: 11px; color: var(--ui-muted); }
</style>
