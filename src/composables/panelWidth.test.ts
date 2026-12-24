// 左パネルの幅と折りたたみの仕様。
import { describe, expect, it } from "vitest";

import { clampPanelWidth, loadPanelState, savePanelState } from "./panelWidth";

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
