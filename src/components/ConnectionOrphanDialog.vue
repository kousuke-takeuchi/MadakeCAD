<script setup lang="ts">
// 「接続がなくなったデータの削除」の確認 (画面35)。検証結果の行から開く。
import { X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useConnectionsStore } from "../stores/connections";
import type { OrphanInfo } from "../ipc";
import { useModal } from "./modalRegistry";

const connections = useConnectionsStore();
const { t } = useI18n();

function dataText(orphan: OrphanInfo): string {
  const { length_m, a_end, b_end, note } = orphan.data;
  const ends = [a_end, b_end].flatMap((e) => (e ? [t(`connections.kinds.${e.kind}`)] : []));
  return [length_m == null ? "" : t("connections.orphan.length", { length: length_m }), ...ends, note ?? ""]
    .filter(Boolean)
    .join(t("connections.orphan.separator"));
}

useModal(() => connections.orphans !== null, () => connections.closeOrphans());
</script>

<template>
  <div v-if="connections.orphans" class="overlay" @click.self="connections.closeOrphans()">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("connections.orphan.title") }}</span>
        <button class="close" :title="t('connections.close')" @click="connections.closeOrphans()"><X :size="14" /></button>
      </div>
      <div class="dbody">
        <p class="question">{{ t("connections.orphan.question", { count: connections.orphans.length }) }}</p>
        <table class="tbl">
          <thead>
            <tr>
              <th>{{ t("connections.from") }}</th>
              <th>{{ t("connections.to") }}</th>
              <th>{{ t("connections.orphan.data") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(o, i) in connections.orphans" :key="i">
              <td class="mono">{{ o.from }}</td>
              <td class="mono">{{ o.to }}</td>
              <td>{{ dataText(o) }}</td>
            </tr>
          </tbody>
        </table>
        <p class="caption">{{ t("connections.orphan.note") }}</p>
      </div>
      <div class="dfoot">
        <button class="btn primary" :disabled="connections.busy" @click="connections.prune()">{{ t("connections.orphan.delete") }}</button>
        <button class="btn" @click="connections.closeOrphans()">{{ t("connections.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.dialog { width: min(480px, 94vw); }
.mono { font-family: var(--mono-font); }
.question { margin: 0; font-size: 11px; }
</style>
