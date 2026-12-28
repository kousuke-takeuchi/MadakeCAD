// 部品を選ぶ画面の「部品」と「マクロ」の切り替えの仕様テスト。画面には表示せず、部品の処理だけを動かす。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createRenderer, h, nextTick, proxyRefs, ssrContextKey, type Component } from "vue";
import { i18n } from "../i18n";
import type { Macro } from "../ipc";
import { useMacrosStore } from "../stores/macros";
import { usePartsStore } from "../stores/parts";
import { useUiStore } from "../stores/ui";
import SymbolPickerDialog from "./SymbolPickerDialog.vue";
import source from "./SymbolPickerDialog.vue?raw";

const { createApp } = createRenderer<object, object>({
  insert: () => {}, remove: () => {}, createElement: () => ({}), createText: () => ({}), createComment: () => ({}),
  setText: () => {}, setElementText: () => {}, parentNode: () => null, nextSibling: () => null, patchProp: () => {},
});

interface PickerState {
  tab: "parts" | "macros";
  query: string;
  macroCaption: string;
  selectTab(next: "parts" | "macros"): void;
}
const macro = { id: "sample", name: "Sample circuit", name_ja: "見本の回路", category: "", variants: [] } as unknown as Macro;

describe("tabs of the part picker", () => {
  let state: PickerState;
  let unmount: () => void;
  const original = i18n.global.locale.value;
  beforeEach(() => {
    i18n.global.locale.value = "ja";
    const pinia = createPinia();
    setActivePinia(pinia);
    vi.spyOn(usePartsStore(), "search").mockResolvedValue(undefined);
    vi.spyOn(useMacrosStore(), "load").mockResolvedValue(undefined);
    const inner = SymbolPickerDialog as unknown as { setup: (p: unknown, ctx: unknown) => object };
    const bare = {
      ...inner,
      setup(p: unknown, ctx: unknown) {
        state = proxyRefs(inner.setup(p, ctx)) as unknown as PickerState;
        return () => null;
      },
    } as unknown as Component;
    const app = createApp({ render: () => h(bare) });
    app.use(pinia).use(i18n);
    app.provide("controller", {});
    app.provide(ssrContextKey, {});
    app.mount({});
    unmount = () => app.unmount();
  });
  afterEach(() => {
    unmount();
    i18n.global.locale.value = original;
    vi.restoreAllMocks();
  });

  async function open() {
    useUiStore().symbolPickerOpen = false;
    await nextTick();
    useUiStore().symbolPickerOpen = true;
    await nextTick();
  }

  // ja: 「部品」で入力した検索語は、「マクロ」に切り替えると消える。保存したマクロが一覧に表示される
  it("clears the search when the tab changes, so the saved macros are listed", async () => {
    const macros = useMacrosStore();
    macros.macros = [macro];
    await open();
    state.query = "SAMPLE-RY-24";
    await nextTick();
    state.selectTab("macros");
    await nextTick();
    expect(state.query).toBe("");
    expect(macros.tiles.map((tile) => tile.macro.id)).toEqual(["sample"]);
  });

  // ja: 選択中のタブをもう一度クリックしても、検索語は消えない
  it("keeps the search when the selected tab is clicked again", async () => {
    await open();
    state.query = "リレー";
    state.selectTab("parts");
    expect(state.query).toBe("リレー");
  });

  // ja: ［部品挿入］は、前にマクロを挿入した後でも、いつも「部品」のタブで開く
  it("always opens on the parts tab, also after a macro was inserted", async () => {
    await open();
    state.selectTab("macros");
    await open();
    expect(state.tab).toBe("parts");
  });

  // ja: 保存したマクロが検索に一致しないときは、「まだありません」ではなく、一致するマクロがないことを表示する
  it("says that nothing matches when macros exist but the search hides them", async () => {
    const macros = useMacrosStore();
    expect(state.macroCaption).toContain("マクロがまだありません");
    macros.macros = [macro];
    macros.query = "zzz";
    expect(state.macroCaption).toBe("一致するマクロがありません。");
  });

  // ja: 極数、段数、配置の文字は、画面の幅が狭くても1行で表示する
  it("keeps the labels of the number of poles, levels and the place button on one line", () => {
    for (const name of ["pins-label", "place-btn"]) {
      expect(source).toMatch(new RegExp(`\\.${name} \\{[^}]*white-space: nowrap;[^}]*\\}`));
    }
  });
});
