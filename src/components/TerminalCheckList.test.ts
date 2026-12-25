// 端子台エディタの仕様: 端子台チェックは件数だけでなく、指摘の内容を1件ずつ表示する。
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { checkTone, type DiagnosticRow, normalizeDiagnostics } from "./diagnosticText";
import TerminalCheckList from "./TerminalCheckList.vue";

function render(diagnostics: DiagnosticRow[]): Promise<string> {
  return renderToString(createSSRApp(TerminalCheckList, { diagnostics }).use(i18n));
}

const row = (severity: DiagnosticRow["severity"], code: string, message: string): DiagnosticRow => ({
  severity,
  code,
  message,
  sheet_id: "s1",
  entity_ids: ["tb1"],
});

describe("terminal block check findings", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });

  // ja: 端子台チェックの指摘は、1件ごとに重要度の印、内容の文、対象の説明を表示する
  it("shows each finding with its severity mark, a sentence and the detail", async () => {
    const html = await render([
      row("error", "terminal.jumper_invalid", "X1: 1-3"),
      row("info", "terminal.unconnected", "X1:4"),
    ]);
    expect(html.match(/<li class="[^"]*check-row/g)).toHaveLength(2);
    expect(html).toContain(i18n.global.t("verification.codes.terminal.jumper_invalid"));
    expect(html).toContain("X1: 1-3");
    expect(html).toContain(i18n.global.t("verification.codes.terminal.unconnected"));
    expect(html).toContain("X1:4");
  });

  // ja: 指摘の文に内部のコード(terminal.unconnected など)は表示しない
  it("does not print the internal code in the text of a finding", async () => {
    const html = await render([row("info", "terminal.unconnected", "")]);
    expect(html.replace(/data-code="[^"]*"/g, "")).not.toContain("terminal.unconnected");
  });

  // ja: 知らないコードの指摘も、汎用の文と説明で表示する
  it("shows a finding with an unknown code using the generic sentence", async () => {
    const html = await render([row("warning", "terminal.future_rule", "X1:9")]);
    expect(html).toContain(i18n.global.t("verification.unknownCode"));
    expect(html).toContain("X1:9");
  });

  // ja: エラーの指摘の行はエラーの色、警告の指摘の行は警告の色で表示する
  it("marks error and warning rows so that they take their severity colour", async () => {
    const html = await render([row("error", "terminal.jumper_invalid", ""), row("warning", "terminal.unconnected", "")]);
    expect(html).toContain('<li class="error check-row"');
    expect(html).toContain('<li class="warning check-row"');
  });

  // ja: チェック結果の1行は、エラーがあればエラーの色、警告だけなら警告の色、指摘なしなら正常の色になる
  it("colours the result line by the most serious finding", () => {
    expect(checkTone([{ severity: "warning" }, { severity: "error" }])).toBe("error");
    expect(checkTone([{ severity: "info" }, { severity: "warning" }])).toBe("warning");
    expect(checkTone([])).toBe("ok");
    expect(checkTone([{ severity: "info" }])).toBe("");
    expect(checkTone(null)).toBe("");
  });

  // ja: 指摘が1件も無いときは、一覧を表示しない
  it("shows no list when there are no findings", async () => {
    expect(await render([])).not.toContain("check-list");
  });
});

describe("check result shapes", () => {
  // ja: チェック結果は、指摘の配列でも、配列を包んだ形でも読める
  it("reads a plain list of findings and a wrapped list", () => {
    const item = { severity: "error", code: "terminal.jumper_invalid", message: "m", sheet_id: "s", entity_ids: ["e"] };
    expect(normalizeDiagnostics([item])).toEqual([item]);
    expect(normalizeDiagnostics({ diagnostics: [item] })).toEqual([item]);
  });

  // ja: 説明文の無い指摘は空の説明として、知らない重要度の指摘は「情報」として扱う
  it("treats a missing message as empty and an unknown severity as info", () => {
    expect(normalizeDiagnostics([{ severity: "hint", code: "terminal.unconnected" }])).toEqual([
      { severity: "info", code: "terminal.unconnected", message: "", sheet_id: "", entity_ids: [] },
    ]);
  });

  // ja: 読めない形の結果は、指摘なしとして扱う(画面を止めない)
  it("treats an unreadable result as no findings", () => {
    expect(normalizeDiagnostics(null)).toEqual([]);
    expect(normalizeDiagnostics("oops")).toEqual([]);
    expect(normalizeDiagnostics([null, 3])).toEqual([]);
  });
});
