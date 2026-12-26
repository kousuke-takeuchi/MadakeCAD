// 端子台エディタの電線の欄の仕様: 保存した線色のキーを、表示言語の色名で表示する。
import { afterEach, describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import dialog from "./TerminalEditorDialog.vue?raw";
import { wireCellText } from "./wireCellText";

const initial = i18n.global.locale.value;
afterEach(() => {
  i18n.global.locale.value = initial;
});

describe("wire cell of the terminal editor", () => {
  // ja: 標準の線色のキーは、表示言語の色名で表示する
  it("shows a standard colour key as the colour name of the UI language", () => {
    i18n.global.locale.value = "ja";
    expect(wireCellText("red 0.75sq SAMPLE0001")).toBe("赤 0.75sq SAMPLE0001");
    i18n.global.locale.value = "fr";
    expect(wireCellText("light_blue")).toBe("bleu clair");
  });

  // ja: 複数の電線を並べた欄は、電線ごとに色名を表示する
  it("localizes each wire of a cell that lists several", () => {
    i18n.global.locale.value = "ja";
    expect(wireCellText("black 0.3sq / Red 0.75sq")).toBe("黒 0.3sq / 赤 0.75sq");
  });

  // ja: 表示する色名が同じになる電線は、1回だけ表示する
  it("shows wires that read alike only once", () => {
    i18n.global.locale.value = "ja";
    expect(wireCellText("red 0.75sq / 赤 0.75sq")).toBe("赤 0.75sq");
  });

  // ja: 標準にない線色と、線色のない欄は、入力したとおりに表示する
  it("leaves unknown colours and cells without a colour as written", () => {
    i18n.global.locale.value = "ja";
    expect(wireCellText("Lime 0.3sq")).toBe("Lime 0.3sq");
    expect(wireCellText("0.3sq SAMPLE0001")).toBe("0.3sq SAMPLE0001");
    expect(wireCellText("")).toBe("");
  });

  // ja: 端子台エディタの端子表は、電線の欄を表示言語の色名で表示する
  it("is what the terminal table of the dialog shows", () => {
    expect(dialog).toContain("wireCellText(r.wire)");
  });
});
