import type { Entity } from "../ipc";
import { MAX_SQ_ATTR, MAX_WIRES_ATTR } from "./terminalCapacity";

/** 図面の部品が持つ端子の容量 (「2 本、2.5 sq」)。どちらも無ければ空。 */
export function capacityText(
  entity: Extract<Entity, { kind: "symbol" }>,
  t: (key: string, values: Record<string, unknown>) => string,
): string {
  const wires = entity.attrs?.[MAX_WIRES_ATTR];
  const sq = entity.attrs?.[MAX_SQ_ATTR];
  return [
    ...(wires ? [t("terminalCapacity.wiresValue", { count: wires })] : []),
    ...(sq ? [t("terminalCapacity.sqValue", { sq })] : []),
  ].join(t("terminalCapacity.separator", {}));
}
