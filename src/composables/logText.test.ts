import { describe, expect, it } from "vitest";

import { stripCommandPrefix } from "./logText";

describe("status messages", () => {
  // ja: ステータスバーの文は、先頭の英大文字のコマンド名を付けずに表示する。
  it("drops the leading command-line style word", () => {
    expect(stripCommandPrefix("AGENT   送信に失敗しました")).toBe("送信に失敗しました");
  });

  // ja: 型番などで始まる文は、そのまま表示する。
  it("keeps a message that only starts with capital letters", () => {
    expect(stripCommandPrefix("DXF を書き出しました")).toBe("DXF を書き出しました");
  });
});
