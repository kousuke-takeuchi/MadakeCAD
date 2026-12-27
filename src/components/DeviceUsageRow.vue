<script setup lang="ts">
// プロパティの使用箇所 (画面32)。同じデバイスのシンボルの位置で、クリックするとそこへ移る。
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useReveal } from "../composables/reveal";
import { useDocumentStore } from "../stores/document";
import { usageSites } from "./deviceReference";

const props = defineProps<{ deviceId?: string | null }>();
const { t } = useI18n();
const store = useDocumentStore();
const reveal = useReveal();
const sites = computed(() => (store.project && props.deviceId ? usageSites(store.project, props.deviceId) : []));
</script>

<template>
  <div v-if="sites.length > 1" class="prow">
    <span class="plabel">{{ t("deviceRef.usage") }}</span>
    <span class="pvalue">
      <button v-for="s in sites" :key="s.entity_id" class="xref-link" @click="reveal({ sheetId: s.sheet_id, entityIds: [s.entity_id] })">
        {{ s.address }}
      </button>
    </span>
  </div>
</template>

<style scoped>
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 1px 8px; padding: 3px 8px; background: var(--card-bg); }
.xref-link { border: 0; background: none; padding: 0; font: 600 10px var(--mono-font); color: var(--acad-blue); cursor: pointer; white-space: nowrap; }
.xref-link:hover { text-decoration: underline; }
</style>
