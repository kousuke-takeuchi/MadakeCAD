// 下部のパネルの見える位置の仕様: 開いたパネルや、実行し直したパネルを、隠れたままにしない。
import { describe, expect, it } from "vitest";
import { panelToReveal, revealKey } from "./panelReveal";
import editorLayout from "./EditorLayout.vue?raw";

describe("revealing a bottom panel", () => {
  // ja: ほかのパネルを開いたまま新しいパネルを開くと、新しいパネルが見える位置までスクロールする
  it("scrolls to a panel that has just opened", () => {
    expect(panelToReveal([1, null, null], [1, 0, null])).toBe(1);
  });

  // ja: 開いているパネルの検証や計算をもう一度実行すると、そのパネルが見える位置までスクロールする
  it("scrolls to an open panel when its run finishes again", () => {
    const before = [revealKey(true, 1), revealKey(true, 4)];
    const running = [revealKey(true, 1), revealKey(true, 5, true)];
    const after = [revealKey(true, 1), revealKey(true, 5)];
    expect(panelToReveal(before, running)).toBeNull();
    expect(panelToReveal(running, after)).toBe(1);
  });

  // ja: パネルを閉じたときは、ほかのパネルの表示位置を動かさない
  it("does not scroll when a panel closes", () => {
    expect(panelToReveal([1, 0], [1, null])).toBeNull();
  });

  // ja: 下部の6つのパネルは、すべて見える位置へのスクロールの対象になる
  it("covers all six bottom panels", () => {
    const stack = /<div ref="bottomPanels" class="bottom-panels">([\s\S]*?)<\/div>/.exec(editorLayout)?.[1] ?? "";
    const names = [...stack.matchAll(/<(\w+Panel) :ref="panelRef\((\d)\)"/g)].map((m) => [m[1], Number(m[2])]);
    expect(names).toEqual([
      ["SimulationPanel", 0],
      ["VerificationPanel", 1],
      ["VariantsPanel", 2],
      ["SearchResultsPanel", 3],
      ["MessagesPanel", 4],
      ["PotentialPanel", 5],
    ]);
  });
});
