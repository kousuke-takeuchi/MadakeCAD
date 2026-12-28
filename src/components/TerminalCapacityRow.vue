<script setup lang="ts">
// プロパティの「端子の容量」の行 (画面38)。値は図面の部品の属性、登録の有無は部品DBから読む。
import { computed, onScopeDispose, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { Entity } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { usePartsStore } from "../stores/parts";
import { useTerminalCapacityStore } from "../stores/terminalCapacity";
import { capacityText } from "./capacityText";
import { MAX_SQ_ATTR, MAX_WIRES_ATTR } from "./terminalCapacity";

const props = defineProps<{ entity: Extract<Entity, { kind: "symbol" }> }>();
const capacity = useTerminalCapacityStore();
const parts = usePartsStore();
const { t } = useI18n();
const store = useDocumentStore();

/** 図面の部品の値が部品DBと同じか。違うときは「部品DB」と表示しない (検証は図面の値を使う)。 */
const fromDb = computed(() => {
  const same = (attr: string | undefined, db: string | undefined) => (attr ? Number(attr) : null) === (db ? Number(db) : null);
  const attrs = props.entity.attrs ?? {};
  return same(attrs[MAX_WIRES_ATTR], capacity.row?.wires) && same(attrs[MAX_SQ_ATTR], capacity.row?.sq);
});

/** 接地や電源の印は部品ではない (値はネット名) ので、行を表示しない。 */
const netMark = computed(() => {
  const def = store.resolveSymbol(props.entity.symbol_id);
  return !!(def?.net || def?.net_from_value);
});

const load = () => void capacity.loadRow(props.entity.value.trim());
watch([() => props.entity.value, () => parts.changes], load, { immediate: true });
if (typeof window !== "undefined") {
  window.addEventListener("focus", load);
  onScopeDispose(() => window.removeEventListener("focus", load));
}
</script>

<template>
  <template v-if="netMark" />
  <p v-else-if="!entity.value.trim()" class="phint">{{ t("terminalCapacity.noPartNo") }}</p>
  <template v-else-if="capacity.row && capacity.row.partNo === entity.value.trim()">
    <div class="prow">
      <span class="plabel">{{ t("terminalCapacity.rowLabel") }}</span>
      <span class="pvalue wrap">
        <span v-if="!capacity.row.registered" class="muted">{{ t("terminalCapacity.unregistered") }}</span>
        <template v-else>
          <template v-if="capacityText(entity, t)">
            <span class="mono">{{ capacityText(entity, t) }}</span>
            <span v-if="fromDb" class="badge">{{ t("terminalCapacity.fromDb") }}</span>
          </template>
          <span v-else class="badge warn">{{ t("terminalCapacity.unset") }}</span>
          <button class="link" @click="capacity.openFor(capacity.row.partNo)">{{ t("terminalCapacity.configure") }}</button>
        </template>
      </span>
    </div>
    <p v-if="capacity.row.registered && !capacityText(entity, t)" class="phint">{{ t("terminalCapacity.unsetHint") }}</p>
  </template>
</template>

<style scoped src="./deviceRows.css"></style>
<style scoped>
.wrap { flex-wrap: wrap; }
.muted { color: var(--ui-muted); }
.badge { flex: none; padding: 1px 6px; border-radius: 999px; font-size: 10px; font-weight: 600; color: var(--info-fg); background: var(--info-bg); }
.badge.warn { color: var(--warn-fg); background: var(--warn-bg); }
.link { margin-left: auto; flex: none; height: 18px; padding: 0 4px; border: none; background: transparent; color: var(--acad-blue); font-size: 10px; font-weight: 600; cursor: pointer; }
</style>
