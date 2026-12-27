<script setup lang="ts">
// プロパティの「接続」(画面35)。配線を1本選択したときに表示し、編集はダイアログで行う。
import { ChevronDown } from "lucide-vue-next";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ipc, type ConnectionInfo, type ProposedEnd } from "../ipc";
import { useConnectionsStore } from "../stores/connections";
import { useDocumentStore } from "../stores/document";
import { coreChoices } from "./cableCores";
import CoreSelect from "./CoreSelect.vue";

const props = defineProps<{ sheetId: string; wireId: string }>();
const store = useDocumentStore();
const connections = useConnectionsStore();
const { t } = useI18n();

const found = ref<ConnectionInfo[]>([]);
let request = 0;

watch(
  () => [props.sheetId, props.wireId, store.revision],
  async () => {
    const current = ++request;
    const listing = await ipc.getConnections().catch(() => null);
    if (current !== request) return;
    all.value = listing?.connections ?? [];
    found.value = (listing?.connections ?? []).filter(
      (c) => (c.conductor === "wire" || c.conductor === "core") && c.wires.some(([s, w]) => s === props.sheetId && w === props.wireId),
    );
  },
  { immediate: true },
);

/** 配線が1つの接続だけを含むときの、その接続。 */
const only = computed(() => (found.value.length === 1 ? found.value[0] : null));
const core = computed(() => only.value?.cores[0]?.split("/") ?? null);
const all = ref<ConnectionInfo[]>([]);
/** 芯を選び直せるときの選択肢。 */
const selection = computed(() => coreChoices(store.project, props.sheetId, props.wireId, all.value));
const end = (e: ProposedEnd | null) => t(`connections.kinds.${e?.treatment.kind ?? "none"}`);
</script>

<template>
  <template v-if="found.length">
    <div class="sec"><ChevronDown :size="10" /> {{ t("connections.section") }}</div>
    <template v-if="only">
      <div class="prow">
        <span class="plabel">{{ t("connections.from") }}</span>
        <span class="pvalue mono">{{ only.from }}</span>
      </div>
      <div v-if="!core" class="prow">
        <span class="plabel">{{ t("connections.treatment") }}</span>
        <span class="pvalue">{{ end(only.from_end) }}<span v-if="only.from_end?.source === 'rule'" class="proposed">{{ t("connections.proposed") }}</span></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("connections.to") }}</span>
        <span class="pvalue mono">{{ only.to }}</span>
      </div>
      <div v-if="!core" class="prow">
        <span class="plabel">{{ t("connections.treatment") }}</span>
        <span class="pvalue">{{ end(only.to_end) }}<span v-if="only.to_end?.source === 'rule'" class="proposed">{{ t("connections.proposed") }}</span></span>
      </div>
      <template v-if="core">
        <div class="prow">
          <span class="plabel">{{ t("connections.cable") }}</span>
          <span class="pvalue mono">{{ core[0] }}</span>
        </div>
        <div class="prow">
          <span class="plabel">{{ t("connections.core") }}</span>
          <CoreSelect v-if="selection" :selection="selection" />
          <span v-else class="pvalue mono">{{ core.slice(1).join("/") }}</span>
        </div>
      </template>
    </template>
    <div class="prow">
      <span class="plabel">{{ t("connections.order.row") }}</span>
      <span class="pvalue"><button class="link" data-action="edit-connections" @click="connections.open(sheetId, wireId)">{{ t("connections.edit") }}</button></span>
    </div>
  </template>
</template>

<style scoped>
.sec { display: flex; align-items: center; gap: 4px; padding: 4px 9px; font-size: 10px; font-weight: 600; color: var(--ui-text); background: var(--hover-bg); }
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue { flex: 1; display: flex; align-items: center; gap: 6px; padding: 3px 8px; background: var(--card-bg); color: var(--ui-text); }
.mono { font-family: var(--mono-font); }
.proposed { font-size: 10px; color: var(--ui-placeholder); }
.link { border: none; background: transparent; padding: 0; font-size: 10px; color: var(--acad-blue); cursor: pointer; }
</style>
