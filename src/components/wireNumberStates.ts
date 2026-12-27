// 線番の状態の一括変更と、配線の右クリックメニューの対象を決める (画面33)。
import type { Entity, Patch, Project, Sheet, Wire, WireNumberEntry, WireNumberGroup } from "../ipc";

export type NumberState = WireNumberEntry["state"];

/** `sheetId` のシート (null は整えの複製を除く全シート) の配線。`wireIds` があればその配線だけ。 */
function targetWires(project: Project, sheetId: string | null, wireIds: readonly string[] | null): Wire[] {
  const sheets = project.sheets.filter((s) => (sheetId ? s.id === sheetId : !s.variant_of));
  const picked = wireIds ? new Set(wireIds) : null;
  return sheets
    .flatMap((s) => Object.values(s.entities))
    .filter((e): e is Extract<Entity, { kind: "wire" }> => e.kind === "wire" && (!picked || picked.has(e.id)));
}

/** 配線の線番 (重複なし)。`groups`は表示中のシートの線番で、接続ごとの線番を調べるのに使う。 */
export function entriesOf(project: Project, wires: readonly Wire[], groups: readonly WireNumberGroup[] = []): WireNumberEntry[] {
  const picked = new Set(wires.map((w) => w.id));
  const placed = groups.filter((g) => g.wire_ids.some((id) => picked.has(id))).map((g) => g.number_id);
  const ids = new Set([...wires.map((w) => w.number), ...placed].filter((n): n is string => !!n));
  return [...ids].map((id) => project.wire_numbers?.[id]).filter((e): e is WireNumberEntry => !!e);
}

/** 接続ごとの線番のid。`sheetId`があれば、そのシートの端子の接続だけ。 */
function connectionNumbers(project: Project, sheetId: string | null): string[] {
  const here = sheetId ? project.sheets.find((s) => s.id === sheetId)?.entities : null;
  return (project.connection_data ?? [])
    .filter((e) => !sheetId || here?.[e.key.a.entity] || here?.[e.key.b.entity])
    .flatMap((e) => e.data.number ?? []);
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
export function numbersToChange(project: Project, change: StateChange, groups: readonly WireNumberGroup[] = []): string[] {
  const entries = entriesOf(project, targetWires(project, change.sheetId, change.wireIds), change.wireIds ? groups : []);
  const known = new Set(entries.map((e) => e.id));
  const more = change.wireIds ? [] : connectionNumbers(project, change.sheetId).filter((id) => !known.has(id));
  return [...entries, ...[...new Set(more)].flatMap((id) => project.wire_numbers?.[id] ?? [])]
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
export function wireMenuItems(project: Project, wires: readonly Wire[], groups: readonly WireNumberGroup[] = []): WireMenuItem[] {
  const entries = entriesOf(project, wires, groups);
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
