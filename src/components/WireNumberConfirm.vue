<script setup lang="ts">
// 確定した線番の変更の確認 (画面33)。
import { X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useModal } from "./modalRegistry";

defineProps<{ from: string; to: string; wires: number; state: "auto" | "manual" | "issued" | null }>();
const emit = defineEmits<{ change: []; cancel: [] }>();
const { t } = useI18n();

useModal(() => true, () => emit("cancel"));
</script>

<template>
  <div class="overlay" @click.self="emit('cancel')">
    <div class="dialog">
      <div class="dhead">
        <span>{{ t("wireNumbers.confirm.title") }}</span>
        <button class="close" :title="t('wireNumbers.close')" @click="emit('cancel')"><X :size="14" /></button>
      </div>
      <div class="dbody">
        <p>{{ t("wireNumbers.confirm.question", { from, to: to || t("wireNumbers.none") }) }}</p>
        <p v-if="state === null" class="caption">{{ t("wireNumbers.confirm.detailClear", { count: wires }) }}</p>
        <p v-else-if="state === 'issued'" class="caption">{{ t("wireNumbers.confirm.detail", { count: wires }) }}</p>
        <p v-else class="caption">
          {{ t("wireNumbers.confirm.detailState", { count: wires, state: t(`wireNumbers.state.${state}`) }) }}
        </p>
      </div>
      <div class="dfoot">
        <button class="btn primary" @click="emit('change')">{{ t("wireNumbers.confirm.change") }}</button>
        <button class="btn" @click="emit('cancel')">{{ t("wireNumbers.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./wireNumberDialog.css"></style>
<style scoped>
.dialog { width: min(360px, 94vw); }
p { margin: 0; font-size: 12px; color: var(--ui-text); }
p.caption { font-size: 10px; line-height: 15px; color: var(--ui-muted); }
</style>
