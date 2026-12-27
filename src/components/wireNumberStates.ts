// 線番の状態の一括変更と、配線の右クリックメニューの対象を決める (画面33)。
import type { Entity, Patch, Project, Sheet, Wire, WireNumberEntry } from "../ipc";

export type NumberState = WireNumberEntry["state"];

/** `sheetId` のシート (null は整えの複製を除く全シート) の配線。`wireIds` があればその配線だけ。 */
function targetWires(project: Project, sheetId: string | null, wireIds: readonly string[] | null): Wire[] {
  const sheets = project.sheets.filter((s) => (sheetId ? s.id === sheetId : !s.variant_of));
  const picked = wireIds ? new Set(wireIds) : null;
  return sheets
    .flatMap((s) => Object.values(s.entities))
    .filter((e): e is Extract<Entity, { kind: "wire" }> => e.kind === "wire" && (!picked || picked.has(e.id)));
}

/** 配線が指す線番 (重複なし)。 */
export function entriesOf(project: Project, wires: readonly Wire[]): WireNumberEntry[] {
  const ids = new Set(wires.map((w) => w.number).filter((n): n is string => !!n));
  return [...ids].map((id) => project.wire_numbers?.[id]).filter((e): e is WireNumberEntry => !!e);
}

/** 編集で配線が変わったシートのうち、`sheetId` のほかの名前 (シートの順)。 */
export function otherSheetNames(patch: Patch, sheets: readonly Sheet[], sheetId: string | null): string[] {
  const touched = new Set(
    patch.ops.flatMap((op) => (op.op === "entity_upserted" && op.entity.kind === "wire" ? [op.sheet_id] : [])),
  );
  return sheets.filter((s) => s.id !== sheetId && touched.has(s.id)).map((s) => s.name);
}

export interface StateChange {
  sheetId: string | null;
  wireIds: readonly string[] | null;
  from: Record<NumberState, boolean>;
  digitsOnly: boolean;
  to: NumberState;
}

/** 状態を変える線番のid。 */
export function numbersToChange(project: Project, change: StateChange): string[] {
  return entriesOf(project, targetWires(project, change.sheetId, change.wireIds))
    .filter((e) => change.from[e.state] && e.state !== change.to)
    .filter((e) => !change.digitsOnly || /^\d+$/.test(e.text))
    .map((e) => e.id);
}

export interface WireMenuItem {
  kind: "edit" | "fix" | "unfix" | "auto" | "connections";
  disabled: boolean;
  /** 状態を変える線番のid (fix・unfix)。 */
  ids: string[];
}

/** 選んだ配線の右クリックメニュー。 */
export function wireMenuItems(project: Project, wires: readonly Wire[]): WireMenuItem[] {
  const entries = entriesOf(project, wires);
  const fix = entries.filter((e) => e.state !== "issued").map((e) => e.id);
  const unfix = entries.filter((e) => e.state === "issued").map((e) => e.id);
  return [
    { kind: "edit", disabled: wires.length !== 1, ids: [] },
    { kind: "fix", disabled: !fix.length, ids: fix },
    { kind: "unfix", disabled: !unfix.length, ids: unfix },
    { kind: "auto", disabled: false, ids: [] },
    { kind: "connections", disabled: wires.length !== 1, ids: [] },
  ];
}
