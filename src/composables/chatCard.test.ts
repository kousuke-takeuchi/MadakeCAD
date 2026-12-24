import { describe, expect, it } from "vitest";

import { loadCardMinimized, saveCardMinimized } from "./chatCard";

function memory() {
  const data: Record<string, string> = {};
  return {
    getItem: (k: string) => data[k] ?? null,
    setItem: (k: string, v: string) => {
      data[k] = v;
    },
  };
}

describe("floating agent card", () => {
  // ja: 初回起動ではエージェントの入力カードは最小化されている。
  it("starts minimized so that it does not cover the title block", () => {
    expect(loadCardMinimized(memory())).toBe(true);
  });

  // ja: カードを開いた状態は次の起動でも保たれる。
  it("stays open after the user opened it", () => {
    const storage = memory();
    saveCardMinimized(false, storage);
    expect(loadCardMinimized(storage)).toBe(false);
  });
});
