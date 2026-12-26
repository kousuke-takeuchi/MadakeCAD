<script setup lang="ts">
// プロパティの「3Dモデル」の行 (画面29)。値は部品DBから読む。「適用」の対象ではない。
import { TriangleAlert } from "lucide-vue-next";
import { watch } from "vue";
import { useI18n } from "vue-i18n";
import { usePartModelStore } from "../stores/partModel";
import { modelFileName } from "./partModel";

const props = defineProps<{ partNo: string }>();
const model = usePartModelStore();
const { t } = useI18n();

watch(() => props.partNo, (partNo) => void model.loadRow(partNo), { immediate: true });
</script>

<template>
  <div v-if="model.row && model.row.partNo === partNo" class="prow">
    <span class="plabel">{{ t("partModel.rowLabel") }}</span>
    <span class="pvalue">
      <span v-if="!model.row.registered" class="muted">{{ t("partModel.unregistered") }}</span>
      <template v-else>
        <span
          v-if="model.row.path"
          class="file"
          :title="model.row.missing ? `${t('partModel.notFound')}\n${model.row.path}` : model.row.path"
        >
          <TriangleAlert v-if="model.row.missing" :size="12" class="warn" />
          <span class="name">{{ modelFileName(model.row.path) }}</span>
        </span>
        <span v-else class="muted">{{ t("partModel.unset") }}</span>
        <button class="link" @click="model.openFor(partNo)">{{ t("partModel.configure") }}</button>
      </template>
    </span>
  </div>
</template>

<style scoped>
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  background: var(--card-bg);
  color: var(--ui-text);
}
.muted { color: var(--ui-muted); }
.file { display: flex; align-items: center; gap: 4px; min-width: 0; }
.name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--mono-font); }
.warn { flex: none; color: var(--warn-fg); }
.link {
  margin-left: auto;
  flex: none;
  height: 18px;
  padding: 0 4px;
  border: none;
  background: transparent;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
</style>
