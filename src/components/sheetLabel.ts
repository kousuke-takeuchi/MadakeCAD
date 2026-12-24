import { isPanelSheet } from "../canvas/sheets";
import type { Sheet } from "../ipc";

/** プロジェクトツリーの行に出す名前。シート名だけで、ファイルの拡張子は付けない。 */
export function sheetTreeLabel(sheet: { name: string }): string {
  return sheet.name;
}

/** プロジェクトツリーのシート行。番号は1始まりの並び順。 */
export function sheetTreeRows(sheets: Sheet[]) {
  return sheets.map((sheet, i) => ({
    id: sheet.id,
    no: i + 1,
    label: sheetTreeLabel(sheet),
    panel: isPanelSheet(sheet),
  }));
}
