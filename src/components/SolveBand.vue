<script setup lang="ts">
// 計算状態の帯 (design/opendesign/app.css の .solve)。下部ドックパネルの見出しの直下に1行で出す。
import { CircleCheck, CircleDashed, CircleX } from "lucide-vue-next";
import type { SolveBandKind } from "./solveBand";

defineProps<{ kind: SolveBandKind; title: string; text?: string }>();
const icons = { ok: CircleCheck, err: CircleX, off: CircleDashed };
</script>

<template>
  <div class="solve" :class="kind" role="status">
    <component :is="icons[kind]" :size="13" class="solve-icon" />
    <b class="solve-title">{{ title }}</b>
    <span v-if="text" class="solve-text">{{ text }}</span>
    <span class="grow" />
    <slot />
  </div>
</template>

<style scoped>
.solve {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  font-size: 11px;
  color: var(--ui-text);
  border-bottom: 1px solid var(--ribbon-line);
}
.solve.ok { background: var(--ok-bg); }
.solve.err { background: var(--err-bg); }
.solve.off { background: var(--off-bg); }
.solve-icon { flex: none; }
.ok .solve-icon { color: var(--ok-fg); }
.err .solve-icon { color: var(--err-fg); }
.off .solve-icon { color: var(--off-fg); }
.solve-title { flex: none; }
.solve-text { min-width: 0; }
.ok .solve-text, .off .solve-text { color: var(--ui-muted); }
.grow { flex: 1; }
.solve :deep(button) {
  flex: none;
  border: none;
  background: transparent;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  padding: 0 4px;
  cursor: pointer;
}
</style>
