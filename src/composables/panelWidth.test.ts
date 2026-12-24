// 左パネルの幅と折りたたみの仕様。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type EffectScope, effectScope, nextTick } from "vue";

import { useUiStore } from "../stores/ui";
import { clampPanelWidth, loadPanelState, savePanelState, usePanelWidth } from "./panelWidth";

function memory(initial: Record<string, string> = {}) {
  const data = { ...initial };
  return {
    getItem: (k: string) => data[k] ?? null,
    setItem: (k: string, v: string) => {
      data[k] = v;
    },
  };
}

describe("left panel width", () => {
  // ja: 幅は200pxより狭くできない。
  it("does not get narrower than 200px", () => {
    expect(clampPanelWidth(50)).toBe(200);
  });

  // ja: 幅は480pxより広くできない。
  it("does not get wider than 480px", () => {
    expect(clampPanelWidth(900)).toBe(480);
  });

  // ja: 数でない幅は既定の260pxになる。
  it("uses 260px for a width that is not a number", () => {
    expect(clampPanelWidth(Number.NaN)).toBe(260);
  });

  // ja: 初回起動では幅260pxで開いた状態になる。
  it("starts open at 260px when nothing is saved", () => {
    expect(loadPanelState("k", memory())).toEqual({ width: 260, collapsed: false });
  });

  // ja: 保存した幅と折りたたみは次の起動で戻る。
  it("restores the saved width and collapsed state", () => {
    const storage = memory();
    savePanelState("k", { width: 320, collapsed: true }, storage);
    expect(loadPanelState("k", storage)).toEqual({ width: 320, collapsed: true });
  });

  // ja: 保存内容が壊れているときは既定の状態になる。
  it("falls back to the default when the saved value is broken", () => {
    expect(loadPanelState("k", memory({ k: "{oops" }))).toEqual({ width: 260, collapsed: false });
  });

  // ja: 範囲外の保存値は範囲内に直して使う。
  it("clamps a saved width that is out of range", () => {
    expect(loadPanelState("k", memory({ k: '{"width":5000}' })).width).toBe(480);
  });
});

describe("opening a collapsed left panel", () => {
  let scope: EffectScope;
  let storage: ReturnType<typeof memory>;

  beforeEach(() => {
    setActivePinia(createPinia());
    storage = memory({ k: '{"width":300,"collapsed":true}' });
    vi.stubGlobal("localStorage", storage);
    scope = effectScope();
  });
  afterEach(() => {
    scope.stop();
    vi.unstubAllGlobals();
  });

  const openPanel = () => scope.run(() => usePanelWidth("k", () => useUiStore().leftPanelRevealRequest))!;

  // ja: 折りたたんだ左パネルは、表示中のタブをもう一度求めても開く。
  it("opens when the user asks for the tab that is already selected", async () => {
    const ui = useUiStore();
    ui.syncSheetKind("panel");
    const panel = openPanel();
    ui.setLeftPanelTab("panel");
    await nextTick();
    expect(panel.collapsed.value).toBe(false);
  });

  // ja: 折りたたんだ左パネルは、エージェントを開くと開く。
  it("opens when the user opens the agent", async () => {
    const panel = openPanel();
    useUiStore().openAgentTab();
    await nextTick();
    expect(panel.collapsed.value).toBe(false);
  });

  // ja: シートを切り替えても、折りたたんだ左パネルは開かず、保存した状態も変わらない。
  it("stays collapsed, and stays saved as collapsed, when the sheet changes", async () => {
    const ui = useUiStore();
    const panel = openPanel();
    ui.syncSheetKind("panel");
    await nextTick();
    ui.syncSheetKind("schematic");
    await nextTick();
    expect(panel.collapsed.value).toBe(true);
    expect(loadPanelState("k", storage)).toEqual({ width: 300, collapsed: true });
  });
});
