// 画面には属性の内部の名前ではなく、プロパティと同じ表示名を出す。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createRenderer, createSSRApp, proxyRefs, h, ssrContextKey, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import type { Project, Sheet, SimOpResult, SymbolDef } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import MacroSaveDialog from "./MacroSaveDialog.vue";
import SimulationPanel from "./SimulationPanel.vue";

const { createApp } = createRenderer<object, object>({
  insert: () => {}, remove: () => {}, createElement: () => ({}), createText: () => ({}), createComment: () => ({}),
  setText: () => {}, setElementText: () => {}, parentNode: () => null, nextSibling: () => null, patchProp: () => {},
});

let pinia: Pinia;
let unmounts: (() => void)[];
const original = i18n.global.locale.value;

function mount<S>(component: Component) {
  let state!: S;
  const inner = component as { setup: (p: unknown, ctx: unknown) => object };
  const bare = {
    ...inner,
    setup(p: unknown, ctx: unknown) {
      state = proxyRefs(inner.setup(p, ctx)) as S;
      return () => null;
    },
  } as Component;
  const app = createApp({ render: () => h(bare) });
  app.use(pinia).use(i18n);
  app.provide("controller", {});
  app.provide(ssrContextKey, {});
  app.mount({});
  unmounts.push(() => app.unmount());
  return state;
}

beforeEach(() => {
  i18n.global.locale.value = "ja";
  pinia = createPinia();
  setActivePinia(pinia);
  unmounts = [];
  const doc = useDocumentStore();
  doc.symbols = [{ id: "relay_coil", category: "relay", pins: [] } as unknown as SymbolDef];
  doc.project = {
    sheets: [{ id: "s1", entities: { k1: { kind: "symbol", id: "k1", symbol_id: "relay_coil", reference: "K1", attrs: {} } } } as unknown as Sheet],
  } as unknown as Project;
  doc.activeSheetId = "s1";
});
afterEach(() => {
  unmounts.forEach((f) => f());
  i18n.global.locale.value = original;
});

describe("names of attributes on screen", () => {
  // ja: 回路マクロの保存では、欄の名前をプロパティと同じ表示名で出し、表示名のない属性はそのまま出す
  it("names the fields of a macro the way the properties panel does", () => {
    const state = mount<{ fieldLabel(field: string, symbolId: string): string }>(MacroSaveDialog);
    const names = ["value", "attrs.function_label", "attrs.coil_system", "attrs.current_a", "attrs.mates_with", "attrs.device_block", "attrs.my_note"]
      .map((field) => state.fieldLabel(field, "relay_coil"));
    expect(names).toEqual(["型番/値", "機能ラベル", "コイルの種類", "コイル電流", "嵌合相手", "実機ブロック表示", "my_note"]);
  });

  // ja: 計算ケースの条件は、属性の内部の名前ではなく表示名で示す
  it("shows a changed value of a study case with the display name of the attribute", () => {
    const state = mount<{ chipLabel(c: object): string }>(SimulationPanel);
    const chip = (label: string) => state.chipLabel({ key: label, label, kind: "set", missing: false });
    expect(chip("K1.current_a=40")).toBe("K1.コイル電流=40");
    expect(chip("K1.pin_rating_a=5")).toBe("K1.ピン定格=5");
  });

  // ja: 計算ケースの値の欄は表示名で示し、条件の入力欄で使う属性の名前はツールチップで示す
  it("shows the attribute name to type into the condition field as the tooltip of a value", async () => {
    useDocumentStore().selection = new Set(["k1"]);
    useSimulationStore().$patch({
      panelOpen: true,
      result: { voltage: 24, nets: [], components: [], warnings: [], findings: [], unevaluated: [], auto_operated: [] } as unknown as SimOpResult,
    });
    const app = createSSRApp({ render: () => h(SimulationPanel) }).use(pinia).use(i18n);
    app.provide("controller", {});
    expect(await renderToString(app)).toMatch(/title="pin_rating_a"[^>]*>ピン定格</);
  });
});
