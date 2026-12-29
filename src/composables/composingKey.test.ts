import { describe, expect, it, vi } from "vitest";
import { onEnter } from "./composingKey";

const sources = import.meta.glob("../**/*.vue", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

function press(init: { isComposing?: boolean; keyCode?: number; repeat?: boolean }): number {
  const run = vi.fn();
  onEnter({ isComposing: false, keyCode: 13, repeat: false, ...init } as unknown as Event, run);
  return run.mock.calls.length;
}

describe("Enter in input fields", () => {
  // ja: 入力欄のEnterは値を適用するが、日本語の変換を確定するEnterと、押し続けたときの繰り返しでは適用しない。
  it("Enter in a field applies the value, but the Enter that confirms a Japanese conversion and key repeats do not", () => {
    expect(press({})).toBe(1);
    expect(press({ isComposing: true })).toBe(0);
    expect(press({ keyCode: 229 })).toBe(0);
    expect(press({ repeat: true })).toBe(0);
  });

  // ja: どの画面の入力欄も、変換を確定するEnterを見分けられる共通の処理でEnterを受ける。
  it("every screen receives Enter through the shared handling that recognises the Enter confirming a conversion", () => {
    const wrong = Object.entries(sources)
      .filter(([, text]) => /@keyup\.enter|@keydown\.(enter|esc)[^\s]*="[^"]*\.isComposing/.test(text))
      .map(([file]) => file);
    expect(Object.keys(sources).length).toBeGreaterThan(50);
    expect(wrong).toEqual([]);
  });
});
