// シートのプロパティの値の扱いの仕様。
import { describe, expect, it } from "vitest";
import { DEFAULT_FRAME_TEMPLATE, type FrameTemplate } from "../canvas/frameTemplate";
import type { Sheet } from "../ipc";
import { currentValue, freeFieldLabel, freeFieldNames, sheetCommands } from "./sheetProperties";

const sheet = (extra: Partial<Sheet> = {}): Sheet => ({
  id: "s1", name: "制御回路", size: "A3", orientation: "Landscape", zone_cols: 8, zone_rows: 6,
  title_block: { title: "制御盤", drawing_no: "SAMPLE-001" }, revisions: [], entities: {}, ...extra,
});
const template = (...binds: string[]): FrameTemplate => ({
  ...DEFAULT_FRAME_TEMPLATE,
  title_block: { ...DEFAULT_FRAME_TEMPLATE.title_block, cells: binds.map((bind) => ({ x: 0, y: 0, w: 10, h: 5, bind, size: 3 })) },
});

describe("sheet property values", () => {
  // ja: 値のない欄は空欄として読み、ほかのシートやプロジェクトの値を代わりに使わない
  it("reads a missing value as empty without any fallback", () => {
    expect(currentValue(sheet(), "tb.company")).toBe("");
    expect(currentValue(sheet(), "frame")).toBe("");
    expect(currentValue(sheet(), "field.line")).toBe("");
  });

  // ja: 何も変えていなければコマンドはない
  it("builds no command when nothing changed", () => {
    expect(sheetCommands(sheet(), {})).toEqual([]);
    expect(sheetCommands(sheet(), { name: "制御回路", "tb.title": "制御盤" })).toEqual([]);
  });

  // ja: 名前、用紙、図枠、表題欄の変更は、それぞれのコマンドになる
  it("builds one command for each changed part", () => {
    const commands = sheetCommands(sheet(), { name: " 電源回路 ", size: "A4", frame: "custom", "tb.drawn": "試験" });
    expect(commands.map((c) => c.type)).toEqual([
      "rename_sheet", "set_sheet_paper", "set_sheet_frame_template", "set_title_block",
    ]);
    expect(commands[0]).toMatchObject({ name: "電源回路" });
    expect(commands[1]).not.toHaveProperty("scale");
    expect(commands[3]).toMatchObject({ title_block: { title: "制御盤", drawing_no: "SAMPLE-001", drawn: "試験" } });
  });

  // ja: 盤レイアウトシートでは、用紙の変更に尺度を含める
  it("sends the scale of a panel layout sheet", () => {
    const [command] = sheetCommands(sheet({ kind: "panel", scale: 5 }), { scale: "10" });
    expect(command).toMatchObject({ type: "set_sheet_paper", size: "A3", scale: 10 });
  });

  // ja: 図枠を「プロジェクトの設定」に戻すと、シートの指定を解除する
  it("clears the sheet frame when the project setting is chosen", () => {
    expect(sheetCommands(sheet({ frame_template: "custom" }), { frame: "" })).toEqual([
      { type: "set_sheet_frame_template", sheet_id: "s1", frame_template: null },
    ]);
  });

  // ja: 追加の欄を空にすると、その欄の値を取り除く
  it("removes a free field that is cleared", () => {
    const [command] = sheetCommands(sheet({ title_block: { fields: { line: "1号" } } }), { "field.line": "" });
    expect(command).toEqual({ type: "set_title_block", sheet_id: "s1", title_block: {} });
  });

  // ja: とても長い入力も、そのまま保存する
  it("keeps a very long text as entered", () => {
    const long = "あ".repeat(2000);
    expect(sheetCommands(sheet(), { "tb.title": long })[0]).toMatchObject({ title_block: { title: long } });
  });

  // ja: 追加の欄は図枠の差し込みから順に読み、同じ名前は1回で、名前に使えない差し込みは除く
  it("lists the free fields of a frame once and skips unusable names", () => {
    expect(freeFieldNames(template("{field.line} {field.plant_1}", "{field.line}", "{field.装置名}", "{title_block.title}")))
      .toEqual(["line", "plant_1"]);
  });

  // ja: 追加の欄の見出しは、図枠に印字される文字から決める。文字がなければ差し込みの書き方のまま表示する
  it("labels a free field with the text printed next to it", () => {
    const cell = { w: 20, h: 5, size: 3 };
    const frame: FrameTemplate = {
      ...DEFAULT_FRAME_TEMPLATE,
      title_block: {
        ...DEFAULT_FRAME_TEMPLATE.title_block,
        cells: [
          { ...cell, x: 0, y: 0, text: "装置名:" },
          { ...cell, x: 20, y: 0, bind: "{field.machine}" },
          { ...cell, x: 0, y: 8, bind: "{date} ライン {field.line}" },
          { ...cell, x: 0, y: 16, bind: "{field.plant}" },
        ],
      },
    };
    expect(["machine", "line", "plant"].map((name) => freeFieldLabel(frame, name))).toEqual(["装置名", "ライン", "{field.plant}"]);
  });

  // ja: 追加の欄のない図枠では、欄を出さない
  it("finds no free field in a frame without any", () => {
    expect(freeFieldNames(template("{title_block.title}"))).toEqual([]);
  });
});
