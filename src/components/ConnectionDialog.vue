<script setup lang="ts">
// 「接続順の編集」ダイアログ (画面35)。ネットの端子の順を指定し、接続ごとに長さと両端の端末処理を記録する。
// 適用は1回の操作 (元に戻す1回で全体が戻る)。
import { ArrowDown, ArrowUp, CircleAlert, Info, TriangleAlert, X } from "lucide-vue-next";
import { computed, nextTick, ref } from "vue";
import { useI18n } from "vue-i18n";
import { positive, useConnectionsStore } from "../stores/connections";
import { useDocumentStore } from "../stores/document";
import type { ConnectionInfo, NetOrderTerminal, OrderProblem } from "../ipc";
import { conductorText, END_KINDS } from "./connectionText";
import { useModal } from "./modalRegistry";

const connections = useConnectionsStore();
const document = useDocumentStore();
const { t, locale } = useI18n();

const current = computed(() => connections.drafts[connections.selected]);
/** 接続がない配線の線番。 */
const ownNumber = computed(() => {
  const { sheetId, wireId } = connections.target ?? {};
  const wire = document.project?.sheets.find((s) => s.id === sheetId)?.entities[wireId ?? ""];
  const number = wire?.kind === "wire" ? wire.net?.trim() : "";
  return number ? t("connections.wireNumber", { numbers: number }) : "";
});
const netText = computed(() => {
  const first = connections.view;
  if (!first) return ownNumber.value;
  const numbers = first.numbers.length ? t("connections.wireNumber", { numbers: first.numbers.join(", ") }) : "";
  return first.net_name && numbers ? `${first.net_name} (${numbers})` : first.net_name || numbers || t("connections.noLength");
});
const terminals = computed(() => connections.view?.terminals ?? []);
/** 順を変更できるのは、端子が3個以上のネット。 */
const movable = computed(() => terminals.value.length > 2);
const partName = (terminal: NetOrderTerminal) => (locale.value === "ja" ? terminal.part_ja || terminal.part : terminal.part);
const listText = (problem: OrderProblem) => problem.terminals.join(t("connections.order.separator"));
const stale = computed(() => {
  const view = connections.view;
  if (!view?.stale || connections.asked || connections.reset) return "";
  const { kind, terminals: list } = view.stale;
  const key = kind === "added" || kind === "changed" ? kind : kind === "removed" ? (list.length ? kind : "deleted") : "other";
  const reason = t(`connections.order.stale.${key}`, { list: listText(view.stale) });
  return view.confirmable ? reason + t("connections.order.confirm") : reason;
});
const refused = computed(() => {
  const problem = connections.asked ? connections.view?.error : null;
  if (!problem) return "";
  const key = ["capacity", "core", "stacked", "length", "mixed"].includes(problem.kind) ? problem.kind : "other";
  return t(`connections.order.error.${key}`, { list: listText(problem) });
});
/** 順を変えたことで接続が変わるときの知らせ。 */
const changes = computed(() => {
  const view = connections.view;
  if (!view || !(connections.asked || connections.reset) || view.error || !view.changed) return "";
  const before = new Set((connections.base?.connections ?? []).map((c) => JSON.stringify(c.key)));
  const added = view.connections.filter((c) => !before.has(JSON.stringify(c.key)));
  const out = [t("connections.order.changed", { count: view.changed })];
  if (added.every((c) => c.length_m == null)) out.push(t("connections.order.noLength"));
  if (view.lost) out.push(t("connections.order.lost", { count: view.lost }));
  return out.join(locale.value === "ja" || locale.value === "zh" ? "" : " ");
});
/** 接続の行か、使っていない指定がある (接続がなくなったネットでも、指定を解除できる)。 */
const editable = computed(() => connections.rows.length > 0 || connections.view?.stored === true);
const list = ref<HTMLElement | null>(null);
/** ボタンで移動する。続けてキーボードで操作できるように、移動した行のボタンにフォーカスを残す。 */
async function moveRow(from: number, to: number) {
  void connections.move(from, to);
  await nextTick();
  const buttons = [...(list.value?.children[to]?.querySelectorAll("button") ?? [])];
  if (to > from) buttons.reverse();
  buttons.find((b) => !b.disabled)?.focus();
}
const dragged = ref<number | null>(null);
function drag(event: DragEvent, from: number) {
  dragged.value = from;
  event.dataTransfer?.setData("application/x-madake-terminal", String(from));
}
function drop(to: number) {
  if (dragged.value !== null) void connections.move(dragged.value, to);
  dragged.value = null;
}
const conductor = (row: ConnectionInfo) => conductorText(row, t);
const bad = (text: string) => positive(text) === undefined;

useModal(() => connections.target !== null, () => connections.close());
</script>

<template>
  <div v-if="connections.target" class="overlay" @click.self="connections.close()">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("connections.title") }}</span>
        <button class="close" :title="t('connections.close')" @click="connections.close()"><X :size="14" /></button>
      </div>
      <div class="dbody">
        <div v-if="netText || editable" class="frow">
          <span>{{ t("connections.net") }} <b>{{ netText }}</b></span>
          <template v-if="editable">
            <span class="state">{{ t("connections.order.label") }} <b>{{ t(`connections.order.${connections.custom ? "custom" : "drawing"}`) }}</b></span>
            <span class="grow"></span>
            <button class="btn small" :disabled="!connections.canReset" @click="connections.resetOrder()">{{ t("connections.order.reset") }}</button>
          </template>
        </div>
        <template v-if="editable">
          <!-- 順を変更できるときは、知らせの場所を空けておく (知らせが出ても表の行がずれないように) -->
          <div v-if="movable || stale || refused || changes" class="notice" :class="{ reserved: movable }">
            <div v-if="stale" class="msgbox warn" role="status"><TriangleAlert :size="12" /><span>{{ stale }}</span></div>
            <div v-if="refused" class="msgbox err" role="alert"><CircleAlert :size="12" /><span>{{ refused }}</span></div>
            <div v-if="changes" class="msgbox info" role="status"><Info :size="12" /><span>{{ changes }}</span></div>
          </div>
          <table v-if="terminals.length" class="tbl terminals">
            <thead>
              <tr>
                <th v-for="column in ['order', 'terminal', 'part', 'place', 'move']" :key="column">{{ t(`connections.order.columns.${column}`) }}</th>
              </tr>
            </thead>
            <tbody ref="list">
              <tr
                v-for="(terminal, i) in terminals"
                :key="JSON.stringify(terminal.end)"
                class="row"
                :class="{ sel: i === connections.terminal }"
                :draggable="movable"
                @click="connections.terminal = i"
                @dragstart="drag($event, i)"
                @dragend="dragged = null"
                @dragover.prevent
                @drop.prevent="drop(i)"
              >
                <td>{{ i + 1 }}</td>
                <td class="mono">{{ terminal.text }}</td>
                <td>{{ partName(terminal) }} <span v-if="terminal.added && !connections.asked" class="badge info">{{ t("connections.order.added") }}</span></td>
                <td>{{ terminal.sheet }} · {{ terminal.zone }}</td>
                <td>
                  <span class="moves">
                    <button class="ibtn" :title="t('connections.order.up')" :aria-label="t('connections.order.up')" :disabled="!movable || i === 0" @click.stop="moveRow(i, i - 1)"><ArrowUp :size="11" /></button>
                    <button class="ibtn" :title="t('connections.order.down')" :aria-label="t('connections.order.down')" :disabled="!movable || i === terminals.length - 1" @click.stop="moveRow(i, i + 1)"><ArrowDown :size="11" /></button>
                  </span>
                </td>
              </tr>
            </tbody>
          </table>
          <table v-if="connections.rows.length" class="tbl">
            <thead>
              <tr>
                <th>{{ t("connections.from") }}</th>
                <th>{{ t("connections.to") }}</th>
                <th>{{ t("connections.conductor") }}</th>
                <th>{{ t("connections.fromEnd") }}</th>
                <th>{{ t("connections.toEnd") }}</th>
                <th>{{ t("connections.length") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="(row, i) in connections.rows"
                :key="i"
                class="row"
                :class="{ sel: i === connections.selected }"
                tabindex="0"
                @click="connections.selected = i"
                @keydown.enter="connections.selected = i"
                @keydown.space.prevent="connections.selected = i"
              >
                <td class="mono">{{ row.from }}</td>
                <td class="mono">{{ row.to }}</td>
                <td>{{ conductor(row) }}</td>
                <td>{{ t(`connections.kinds.${connections.drafts[i].from.kind}`) }}</td>
                <td>{{ t(`connections.kinds.${connections.drafts[i].to.kind}`) }}</td>
                <td>{{ connections.drafts[i].length || t("connections.noLength") }}</td>
              </tr>
            </tbody>
          </table>
          <template v-if="current">
            <div class="frow">
              <label class="flabel" for="conn-length">{{ t("connections.lengthField") }}</label>
              <input id="conn-length" v-model="current.length" class="field num mono" inputmode="decimal" />
              <span class="unit">m</span>
            </div>
            <p v-if="bad(current.length)" class="error">{{ t("connections.invalid") }}</p>
            <div class="ends">
              <div v-for="side in (['from', 'to'] as const)" :key="side" class="end">
                <div class="frow">
                  <label class="flabel" :for="`conn-${side}-kind`">{{ t(`connections.${side}EndField`) }}</label>
                  <select v-model="current[side].kind" class="field" :id="`conn-${side}-kind`">
                    <option v-for="k in END_KINDS" :key="k" :value="k">{{ t(`connections.kinds.${k}`) }}</option>
                  </select>
                </div>
                <div class="frow">
                  <label class="flabel" :for="`conn-${side}-part`">{{ t("connections.partNo") }}</label>
                  <input v-model="current[side].part_no" class="field mono" :id="`conn-${side}-part`" />
                </div>
                <div class="frow">
                  <label class="flabel" :for="`conn-${side}-strip`">{{ t("connections.strip") }}</label>
                  <input v-model="current[side].strip_mm" class="field num mono" inputmode="decimal" :id="`conn-${side}-strip`" />
                  <span class="unit">mm</span>
                </div>
                <p v-if="bad(current[side].strip_mm)" class="error">{{ t("connections.invalid") }}</p>
              </div>
            </div>
            <p class="caption">{{ t("connections.ruleNote") }}</p>
            <p v-if="terminals.length === 2" class="caption">{{ t("connections.order.twoTerminals") }}</p>
          </template>
        </template>
        <template v-if="!connections.rows.length">
          <p>{{ t("connections.empty") }}</p>
          <p class="caption">{{ t("connections.emptyHint") }}</p>
        </template>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!connections.canApply" @click="connections.apply()">
          {{ t("connections.apply") }}
        </button>
        <button class="btn" @click="connections.close()">{{ t("connections.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.dialog { width: min(800px, 96vw); }
.row { cursor: pointer; }
.row.sel { background: var(--sel-blue); }
.mono { font-family: var(--mono-font); }
.ends { display: flex; gap: 20px; }
.end { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 7px; }
.ends .flabel { width: 104px; }
.field.num { flex: none; width: 90px; }
.frow { align-items: center; }
.unit { color: var(--ui-muted); }
.state { margin-left: 20px; }
.grow { flex: 1; }
.moves { display: flex; gap: 4px; }
/* 知らせは同時に1つだけ出る。2行分の高さを確保する */
.notice { flex: none; }
.notice.reserved { min-height: 44px; }
.msgbox { display: flex; gap: 8px; align-items: flex-start; }
.msgbox svg { flex: none; margin-top: 1px; }
.btn.small { min-width: 0; padding: 3px 10px; font-size: 10px; }
.moves .ibtn { display: flex; padding: 2px; border: 1px solid var(--ribbon-line); border-radius: 4px; background: var(--card-bg); color: var(--ui-text); cursor: pointer; }
.moves .ibtn:disabled { opacity: 0.4; cursor: default; }
.badge { margin-left: 4px; }
</style>
