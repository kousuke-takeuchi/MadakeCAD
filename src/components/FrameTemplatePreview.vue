<script setup lang="ts">
// 図枠テンプレートのライブプレビュー (図枠選択ダイアログの中央)。
// 図面キャンバスと同じレンダラ (renderSheet) で、いま開いているシートの用紙へ
// 選んだ図枠を当てて描く。図枠そのものが主題なので回路・グリッドは隠す。
// 値が空になる表題欄の欄には、そこへ何が入るかを`{バインド}`の青字で重ねる。
import { onMounted, ref, watch } from "vue";
import { drawingLang } from "../canvas/drawingLang";
import { drawFramePreview } from "../canvas/framePreview";
import { withSystemFont } from "../canvas/strokeFont";
import type { BindContext, FrameTemplate } from "../canvas/frameTemplate";
import type { Sheet } from "../ipc";

const props = withDefaults(
  defineProps<{
    template: FrameTemplate;
    /** どのシートへ当てるか (用紙サイズ・向き・表題欄・改訂欄の実物)。 */
    sheet: Sheet;
    /** 表題欄バインドの文脈 (プロジェクト名・シート番号)。 */
    bind: BindContext;
    width?: number;
    height?: number;
  }>(),
  { width: 560, height: 340 },
);

const canvasRef = ref<HTMLCanvasElement | null>(null);

// プレビューはプロジェクトの書体 (ストロークフォント) を使わずシステムの書体で描く (spec)
function draw() {
  withSystemFont(drawPreview);
}

function drawPreview() {
  const ctx = canvasRef.value?.getContext("2d");
  if (!ctx) return;
  const mono =
    getComputedStyle(document.documentElement).getPropertyValue("--mono-font").trim() || "monospace";
  drawFramePreview(ctx, props, mono);
}

onMounted(draw);
watch(
  () => [props.template, props.sheet, props.bind, props.width, props.height, drawingLang.value],
  draw,
  { flush: "post", deep: true },
);
</script>

<template>
  <canvas ref="canvasRef" :width="width" :height="height" />
</template>

<style scoped>
/* 置き場所の列が描画幅より狭いときは、縦横比を保って縮めて表示する */
canvas {
  max-width: 100%;
  height: auto;
}
</style>
