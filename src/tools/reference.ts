// 参照記号の採番。全シートを通して数える (同じ記号は帳票で同じ部品になるため)。

import { parseTag } from "../canvas/deviceTag";
import type { Project } from "../ipc";

/**
 * 接頭辞 + (全シートのシンボルの最大番号 + 1)。
 * 配置案の比較用の複製シート (`variant_of`) は数えない。ただし部品を置く先のシート
 * (`activeSheetId`) が複製シートなら、そのシートは数える (同じシートで番号が重ならないように)。
 */
export function nextReference(
  project: Project | null | undefined,
  prefix: string,
  activeSheetId?: string | null,
): string {
  let max = 0;
  for (const sheet of project?.sheets ?? []) {
    if (sheet.variant_of && (activeSheetId == null || sheet.id !== activeSheetId)) continue;
    for (const e of Object.values(sheet.entities)) {
      if (e.kind !== "symbol") continue;
      const product = parseTag(project?.tag_style, e.reference).product;
      if (!product.startsWith(prefix)) continue;
      // 数字の後ろは数字以外だけ ("K12A" は12)
      const m = /^(\d+)\D*$/.exec(product.slice(prefix.length));
      if (m) max = Math.max(max, Number(m[1]));
    }
  }
  return `${prefix}${max + 1}`;
}
