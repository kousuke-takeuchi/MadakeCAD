// 複数選択のプロパティ (画面02) の見出しと種類の名前。
import { entityKindLabels } from "./entityKindLabels";
import type { TargetGroup, TargetKind } from "./multiProperties";

type Translate = (key: string, values?: Record<string, unknown>) => string;

export function targetLabel(kind: TargetKind, t: Translate): string {
  if (kind === "symbol") return t("editTools.kindPart");
  if (kind === "wire" || kind === "junction" || kind === "net_label" || kind === "text") return t(`properties.kind.${kind}`);
  return entityKindLabels(t)[kind];
}

/** 見出しの「3 個を選択」。1種類だけなら「配線 5 本」のように種類を書く。 */
export function selectionBadge(groups: TargetGroup[], t: Translate): string {
  const count = groups.reduce((n, g) => n + g.entities.length, 0);
  if (groups.length !== 1) return t("editTools.selectedMixed", { n: count });
  if (groups[0].kind === "wire") return t("editTools.selectedWires", { n: count });
  return t("editTools.selectedKind", { kind: targetLabel(groups[0].kind, t), n: count });
}
