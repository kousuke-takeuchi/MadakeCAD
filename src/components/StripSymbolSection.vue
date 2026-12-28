<script setup lang="ts">
// 端子台のシンボルのプロパティ「端子台」(画面40)。描く端子と、同じ端子台を描くほかのシンボル。
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown } from "lucide-vue-next";
import { polesToString, stripSymbols, type StripSymbol } from "../canvas/stripSplit";
import { useReveal } from "../composables/reveal";
import type { SymbolInstance } from "../ipc";
import { useDocumentStore } from "../stores/document";

const props = defineProps<{ symbol: SymbolInstance }>();

const { t } = useI18n();
const doc = useDocumentStore();
const reveal = useReveal();

const all = computed(() => stripSymbols(doc.project, props.symbol.device, doc.resolveInstance));
const own = computed(() => all.value.find((s) => s.entityId === props.symbol.id));
const others = computed(() => all.value.filter((s) => s.entityId !== props.symbol.id));
const total = computed(() => new Set(all.value.flatMap((s) => s.poles)).size);

const drawn = computed(() => {
  if (!own.value) return "";
  const poles = polesToString(own.value.poles);
  return others.value.length
    ? t("terminals.strip.part", { poles, total: total.value })
    : t("terminals.strip.all", { poles });
});

function show(s: StripSymbol) {
  reveal({ sheetId: s.sheetId, entityIds: [s.entityId] });
}
</script>

<template>
  <template v-if="own">
    <div class="sec"><ChevronDown :size="10" /> {{ t("terminals.strip.section") }}</div>
    <div class="prow">
      <span class="plabel">{{ t("terminals.strip.drawn") }}</span>
      <span class="pvalue" :class="{ muted: !others.length }">{{ drawn }}</span>
    </div>
    <template v-if="others.length">
      <div class="prow">
        <span class="plabel">{{ t("terminals.strip.others") }}</span>
        <span class="pvalue stacked">
          <button v-for="s in others" :key="s.entityId" class="xref-link" :title="s.sheetName" @click="show(s)">
            {{ polesToString(s.poles) }} /{{ s.sheetNo }}.{{ s.zone }}
          </button>
        </span>
      </div>
      <div class="phint">{{ t("terminals.strip.deleteHint", { terminals: polesToString(own.poles) }) }}</div>
    </template>
  </template>
</template>

<style scoped>
/* PropertiesPanel.vueのプロパティ行と同じ見た目 */
.sec {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 9px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
  background: var(--hover-bg);
}
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  background: var(--card-bg);
  color: var(--ui-text);
}
.pvalue.muted { color: var(--ui-muted); }
.pvalue.stacked { flex-direction: column; align-items: flex-start; gap: 1px; }
.xref-link {
  border: 0;
  background: none;
  padding: 0;
  font: 600 10px var(--mono-font);
  color: var(--acad-blue);
  cursor: pointer;
}
.xref-link:hover { text-decoration: underline; }
.phint { font-size: 10px; line-height: 1.45; padding: 5px 9px; color: var(--ui-muted); }
</style>
