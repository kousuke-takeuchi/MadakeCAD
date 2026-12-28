// 画面01と02の、現在の電線種別、「文字 1 個」のプロパティ、作図領域の入力欄の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { createSSRApp, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import CanvasTextEntry from "./CanvasTextEntry.vue";
import entrySource from "./CanvasTextEntry.vue?raw";
import TextProperties from "./TextProperties.vue";
import pickerSource from "./WireTypePicker.vue?raw";

async function render(component: Component, props: Record<string, unknown> = {}) {
  const app = createSSRApp(component, props).use(createPinia()).use(i18n);
  app.provide("controller", { vp: { toScreen: (p: { x: number; y: number }) => p } });
  return renderToString(app);
}

describe("placement screens", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 文字を1個選ぶと、文字、文字高、色、回転の順に欄を表示し、色の既定は「標準」と表示する
  it("shows the rows of a single text in the designed order", async () => {
    const entity = { kind: "text", id: "t", at: { x: 0, y: 0 }, text: "運転準備回路", height: 3.5, rotation: 0 };
    const html = await render(TextProperties, { sheetId: "s", entity });
    const labels = [...html.matchAll(/class="plabel"[^>]*>([^<]*)</g)].map((m) => m[1]);
    expect(labels.slice(0, 4)).toEqual(["文字", "文字高", "色", "回転"]);
    expect(html).toContain("標準");
    expect(html).toContain("mm");
  });

  // ja: 電線種別のメニューは、最近使った電線、線色、線径、配線から取得の順に並ぶ
  it("orders the wire type menu as designed", () => {
    const at = ["recent", "color", "sq", "pick"].map((k) => pickerSource.indexOf(`placeTools.wireType.${k}`));
    expect([...at].sort((a, b) => a - b)).toEqual(at);
    expect(at[0]).toBeGreaterThan(0);
  });

  // ja: 作図領域の入力欄は、日本語入力の変換中の Enter と Esc では確定も取り消しもしない
  it("leaves Enter and Escape to the input method while composing", () => {
    const handler = entrySource.slice(entrySource.indexOf("function onKeyDown"), entrySource.indexOf("function onBlur"));
    expect(handler.indexOf("isComposingKey(ev)")).toBeGreaterThan(0);
    expect(handler.indexOf("isComposingKey(ev)")).toBeLessThan(handler.indexOf("entry.confirm"));
  });

  // ja: 入力欄は、入力を始めるまで表示しない
  it("draws no input until an entry starts", async () => {
    expect(await render(CanvasTextEntry)).not.toContain("<input");
  });
});
