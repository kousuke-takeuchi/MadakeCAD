// 続けて表示する文のつなぎ方の仕様。
import { afterEach, describe, expect, it } from "vitest";

import { i18n } from "./index";
import { joinSentences } from "./sentences";

const before = i18n.global.locale.value;
afterEach(() => {
  i18n.global.locale.value = before;
});

describe("joined sentences", () => {
  // ja: 英語の画面では、結果のメッセージの文と文の間に空白を1つ入れる。空の文は飛ばす。
  it("puts one space between the sentences of a message in English and skips empty ones", () => {
    i18n.global.locale.value = "en";
    expect(joinSentences(["4 wires were kept.", "", "Changed 17 of 36 wires."])).toBe("4 wires were kept. Changed 17 of 36 wires.");
  });

  // ja: 日本語の画面では、文と文の間に空白を入れない。
  it("puts no space between the sentences of a message in Japanese", () => {
    i18n.global.locale.value = "ja";
    expect(joinSentences(["4 本は変更していません。", "36 本のうち 17 本を変更しました。"])).toBe(
      "4 本は変更していません。36 本のうち 17 本を変更しました。",
    );
  });
});
