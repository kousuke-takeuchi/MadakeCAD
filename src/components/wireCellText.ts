// 端子台の電線の欄 ("red 0.75sq SAMPLE0001 / blue 0.3sq") の表示。
// バックエンドは線色を配線に保存したキーのまま返すので、色名はここで表示言語にする。

import { i18n } from "../i18n";

/** 電線1本の表記。先頭の語が標準の線色なら色名にし、それ以外は変えない。 */
function wireText(part: string): string {
  const [, color, rest] = /^\s*(\S+)\s*(.*)$/.exec(part) ?? [];
  const key = `chat.color.${color?.toLowerCase()}`;
  if (!color || !i18n.global.te(key)) return part;
  return rest ? `${i18n.global.t(key)} ${rest}` : i18n.global.t(key);
}

/** 電線の欄の表示。" / " で並ぶ電線ごとに色名にし、同じ表記は1つにまとめる。 */
export function wireCellText(cell: string): string {
  return [...new Set(cell.split(" / ").map(wireText))].join(" / ");
}
