/** プロジェクトツリーの行に出す名前。シート名だけで、ファイルの拡張子は付けない。 */
export function sheetTreeLabel(sheet: { name: string }): string {
  return sheet.name;
}
