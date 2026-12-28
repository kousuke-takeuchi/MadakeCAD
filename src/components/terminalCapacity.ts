// 同じ型番の配置済みの部品と、端子の容量を図面へ反映するコマンド (画面38)。

import { relayRole } from "../canvas/relayXref";
import type { Command, Project } from "../ipc";

/** 部品の端子に接続できる本数と線径の属性 (Rust側 connection_data)。 */
export const MAX_WIRES_ATTR = "terminal_max_wires";
export const MAX_SQ_ATTR = "terminal_max_sq";

/** 1台の機器を複数のシンボルで描く種類 (部品表と同じく1個に数える)。 */
const ONE_BODY_KINDS = ["relay", "contactor", "breaker", "switch"];

type Symbol = Extract<Project["sheets"][number]["entities"][string], { kind: "symbol" }>;

export interface PlacedPart {
  /** 部品の個数 (比較用の複製シートは数えない)。 */
  count: number;
  /** 属性を書き換えるシンボル (複製シートと、型番が空欄の接点を含む)。 */
  symbols: { sheetId: string; entity: Symbol }[];
}

export function placedParts(project: Project | null | undefined, partNo: string): PlacedPart {
  const wanted = partNo.trim().toLowerCase();
  const all = (project?.sheets ?? []).flatMap((sheet) =>
    Object.values(sheet.entities).flatMap((entity) => (entity.kind === "symbol" ? [{ sheet, entity }] : [])),
  );
  const matches = (s: Symbol) => !!wanted && s.value.trim().toLowerCase() === wanted;
  const oneBody = (s: Symbol): string | null => {
    const kind = s.device ? project?.devices?.[s.device]?.kind : undefined;
    return s.device && (ONE_BODY_KINDS.includes(kind ?? "") || relayRole(s.symbol_id)) ? s.device : null;
  };
  const devices = new Set(all.filter((x) => matches(x.entity)).flatMap((x) => oneBody(x.entity) ?? []));
  const chosen = all.filter(
    ({ entity }) => matches(entity) || (!entity.value.trim() && devices.has(oneBody(entity) ?? "")),
  );
  const units = new Set(chosen.filter((x) => !x.sheet.variant_of).map(({ entity }) => oneBody(entity) ?? entity.id));
  return { count: units.size, symbols: chosen.map(({ sheet, entity }) => ({ sheetId: sheet.id, entity })) };
}

/** 本数と線径を書き換えるコマンド。値がすでに同じシンボルには送らない。nullは属性を削除する。 */
export function capacityCommands(
  project: Project | null | undefined,
  partNo: string,
  maxWires: number | null,
  maxSq: number | null,
): Command[] {
  return placedParts(project, partNo).symbols.flatMap(({ sheetId, entity }) => {
    const attrs: Record<string, string> = { ...(entity.attrs ?? {}) };
    let changed = false;
    for (const [key, value] of [
      [MAX_WIRES_ATTR, maxWires],
      [MAX_SQ_ATTR, maxSq],
    ] as const) {
      const before = attrs[key] === undefined ? null : Number(attrs[key]);
      if (before === value) continue;
      changed = true;
      if (value === null) delete attrs[key];
      else attrs[key] = String(value);
    }
    return changed ? [{ type: "update_entity" as const, sheet_id: sheetId, entity: { ...entity, attrs } }] : [];
  });
}
