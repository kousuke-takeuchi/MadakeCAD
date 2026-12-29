import { afterEach, describe, expect, it } from "vitest";
import en from "../locales/en.json";
import reportRs from "../../src-tauri/crates/madake-output/src/report_sheet.rs?raw";
import frameRs from "../../src-tauri/crates/madake-base/src/frame_template.rs?raw";
import panelRs from "../../src-tauri/crates/madake-base/src/panel.rs?raw";
import svgRs from "../../src-tauri/crates/madake-base/src/svg.rs?raw";
import wireLegendRs from "../../src-tauri/crates/madake-base/src/wire_legend.rs?raw";
import wireNoteRs from "../../src-tauri/crates/madake-base/src/wire_note.rs?raw";
import xrefRs from "../../src-tauri/crates/madake-base/src/xref.rs?raw";
import { DRAWING_WORDS_EN, drawingLang, shownWord } from "./drawingLang";
import { DEFAULT_FRAME_TEMPLATE, frameLayout } from "./frameTemplate";
import { legendRows } from "./wireLegend";
import { wireNoteText } from "./wireNotes";
import type { Sheet, Wire } from "../ipc";

const sheet = { size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6, entities: {}, revisions: [], title_block: {} } as unknown as Sheet;
const wire = { color: "blue", sq: 0.75, length_m: null } as unknown as Wire;
const cellTexts = (builtin: boolean) =>
  frameLayout(sheet, { ...DEFAULT_FRAME_TEMPLATE, builtin }).titleBlock.cells.map((c) => c.lines.join(""));

/** Rustの定数の `= [` から `];` までにある文字列。 */
function rustStrings(source: string, name: string): string[] {
  const body = new RegExp(`const ${name}: [^=]*=\\s+([\\s\\S]*?);\\n`).exec(source)?.[1];
  if (!body) throw new Error(`${name} not found`);
  return [...body.matchAll(/"([^"]*)"/g)].map((m) => m[1]);
}
/** [日本語, 英語, 日本語, 英語, ...] を対訳の表にする。 */
const pairs = (words: string[]) => Object.fromEntries(words.flatMap((w, i) => (i % 2 ? [] : [[w, words[i + 1]]])));
/** 日本語の並びと英語の並びを対訳の表にする。 */
const zip = (ja: string[], en: string[]) => {
  expect(en).toHaveLength(ja.length);
  return Object.fromEntries(ja.map((w, i) => [w, en[i]]));
};

describe("drawing language", () => {
  afterEach(() => {
    drawingLang.value = "ja";
  });

  // ja: 表示言語が日本語なら、図枠の見出しと線色の名前は日本語のままです。
  it("keeps the Japanese words while the language is Japanese", () => {
    expect(cellTexts(true)).toContain("図番");
    expect(wireNoteText(wire)).toBe("0.75sq 青");
    expect(shownWord("wireLegend", "線色")).toBe("線色");
  });

  // ja: 英語では、同梱の図枠の見出し、線色の名前、凡例の列見出しを英語で描きます。
  it("draws the built-in frame labels and colour words in English", () => {
    drawingLang.value = "en";
    expect(cellTexts(true)).toContain("Drawing no.");
    expect(cellTexts(true).join(" ")).not.toContain("日付");
    expect(wireNoteText(wire)).toBe("0.75sq Blue");
    expect(shownWord("wireLegend", "電線品番")).toBe("Wire part number");
  });

  // ja: 利用者が作った図枠の文字と、対訳のない語は、英語でも変えません。
  it("leaves a user-made frame and unknown words as written", () => {
    drawingLang.value = "en";
    expect(cellTexts(false)).toContain("図番");
    expect(shownWord("wireLegend", "特注色")).toBe("特注色");
  });

  // ja: 利用者が入力した線色は、固定の語 (青、記号、他) と同じ文字でも訳しません。
  it("does not translate a typed wire color that equals a built-in word", () => {
    drawingLang.value = "en";
    const note = (color: string) => wireNoteText({ ...wire, color });
    expect(["青", "記号", "日付", "他"].map(note)).toEqual(["0.75sq 青", "0.75sq 記号", "0.75sq 日付", "0.75sq 他"]);
    expect(note(" Sky ")).toBe("0.75sq Light blue");
  });

  // ja: 英語の凡例では、標準の線色はどの行でも英語の名前で、利用者が入力した線色は入力のまま表示します。
  it("translates only standard colors in the wire legend", () => {
    drawingLang.value = "en";
    const colors = (...list: [string, number][]) => {
      const entities = Object.fromEntries(list.map(([color, sq], i) => [i, { kind: "wire", id: String(i), color, sq, points: [] }]));
      return legendRows({ ...sheet, entities } as unknown as Sheet, []).map((r) => r[0]);
    };
    expect(colors(["青", 0.5])).toEqual(["青"]);
    expect(colors(["青", 0.5], ["blue", 0.5], ["blue", 0.75])).toEqual(["Blue", "Blue"]);
  });

  // ja: 画面の図面で使う対訳は、SVG、PDF、DXFの出力で使う対訳と同じです。
  it("has the same word lists as the exports", () => {
    const colorArms = /fn color_en[\s\S]*?\n}\n/.exec(wireNoteRs)?.[0] ?? "";
    const color = Object.fromEntries(
      [...colorArms.matchAll(/^\s*("[^=]*") => "([^"]*)"/gm)].flatMap((m) => m[1].split("|").map((key) => [key.trim().slice(1, -1), m[2]])),
    );
    const mark = (name: string) => new RegExp(`lang\\.pick\\(${name}, "([^"]*)"\\)`).exec(xrefRs)?.[1];
    const word = (name: string) => rustStrings(xrefRs, name)[0];
    expect(DRAWING_WORDS_EN).toEqual({
      frameLabel: pairs(rustStrings(frameRs, "BUILTIN_LABELS_EN")),
      frameBind: pairs(rustStrings(frameRs, "BUILTIN_BINDS_EN")),
      revision: zip(rustStrings(svgRs, "REV_HEADERS"), rustStrings(svgRs, "REV_HEADERS_EN")),
      panelLegend: zip(rustStrings(panelRs, "LEGEND_COLUMNS"), rustStrings(panelRs, "LEGEND_COLUMNS_EN")),
      wireLegend: zip(rustStrings(wireLegendRs, "LEGEND_COLUMNS"), rustStrings(wireLegendRs, "LEGEND_COLUMNS_EN")),
      destination: { [word("DEST_SEPARATOR")]: mark("DEST_SEPARATOR"), [word("DEST_MORE")]: mark("DEST_MORE") },
      color,
    });
  });

  // ja: 帳票の英語の題名は、［帳票の生成］の画面に表示する帳票名と同じです。
  it("titles the English reports with the names shown in the app", () => {
    const body = /if lang == Lang::En \{([\s\S]*?)\n {8}\}/.exec(reportRs)?.[1] ?? "";
    const titles = Object.fromEntries(
      [...body.matchAll(/ReportKind::(\w+) => "([^"]*)"/g)].map((m) => [m[1].replace(/(?!^)([A-Z])/g, "-$1").toLowerCase(), m[2]]),
    );
    expect(titles).toMatchObject(en.reports.kind);
  });

  // ja: 図面を描く画面とプレビューは、表示言語を変えると描き直します。
  it("redraws every canvas that shows drawing words when the language changes", () => {
    const sources = import.meta.glob("../components/*.vue", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
    const drawing = Object.entries(sources).filter(([, s]) => /\b(renderSheet|drawFramePreview|shownWord)\(/.test(s));
    expect(drawing.length).toBeGreaterThanOrEqual(5);
    const stale = drawing.filter(([, s]) => ![...s.matchAll(/watch\(([\s\S]*?)\);\n/g)].some((m) => m[1].includes("drawingLang")));
    expect(stale.map(([name]) => name)).toEqual([]);
  });
});
