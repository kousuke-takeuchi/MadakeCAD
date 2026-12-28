// 「文字」のプロパティの変更を1回のコマンドにする。

import type { Command, Entity } from "../ipc";

type Text = Extract<Entity, { kind: "text" }>;

/** 変更がなければ null。既定の色は色の指定なし (null) にして、古い図面と同じ形で保存する。 */
export function textEdit(sheetId: string, entity: Text, patch: Partial<Text>): Command | null {
  const next: Text = { ...entity, ...patch };
  if ((next.color as string) === "default") next.color = null;
  const before: Record<string, unknown> = { anchor: "start", color: null, bold: false, ...entity };
  const changed = Object.keys(patch).some((k) => (next as unknown as Record<string, unknown>)[k] !== before[k]);
  return changed ? { type: "update_entity", sheet_id: sheetId, entity: next } : null;
}
