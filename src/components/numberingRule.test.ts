// 「線番の書式」ダイアログ (画面33) の入力と書式の変換の仕様テスト。
import { describe, expect, it } from "vitest";
import {
  DEFAULT_RULE,
  draftOf,
  parseExclude,
  presetOf,
  repeatsAcrossSheets,
  ruleOf,
  withPreset,
  type NumberingRule,
} from "./numberingRule";

const sheetAndLine: NumberingRule = {
  ...DEFAULT_RULE,
  format: [{ type: "sheet", digits: 2 }, { type: "zone_row" }, { type: "counter", digits: 1 }],
  reset: "sheet",
};

describe("parseExclude", () => {
  // ja: 番号と範囲をカンマで区切って読み、空欄は除外なし
  it("reads numbers and ranges separated by commas, and nothing as no exclusion", () => {
    expect(parseExclude("13, 90-99")).toEqual([{ from: 13, to: 13 }, { from: 90, to: 99 }]);
    expect(parseExclude("  ")).toEqual([]);
  });

  // ja: 例の形式でない入力は受け付けない
  it("rejects input that is not in the form of the example", () => {
    for (const bad of ["90-", "a", "9-3", "1,,2", "1.5", "-3", "4294967296"]) expect(parseExclude(bad), bad).toBeNull();
  });
});

describe("presetOf", () => {
  // ja: 連番と「シートと行」の形は、その名前の書式として開き、ほかはカスタム
  it("recognises the two presets and calls everything else custom", () => {
    expect(presetOf(DEFAULT_RULE)).toBe("sequential");
    expect(presetOf(sheetAndLine)).toBe("sheet_line");
    expect(presetOf({ ...DEFAULT_RULE, format: [{ type: "counter", digits: 3 }] })).toBe("custom");
  });
});

describe("withPreset", () => {
  // ja: 書式を選ぶと要素と番号を戻す単位が入れ替わり、開始番号などはそのまま
  it("replaces the elements and the reset scope and keeps the other fields", () => {
    const draft = { ...draftOf(DEFAULT_RULE), start: "101", exclude: "13" };
    const next = withPreset(draft, "sheet_line");
    expect([next.format, next.reset]).toEqual([sheetAndLine.format, "sheet"]);
    expect([next.start, next.exclude, next.preset]).toEqual(["101", "13", "sheet_line"]);
    expect(withPreset(next, "custom").format).toEqual(sheetAndLine.format);
  });
});

describe("ruleOf", () => {
  // ja: 保存した書式は、入力欄を通しても同じ内容になる
  it("round-trips a saved format through the fields", () => {
    const rule: NumberingRule = { ...sheetAndLine, start: 5, step: 2, exclude: [{ from: 3, to: 4 }], show: "every_wire" };
    expect(ruleOf(draftOf(rule))).toEqual({ rule, errors: {} });
  });

  // ja: 連番が無い書式は保存できない
  it("requires a counter", () => {
    const draft = { ...draftOf(DEFAULT_RULE), format: [{ type: "text" as const, text: "W" }] };
    expect(ruleOf(draft)).toEqual({ rule: null, errors: { format: "noCounter" } });
  });

  // ja: 固定の文字が空か、桁数が1から10でなければ保存できない
  it("rejects an empty text and a digit count outside 1 to 10", () => {
    const counter = { type: "counter" as const, digits: 1 };
    const text = { ...draftOf(DEFAULT_RULE), format: [{ type: "text" as const, text: "" }, counter] };
    expect(ruleOf(text).errors.format).toBe("text");
    const digits = { ...draftOf(DEFAULT_RULE), format: [{ type: "counter" as const, digits: 11 }] };
    expect(ruleOf(digits).errors.format).toBe("digits");
  });

  // ja: 開始番号と増分は1以上の整数、除外する番号は例の形式だけを受け付ける
  it("reports each invalid field", () => {
    const draft = { ...draftOf(DEFAULT_RULE), start: "0", step: "x", exclude: "90-" };
    expect(ruleOf(draft)).toEqual({ rule: null, errors: { start: true, step: true, exclude: true } });
  });
});

describe("repeatsAcrossSheets", () => {
  // ja: 番号も重複の禁止もシートごとで、シート番号が無い書式は、シートが違うと同じ線番になる
  it("warns when numbers restart and repeat per sheet without a sheet element", () => {
    const rule: NumberingRule = { ...DEFAULT_RULE, reset: "sheet", unique_in: "sheet" };
    expect(repeatsAcrossSheets(draftOf(rule))).toBe(true);
    expect(repeatsAcrossSheets(draftOf({ ...rule, unique_in: "project" }))).toBe(false);
    expect(repeatsAcrossSheets(draftOf({ ...sheetAndLine, unique_in: "sheet" }))).toBe(false);
  });
});

describe("ruleOf with settings that have no control on the screen", () => {
  // ja: ダイアログで変えられない設定 (番号の単位、端子台の扱い、電位ごと、電位名) は、保存しても残る
  it("keeps scope, terminal handling, per-potential reset and the potential name element", () => {
    const rule: NumberingRule = {
      ...DEFAULT_RULE,
      format: [{ type: "potential_name" }, { type: "counter", digits: 1 }],
      reset: "potential",
      scope: "connection",
      through_terminal: "change",
    };
    expect(ruleOf(draftOf(rule))).toEqual({ rule, errors: {} });
    expect(withPreset(draftOf(rule), "sequential")).toMatchObject({ scope: "connection", through_terminal: "change" });
  });
});
