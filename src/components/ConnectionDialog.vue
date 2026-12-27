<script setup lang="ts">
// 「接続の編集」ダイアログ (画面35)。ネットの接続ごとに、長さと両端の端末処理を記録する。
// 適用は1回の操作 (元に戻す1回で全体が戻る)。
import { X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { positive, useConnectionsStore } from "../stores/connections";
import { useDocumentStore } from "../stores/document";
import type { ConnectionInfo } from "../ipc";
import { conductorText, END_KINDS } from "./connectionText";
import { useModal } from "./modalRegistry";

const connections = useConnectionsStore();
const document = useDocumentStore();
const { t } = useI18n();

const current = computed(() => connections.drafts[connections.selected]);
/** 接続がない配線の線番。 */
const ownNumber = computed(() => {
  const { sheetId, wireId } = connections.target ?? {};
  const wire = document.project?.sheets.find((s) => s.id === sheetId)?.entities[wireId ?? ""];
  const number = wire?.kind === "wire" ? wire.net?.trim() : "";
  return number ? t("connections.wireNumber", { numbers: number }) : "";
});
const netText = computed(() => {
  const first = connections.rows[0];
  if (!first) return ownNumber.value;
  const numbers = first.numbers.length ? t("connections.wireNumber", { numbers: first.numbers.join(", ") }) : "";
  return first.net_name && numbers ? `${first.net_name} (${numbers})` : first.net_name || numbers || t("connections.noLength");
});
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
        <div v-if="netText || connections.rows.length" class="frow">
          <span>{{ t("connections.net") }} <b>{{ netText }}</b></span>
        </div>
        <template v-if="connections.rows.length">
          <table class="tbl">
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
          </template>
        </template>
        <template v-else>
          <p>{{ t("connections.empty") }}</p>
          <p class="caption">{{ t("connections.emptyHint") }}</p>
        </template>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="!connections.rows.length || connections.invalid || connections.busy" @click="connections.apply()">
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
</style>
