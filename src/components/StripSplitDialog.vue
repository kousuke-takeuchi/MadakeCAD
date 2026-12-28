<script setup lang="ts">
// 端子台のシンボル1つを2つに分けるダイアログ (画面40)。確定すると閉じて、新しいシンボルの位置を
// 図面で指定する (分けるのは位置をクリックしたとき、split_strip_symbol 1回)。
import { computed, inject, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { CircleX, Info, X } from "lucide-vue-next";
import { defaultSplit, planSplit, polesToString, type StripSymbol } from "../canvas/stripSplit";
import { rowWiring, splitWiring } from "../canvas/stripSplitWiring";
import { levelLetter } from "../canvas/terminalNo";
import { useDocumentStore } from "../stores/document";
import { useTerminalsStore } from "../stores/terminals";
import type { EditorController } from "../tools/controller";
import { useModal } from "./modalRegistry";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: [] }>();

const { t } = useI18n();
const terminals = useTerminalsStore();
const doc = useDocumentStore();
const controller = inject<EditorController>("controller")!;

const picked = ref("");
const input = ref("");

const symbols = computed(() => terminals.stripSymbols);
const symbol = computed<StripSymbol | undefined>(() => symbols.value.find((s) => s.entityId === picked.value));
const onePole = computed(() => (symbol.value?.poles.length ?? 0) < 2);

function pick(s: StripSymbol) {
  picked.value = s.entityId;
  input.value = defaultSplit(s.poles);
}

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    const current = symbols.value.find((s) => s.entityId === terminals.entityId) ?? symbols.value[0];
    if (current) pick(current);
  },
  { immediate: true },
);

/** 端子の書き方 (続き番号は「5 から 8」、それ以外は「1-4,9」)。 */
function rangeText(poles: readonly number[]): string {
  const [first, last] = [poles[0], poles[poles.length - 1]];
  return poles.length > 1 && last - first === poles.length - 1
    ? t("terminals.split.range", { from: first, to: last })
    : polesToString(poles);
}

const plan = computed(() => (symbol.value && !onePole.value ? planSplit(input.value, symbol.value.poles) : null));
/** 分けるシンボルの行ごとの配線。 */
const rows = computed(() => {
  const s = symbol.value;
  const sheet = doc.project?.sheets.find((x) => x.id === s?.sheetId);
  const entity = s && sheet?.entities[s.entityId];
  if (!props.open || !sheet || !entity || entity.kind !== "symbol") return [];
  const def = doc.resolveInstance(entity);
  return def ? rowWiring(sheet, entity, def, doc.resolveInstance) : [];
});
const wiring = computed(() =>
  symbol.value && plan.value && "moved" in plan.value ? splitWiring(rows.value, symbol.value.poles, plan.value) : null,
);
const result = computed(() =>
  plan.value && "moved" in plan.value && !wiring.value?.blocked.length ? plan.value : null,
);

/** 新しいシンボルの端子番号。番号を変更していない端子台では空。 */
const movedNumbers = computed(() => {
  const s = symbol.value;
  const numbers = new Map(terminals.deviceContent?.content.terminals?.map((x) => [x.key, x.number]));
  if (!s || !result.value || !numbers.size) return "";
  const levels = Array.from({ length: s.levels }, (_, i) => (s.levels > 1 ? levelLetter(i) : ""));
  const shown = result.value.moved.flatMap((p) => levels.map((l) => numbers.get(`${p}${l}`) ?? `${p}${l}`));
  return shown.length > 8 ? t("terminals.split.range", { from: shown[0], to: shown[shown.length - 1] }) : shown.join(", ");
});

const errorText = computed(() => {
  const p = plan.value;
  if (!p || !symbol.value) return "";
  if ("moved" in p) {
    const w = wiring.value;
    if (!w?.blocked.length) return "";
    return t("terminals.split.error.wired", { terminals: rangeText(w.blocked), first: rangeText(w.first) });
  }
  if (p.code !== "unknown") return t(`terminals.split.error.${p.code}`);
  return t("terminals.split.error.unknown", {
    terminals: rangeText(p.unknown),
    range: rangeText(symbol.value.poles),
  });
});

function close() {
  emit("close");
}

/** 「配置」: ダイアログを閉じて、新しいシンボルの位置の指定に入る。 */
function place() {
  const s = symbol.value;
  const r = result.value;
  if (!s || !r) return;
  const sheet = doc.project?.sheets.find((x) => x.id === s.sheetId);
  const entity = sheet?.entities[s.entityId];
  if (!entity || entity.kind !== "symbol") return;
  const symbolId = `terminal_block_${r.moved.length}p${s.levels === 1 ? "" : `_${s.levels}l`}`;
  const reference = entity.reference;
  close();
  terminals.close();
  controller.startStripSplit({
    sheetId: s.sheetId,
    entityId: s.entityId,
    poles: polesToString(r.moved),
    reference,
    label: rangeText(r.moved),
    ghost: {
      ...entity,
      id: "ghost",
      symbol_id: symbolId,
      attrs: { strip_poles: polesToString(r.moved) },
    },
  });
}

useModal(() => props.open, close);
</script>

<template>
  <div v-if="open" class="overlay" @click.self="close">
    <div class="dialog" role="dialog" aria-modal="true">
      <div class="titlebar">
        <span class="title">{{ t("terminals.split.title", { reference: terminals.reference }) }}</span>
        <button class="close" :title="t('terminals.close')" @click="close"><X :size="14" /></button>
      </div>
      <div class="content">
        <p class="caption">{{ t("terminals.split.caption") }}</p>

        <div class="group-title">{{ t("terminals.split.symbols") }}</div>
        <table class="table">
          <thead>
            <tr>
              <th>{{ t("terminals.col.place") }}</th>
              <th class="drawn">{{ t("terminals.split.drawn") }}</th>
              <th class="count">{{ t("terminals.split.count") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="s in symbols"
              :key="s.entityId"
              class="pickable"
              :class="{ selected: s.entityId === picked }"
              :aria-selected="s.entityId === picked"
              @click="pick(s)"
            >
              <td>{{ s.sheetName }} · {{ s.zone }}</td>
              <td class="mono">{{ polesToString(s.poles) }}</td>
              <td class="mono">{{ s.poles.length }}</td>
            </tr>
          </tbody>
        </table>

        <label class="field">
          <span>{{ t("terminals.split.input") }}</span>
          <input
            v-model="input"
            type="text"
            class="input mono"
            :class="{ bad: errorText !== '' }"
            :readonly="onePole"
          />
          <span class="hint">{{ t("terminals.split.inputHint") }}</span>
        </label>

        <div v-if="errorText" class="message err">
          <CircleX :size="12" /><span>{{ errorText }}</span>
        </div>
        <div v-if="onePole" class="message info">
          <Info :size="12" /><span>{{ t("terminals.split.onePole") }}</span>
        </div>
        <div v-if="symbol && symbol.levels > 1" class="message info">
          <Info :size="12" /><span>{{ t("terminals.split.levels") }}</span>
        </div>

        <div v-if="movedNumbers" class="message info">
          <Info :size="12" /><span>{{ t("terminals.split.numbers", { numbers: movedNumbers }) }}</span>
        </div>
        <div v-if="result && wiring?.loose" class="message info">
          <Info :size="12" />
          <span>{{ t("terminals.split.wires", { terminals: rangeText(result.moved), count: wiring.loose }) }}</span>
        </div>

        <template v-if="result">
          <div class="group-title">{{ t("terminals.split.after") }}</div>
          <table class="table">
            <thead>
              <tr>
                <th class="name">{{ t("terminals.split.symbol") }}</th>
                <th class="drawn">{{ t("terminals.split.drawn") }}</th>
                <th class="count">{{ t("terminals.split.count") }}</th>
                <th>{{ t("terminals.split.position") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr class="current">
                <td>{{ t("terminals.split.current") }}</td>
                <td class="mono">{{ polesToString(result.kept) }}</td>
                <td class="mono">{{ result.kept.length }}</td>
                <td>{{ t("terminals.split.unchanged") }}</td>
              </tr>
              <tr class="added">
                <td>{{ t("terminals.split.added") }}</td>
                <td class="mono">{{ polesToString(result.moved) }}</td>
                <td class="mono">{{ result.moved.length }}</td>
                <td>{{ t("terminals.split.later") }}</td>
              </tr>
            </tbody>
          </table>
        </template>
      </div>
      <div class="footer">
        <button class="btn primary" :disabled="!result" @click="place">{{ t("terminals.split.place") }}</button>
        <button class="btn" @click="close">{{ t("terminals.split.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: var(--scrim);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 60;
}
.dialog {
  width: min(560px, 96vw);
  max-height: 90vh;
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  display: flex;
  flex-direction: column;
  font-size: 11px;
  color: var(--ui-text);
}
.titlebar { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--ribbon-line); }
.title { flex: 1; font-weight: 600; font-size: 12px; }
.close { background: none; border: none; color: var(--ui-muted); cursor: pointer; display: flex; }
.content { display: flex; flex-direction: column; gap: 8px; padding: 12px; overflow: auto; }
.caption { margin: 0; color: var(--ui-muted); }
.group-title { font-weight: 600; }
.table { border-collapse: collapse; width: 100%; background: var(--card-bg); border: 1px solid var(--ribbon-line); }
.table th, .table td { text-align: left; padding: 3px 8px; border-bottom: 1px solid var(--ribbon-line); }
.table th { color: var(--ui-muted); font-weight: 500; }
.name { width: 170px; }
.drawn { width: 110px; }
.count { width: 60px; }
.pickable { cursor: pointer; }
.pickable.selected { background: var(--hover-bg); font-weight: 600; }
.field { display: flex; align-items: center; gap: 8px; }
.input {
  width: 140px;
  background: var(--input-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 3px 6px;
  color: var(--ui-text);
}
.input.bad { border-color: var(--err-fg); }
.hint { color: var(--ui-muted); font-size: 10px; }
.message { display: flex; align-items: flex-start; gap: 6px; padding: 5px 6px; border-radius: 4px; }
.message.err { background: var(--err-bg); color: var(--err-fg); }
.message.info { background: var(--info-bg); color: var(--info-fg); }
.footer { display: flex; justify-content: flex-end; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--ribbon-line); }
.btn {
  min-width: 72px;
  padding: 4px 12px;
  border-radius: 4px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  color: var(--ui-text);
  cursor: pointer;
}
.btn.primary { background: var(--acad-blue); border-color: var(--acad-blue); color: var(--card-bg); }
.btn:disabled { opacity: 0.5; cursor: default; }
.mono { font-family: var(--mono-font); }
</style>
