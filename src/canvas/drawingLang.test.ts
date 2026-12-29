import { afterEach, describe, expect, it } from "vitest";
import { drawingLang, shownWord } from "./drawingLang";
import { DEFAULT_FRAME_TEMPLATE, frameLayout } from "./frameTemplate";
import { wireNoteText } from "./wireNotes";
import type { Sheet, Wire } from "../ipc";

const sheet = { size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6, entities: {}, revisions: [], title_block: {} } as unknown as Sheet;
const wire = { color: "blue", sq: 0.75, length_m: null } as unknown as Wire;
const cellTexts = (builtin: boolean) =>
  frameLayout(sheet, { ...DEFAULT_FRAME_TEMPLATE, builtin }).titleBlock.cells.map((c) => c.lines.join(""));

describe("drawing language", () => {
  afterEach(() => {
    drawingLang.value = "ja";
  });

  // ja: 表示言語が日本語なら、図枠の見出しと線色の名前は日本語のままです。
  it("keeps the Japanese words while the language is Japanese", () => {
    expect(cellTexts(true)).toContain("図番");
    expect(wireNoteText(wire)).toBe("0.75sq 青");
    expect(shownWord("線色")).toBe("線色");
  });

  // ja: 英語では、同梱の図枠の見出し、線色の名前、凡例の列見出しを英語で描きます。
  it("draws the built-in frame labels and colour words in English", () => {
    drawingLang.value = "en";
    expect(cellTexts(true)).toContain("Drawing no.");
    expect(cellTexts(true).join(" ")).not.toContain("日付");
    expect(wireNoteText(wire)).toBe("0.75sq Blue");
    expect(shownWord("電線品番")).toBe("Wire part number");
  });

  // ja: 利用者が作った図枠の文字と、対訳のない語は、英語でも変えません。
  it("leaves a user-made frame and unknown words as written", () => {
    drawingLang.value = "en";
    expect(cellTexts(false)).toContain("図番");
    expect(shownWord("特注色")).toBe("特注色");
  });
});
