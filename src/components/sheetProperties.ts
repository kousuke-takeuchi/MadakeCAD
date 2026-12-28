// シートのプロパティ (画面03) の値の扱い。画面の入力は「変えた項目」だけを持ち、
// それ以外は図面の今の値を表示する (開いている間にほかの利用側が変えても、上書きしない)。

import type { FrameCell, FrameTemplate } from "../canvas/frameTemplate";
import { isPanelSheet, scaleFactor } from "../canvas/sheets";
import type { Command, Sheet, TitleBlock } from "../ipc";

/** ダイアログに並べる表題欄の欄 (画面03の順)。 */
export const TITLE_BLOCK_KEYS = [
  "title",
  "drawing_no",
  "scale",
  "date",
  "designed",
  "drawn",
  "checked",
  "approved",
  "company",
] as const;
export type TitleBlockKey = (typeof TITLE_BLOCK_KEYS)[number];

/** 入力欄の鍵。`tb.`は表題欄、`field.`は図枠の追加の欄。 */
export type SheetKey = "name" | "size" | "orientation" | "scale" | "frame" | `tb.${TitleBlockKey}` | `field.${string}`;
export type SheetEdits = Partial<Record<SheetKey, string>>;

/** 図面の今の値 (入力欄の文字列)。 */
export function currentValue(sheet: Sheet, key: SheetKey): string {
  if (key === "name") return sheet.name;
  if (key === "size") return sheet.size;
  if (key === "orientation") return sheet.orientation;
  if (key === "scale") return String(scaleFactor(sheet));
  if (key === "frame") return sheet.frame_template ?? "";
  if (key.startsWith("tb.")) return sheet.title_block?.[key.slice(3) as TitleBlockKey] ?? "";
  return sheet.title_block?.fields?.[key.slice("field.".length)] ?? "";
}

/**
 * 図枠が持つ自由な欄 (`{field.名前}`) の名前。出てくる順で、同じ名前は1回。
 * 欄の名前に使えない文字 (a-z・0-9・_ 以外) の差し込みは、値を保存できないので除く。
 */
export function freeFieldNames(template: FrameTemplate): string[] {
  const names = new Set<string>();
  for (const cell of template.title_block.cells) {
    for (const match of (cell.bind ?? "").matchAll(/\{field\.([a-z0-9_]{1,32})\}/g)) names.add(match[1]);
  }
  return [...names];
}

/**
 * 自由な欄の見出し。図枠に印字される文字から決める: 差し込みの前に書かれた文字、
 * なければ同じ行ですぐ左にある固定の文字。どちらもなければ差し込みの書き方のまま。
 */
export function freeFieldLabel(template: FrameTemplate, name: string): string {
  const bind = `{field.${name}}`;
  const cells = template.title_block.cells;
  const tidy = (text: string) => text.replace(/[::\s]+$/, "").trim();
  const isLeft = (cell: FrameCell, of: FrameCell) => cell.x < of.x && Math.abs(cell.y - of.y) < (of.h ?? template.title_block.row_h) / 2;
  for (const cell of cells) {
    const at = (cell.bind ?? "").indexOf(bind);
    if (at < 0) continue;
    const own = tidy((cell.bind ?? "").slice(0, at).replace(/^.*\}/s, ""));
    if (own) return own;
    const left = cells.filter((c) => isLeft(c, cell)).sort((a, b) => b.x - a.x)[0];
    const text = tidy(left?.text ?? "");
    if (text) return text;
  }
  return bind;
}

/** 変えた項目を反映するコマンド。1回の「適用」はこの列をまとめて実行する (元に戻す1回)。 */
export function sheetCommands(sheet: Sheet, edits: SheetEdits): Command[] {
  const value = (key: SheetKey) => edits[key] ?? currentValue(sheet, key);
  const changed = (key: SheetKey) => value(key) !== currentValue(sheet, key);
  const commands: Command[] = [];
  const name = value("name").trim();
  if (changed("name") && name !== sheet.name) commands.push({ type: "rename_sheet", sheet_id: sheet.id, name });
  if (changed("size") || changed("orientation") || changed("scale")) {
    commands.push({
      type: "set_sheet_paper",
      sheet_id: sheet.id,
      size: value("size") as Sheet["size"],
      orientation: value("orientation") as Sheet["orientation"],
      ...(isPanelSheet(sheet) ? { scale: Number(value("scale")) } : {}),
    });
  }
  if (changed("frame")) {
    commands.push({ type: "set_sheet_frame_template", sheet_id: sheet.id, frame_template: value("frame") || null });
  }
  const titleBlock: TitleBlock = { ...sheet.title_block };
  const fields = { ...sheet.title_block?.fields };
  let touched = false;
  for (const key of Object.keys(edits) as SheetKey[]) {
    if (!changed(key)) continue;
    if (key.startsWith("tb.")) {
      titleBlock[key.slice(3) as TitleBlockKey] = value(key);
      touched = true;
    } else if (key.startsWith("field.")) {
      const field = key.slice("field.".length);
      if (value(key) === "") delete fields[field];
      else fields[field] = value(key);
      touched = true;
    }
  }
  if (touched) {
    if (Object.keys(fields).length) titleBlock.fields = fields;
    else delete titleBlock.fields;
    commands.push({ type: "set_title_block", sheet_id: sheet.id, title_block: titleBlock });
  }
  return commands;
}
