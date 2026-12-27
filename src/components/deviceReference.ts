// プロパティの参照記号の状態 (画面32)。判定はエンジン (madake-base/src/device_edit.rs) と同じ規則で、
// 送る前に画面で理由を示すためのもの。
import { hasRelayFunctions } from "../canvas/deviceTerminals";
import { relayRole } from "../canvas/relayXref";
import { zoneAt } from "../canvas/xref";
import type { Device, Entity, Project, RenumberRow } from "../ipc";

type Sym = Extract<Entity, { kind: "symbol" }>;
type Message = { key: string; values: Record<string, unknown> };

/** 変更の対象。all=同じデバイスのすべてのシンボル、one=このシンボルだけ。 */
export type ReferenceScope = "all" | "one";

export interface PlacedSymbol {
  sheetNo: number;
  sheetId: string;
  symbol: Sym;
}

export interface ReferenceState {
  /** 同じデバイスのシンボルの数 (比較用のシートを除く)。 */
  count: number;
  showScope: boolean;
  hint: Message | null;
  error: Message | null;
  /** 使用中のときに示す空いている番号。 */
  suggestion: string | null;
}

export interface UsageSite {
  sheet_id: string;
  entity_id: string;
  address: string;
}

/** 整え案でないシートのシンボル。 */
export function placedSymbols(project: Project): PlacedSymbol[] {
  return project.sheets.flatMap((sheet, i) =>
    sheet.variant_of
      ? []
      : Object.values(sheet.entities).flatMap((e) => (e.kind === "symbol" ? [{ sheetNo: i + 1, sheetId: sheet.id, symbol: e }] : [])),
  );
}

/** シンボルを持つデバイス。 */
function placedDevices(project: Project, placed: PlacedSymbol[]): Device[] {
  const ids = new Set(placed.map((p) => p.symbol.device));
  return Object.values(project.devices ?? {}).filter((d) => ids.has(d.id));
}

/** 末尾の番号を分けた接頭文字。番号が無ければnull。 */
function prefixOf(reference: string): string | null {
  return /^(.*?\D)\d+$/.exec(reference.trim())?.[1] ?? null;
}

/** `current`と同じ接頭文字で、使っていない一番小さい番号。 */
export function freeReference(project: Project, current: string): string | null {
  const prefix = prefixOf(current);
  if (!prefix) return null;
  const used = new Set(placedSymbols(project).map((p) => p.symbol.reference.trim()));
  let n = 1;
  while (used.has(`${prefix}${n}`)) n++;
  return `${prefix}${n}`;
}

/** 接点の種類 (文言のキー)。 */
function contactKind(symbolId: string): "coil" | "no" | "nc" | "co" | "main" | null {
  const role = relayRole(symbolId);
  if (role === "coil") return "coil";
  if (role === "contact_no") return "no";
  if (role === "contact_nc") return "nc";
  if (role === "contact_co") return "co";
  return symbolId === "contactor_3p" ? "main" : null;
}

/** 移った先に、このシンボルを置ける空いた機能があるか (接点構成の無いデバイスは判定しない)。 */
function hasRoom(target: Device, placed: PlacedSymbol[], kind: NonNullable<ReturnType<typeof contactKind>>): boolean {
  if (!hasRelayFunctions(target)) return true;
  const taken = new Set(placed.filter((p) => p.symbol.device === target.id).map((p) => p.symbol.function));
  const fits = { coil: ["coil"], no: ["contact_no", "contact_co"], nc: ["contact_nc", "contact_co"], co: ["contact_co"], main: ["main_pole"] }[kind];
  return (target.functions ?? []).some((f) => fits.includes(f.kind) && !taken.has(f.key));
}

export function referenceState(project: Project, entity: Sym, input: string, scope: ReferenceScope): ReferenceState {
  const placed = placedSymbols(project);
  const device = entity.device ? project.devices?.[entity.device] : undefined;
  const mine = device ? placed.filter((p) => p.symbol.device === device.id) : [];
  const count = mine.length;
  const state: ReferenceState = { count, showScope: count >= 2, hint: null, error: null, suggestion: null };
  const to = input.trim();
  const from = entity.reference.trim();
  if (!device) return state;
  if (!to) return { ...state, error: { key: "deviceRef.empty", values: {} } };
  const holders = placedDevices(project, placed).filter((d) => d.tag.product === to);
  if (to === from) {
    return holders.length > 1
      ? { ...state, error: { key: "deviceRef.duplicate", values: { reference: to, count: holders.length } } }
      : state;
  }
  const other = holders.find((d) => d.id !== device.id);
  const one = scope === "one" && count >= 2;
  if (!one) {
    if (other) {
      return { ...state, error: { key: "deviceRef.used", values: { reference: to } }, suggestion: freeReference(project, to) };
    }
    if (count < 2) return state;
    const sheets = [...new Set(mine.map((p) => p.sheetNo))].sort((a, b) => a - b).join("、");
    return { ...state, hint: { key: "deviceRef.renameAll", values: { from, to, count, sheets } } };
  }
  const kind = contactKind(entity.symbol_id);
  if (other && kind && !hasRoom(other, placed, kind)) {
    return { ...state, error: { key: "deviceRef.noFree", values: { reference: to, contact: kind } } };
  }
  const key = kind === "coil" ? "deviceRef.moveCoil" : kind && kind !== "main" ? "deviceRef.moveContact" : "deviceRef.moveSymbol";
  return { ...state, hint: { key, values: { from, to, others: count - 1 } } };
}

/** デバイスの使用箇所 (シートの順、ゾーンの順)。 */
export function usageSites(project: Project, deviceId: string): UsageSite[] {
  return placedSymbols(project)
    .filter((p) => p.symbol.device === deviceId)
    .map((p) => {
      const sheet = project.sheets[p.sheetNo - 1];
      return { sheet_id: p.sheetId, entity_id: p.symbol.id, sheetNo: p.sheetNo, zone: zoneAt(sheet, p.symbol.at) };
    })
    .sort((a, b) => a.sheetNo - b.sheetNo || a.zone.localeCompare(b.zone) || a.entity_id.localeCompare(b.entity_id))
    .map((s) => ({ sheet_id: s.sheet_id, entity_id: s.entity_id, address: `/${s.sheetNo}.${s.zone}` }));
}

/** 振り直しの一覧の下の案内と、実行できるか。 */
export function renumberCaption(rows: RenumberRow[]): {
  key: string | null;
  values: Record<string, unknown>;
  error: boolean;
  canRun: boolean;
} {
  const blocked = (["empty", "fixed_conflict", "duplicate"] as const)
    .map((state) => rows.find((r) => r.state === state))
    .find((r) => !!r);
  if (blocked) {
    const key = blocked.state === "empty" ? "deviceRef.empty" : blocked.state === "duplicate" ? "renumber.duplicate" : "renumber.fixedConflict";
    return { key, values: { reference: blocked.next }, error: true, canRun: false };
  }
  const count = rows.filter((r) => r.state === "change").length;
  if (!rows.length) return { key: null, values: {}, error: false, canRun: false };
  if (!count) return { key: "renumber.noChange", values: {}, error: false, canRun: false };
  return { key: "renumber.summary", values: { total: rows.length, count }, error: false, canRun: true };
}
