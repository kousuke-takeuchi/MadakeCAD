<script setup lang="ts">
// 参照記号の振り直し (画面32)。実行の前に現在と変更後の一覧を表示し、変更後は編集できる。
import { Lock, X } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc, type RenumberRequest, type RenumberRow, type RenumberScope } from "../ipc";
import { useDeviceReferenceStore } from "../stores/deviceReference";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { renumberCaption } from "./deviceReference";
import { useModal } from "./modalRegistry";
import { symbolDisplayName } from "./propertyCommands";

const { t, locale } = useI18n();
const state = useDeviceReferenceStore();
const store = useDocumentStore();
const ui = useUiStore();

const target = ref<RenumberScope["type"]>("project");
const start = ref("1");
const overrides = ref<Record<string, string>>({});
const rows = ref<RenumberRow[]>([]);
const running = ref(false);

const startNumber = computed(() => (/^\d{1,6}$/.test(start.value.trim()) ? Number(start.value) : null));
const scope = computed<RenumberScope>(() => {
  const sheet_id = state.sheetId ?? "";
  if (target.value === "sheet") return { type: "sheet", sheet_id };
  if (target.value === "selection") return { type: "selection", sheet_id, entity_ids: state.selection };
  return { type: "project" };
});
const request = computed<RenumberRequest | null>(() =>
  state.renumberOpen && startNumber.value !== null ? { scope: scope.value, start: startNumber.value, overrides: overrides.value } : null,
);
const caption = computed(() => renumberCaption(rows.value));

watch(
  () => state.renumberOpen,
  (open) => {
    if (!open) return;
    target.value = "project";
    start.value = "1";
    overrides.value = {};
    rows.value = [];
  },
);
// 対象と開始番号を変えたら、手で入力した変更後は使わない
watch([target, start], () => (overrides.value = {}));

// 後から届いた古い答えは使わない
let sequence = 0;
watch(
  [request, () => store.revision],
  async () => {
    const current = ++sequence;
    if (!request.value) return;
    try {
      const next = await ipc.renumberPreview(request.value);
      if (current === sequence) rows.value = next;
    } catch (e) {
      if (current === sequence) ui.log(String(e), "error");
    }
  },
  { deep: true },
);

function partName(row: RenumberRow): string {
  const name =
    row.kind === "general"
      ? symbolDisplayName(row.symbol_id, store.resolveSymbol(row.symbol_id), locale.value)
      : t(`renumber.kind.${row.kind}`);
  return row.part_no ? `${name} ${row.part_no}` : name;
}

function edit(row: RenumberRow, event: Event) {
  overrides.value = { ...overrides.value, [row.device]: (event.target as HTMLInputElement).value };
}

async function run() {
  if (!request.value || !caption.value.canRun) return;
  running.value = true;
  const count = rows.value.filter((r) => r.state === "change").length;
  try {
    await store.execute({ type: "renumber_devices", ...request.value });
    ui.log(t("renumber.doneLog", { count }));
    state.closeRenumber();
  } catch (e) {
    ui.log(String(e), "error");
  } finally {
    running.value = false;
  }
}

useModal(() => state.renumberOpen, () => state.closeRenumber());
</script>

<template>
  <div v-if="state.renumberOpen" class="overlay" @click.self="state.closeRenumber()">
    <div class="dialog">
      <div class="titlebar">
        <span class="title">{{ t("renumber.title") }}</span>
        <button class="close" :title="t('renumber.cancel')" @click="state.closeRenumber()"><X :size="14" /></button>
      </div>
      <div class="body">
        <div class="frow">
          <span class="flabel">{{ t("renumber.scope") }}</span>
          <label class="radio"><input v-model="target" type="radio" value="project" />{{ t("renumber.scopeProject") }}</label>
          <label class="radio"><input v-model="target" type="radio" value="sheet" />{{ t("renumber.scopeSheet") }}</label>
          <label class="radio" :class="{ off: !state.selection.length }">
            <input v-model="target" type="radio" value="selection" :disabled="!state.selection.length" />{{ t("renumber.scopeSelection") }}
          </label>
        </div>
        <div class="frow">
          <label class="flabel" for="renumber-start">{{ t("renumber.start") }}</label>
          <input id="renumber-start" v-model="start" class="start mono" :class="{ invalid: startNumber === null }" inputmode="numeric" />
          <span class="note">{{ t("renumber.order") }}</span>
        </div>
        <div class="grid">
          <table>
            <thead>
              <tr>
                <th>{{ t("renumber.current") }}</th>
                <th>{{ t("renumber.next") }}</th>
                <th>{{ t("renumber.part") }}</th>
                <th>{{ t("renumber.place") }}</th>
                <th>{{ t("renumber.state") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in rows" :key="row.device">
                <td class="mono">{{ row.current }}</td>
                <td class="mono">
                  <span v-if="row.state === 'fixed'" class="ro">{{ row.next }}</span>
                  <input
                    v-else
                    class="cell mono"
                    :class="{ invalid: row.state === 'duplicate' || row.state === 'fixed_conflict' || row.state === 'empty' }"
                    :value="overrides[row.device] ?? row.next"
                    :aria-label="`${row.current} ${t('renumber.next')}`"
                    @change="edit(row, $event)"
                  />
                </td>
                <td>{{ partName(row) }}</td>
                <td>{{ row.sheet_no }} · {{ row.zone }}</td>
                <td>
                  <span v-if="row.state === 'fixed'" class="badge"><Lock :size="9" />{{ t("deviceRef.fixedBadge") }}</span>
                  <span v-else-if="row.state === 'change'">{{ t("renumber.changed") }}</span>
                  <span v-else-if="row.state === 'same'" class="muted">{{ t("renumber.same") }}</span>
                  <span v-else-if="row.state === 'empty'" class="err">{{ t("renumber.missing") }}</span>
                  <span v-else class="err">{{ t("renumber.collision") }}</span>
                </td>
              </tr>
              <tr v-if="!rows.length">
                <td colspan="5" class="muted">{{ t("renumber.empty") }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <div class="caption" :class="{ err: caption.error }">{{ caption.key ? t(caption.key, caption.values) : "" }}</div>
      </div>
      <div class="footer">
        <button class="btn primary" :disabled="running || !caption.canRun || startNumber === null" @click="run">{{ t("renumber.run") }}</button>
        <button class="btn secondary" @click="state.closeRenumber()">{{ t("renumber.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay { position: fixed; inset: 0; background: var(--scrim); display: flex; align-items: center; justify-content: center; z-index: 100; }
.dialog { width: min(680px, 94vw); max-height: 90vh; display: flex; flex-direction: column; overflow: hidden; background: var(--ribbon-bg); border: 1px solid var(--ribbon-line); border-radius: 8px; box-shadow: var(--shadow-panel-lg); }
.titlebar { display: flex; align-items: center; justify-content: space-between; flex: none; padding: 8px 12px; background: var(--palette-head); }
.title { font-size: 12px; font-weight: 600; color: var(--ui-text); }
.close { border: none; background: transparent; color: var(--ui-muted); display: flex; cursor: pointer; padding: 0; }
.body { display: flex; flex-direction: column; gap: 12px; padding: 16px; min-height: 0; }
.frow { display: flex; align-items: center; gap: 16px; font-size: 11px; color: var(--ui-text); }
.flabel { width: 72px; flex: none; color: var(--ui-muted); }
.radio { display: flex; align-items: center; gap: 6px; cursor: pointer; white-space: nowrap; }
.radio.off { color: var(--ui-placeholder); cursor: default; }
.radio input { accent-color: var(--acad-blue); margin: 0; }
.start { width: 80px; background: var(--input-bg); border: 1px solid var(--ribbon-line); border-radius: 4px; padding: 4px 8px; font-size: 12px; color: var(--ui-text); }
.note { font-size: 10px; color: var(--ui-muted); }
.mono { font-family: var(--mono-font); }
.grid { min-height: 80px; max-height: 320px; overflow: auto; background: var(--card-bg); border: 1px solid var(--ribbon-line); }
table { width: 100%; border-collapse: collapse; font-size: 11px; color: var(--ui-text); }
th { position: sticky; top: 0; background: var(--palette-head); text-align: left; font-weight: 600; padding: 4px 8px; white-space: nowrap; }
td { padding: 3px 8px; border-top: 1px solid var(--ribbon-line); }
.cell { width: 100%; border: 1px solid transparent; background: transparent; font-size: 11px; color: var(--ui-text); padding: 1px 0; }
.cell:focus { border-color: var(--acad-blue); outline: none; }
.invalid { border-color: var(--err-fg); }
.ro, .muted { color: var(--ui-muted); }
.err { color: var(--err-fg); }
.badge { display: inline-flex; align-items: center; gap: 3px; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 6px; color: var(--ok-fg); background: var(--ok-bg); }
.caption { min-height: 15px; font-size: 10px; color: var(--ui-muted); }
.caption.err { color: var(--err-fg); }
.footer { flex: none; display: flex; justify-content: flex-end; gap: 8px; padding: 12px 16px; border-top: 1px solid var(--ribbon-line); }
.btn { min-width: 72px; border-radius: 4px; padding: 5px 14px; font-size: 11px; font-weight: 600; cursor: pointer; }
.btn:disabled { opacity: 0.5; cursor: default; }
.btn.primary { background: var(--acad-blue); border: 1px solid var(--acad-blue); color: var(--card-bg); }
.btn.secondary { background: var(--card-bg); border: 1px solid var(--ribbon-line); color: var(--ui-text); }
</style>
