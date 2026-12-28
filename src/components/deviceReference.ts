// プロパティの参照記号の状態 (画面32)。判定はエンジン (madake-base/src/device_edit.rs) と同じ規則で、
// 送る前に画面で理由を示すためのもの。
import { hasRelayFunctions } from "../canvas/deviceTerminals";
import { isBlockView } from "../canvas/dynamicSymbol";
import { designation } from "../canvas/deviceTag";
import { CONTACT_CONFIG_ATTR, delayOf, relayRole } from "../canvas/relayXref";
import { zoneAt } from "../canvas/xref";
import type { Command, Device, Entity, Project, RenumberRow, Sheet } from "../ipc";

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

/** 参照記号の欄の値 (機能と位置を除いた参照記号)。デバイスの無いシンボルは図面の文字。 */
export function productOf(project: Project | null | undefined, symbol: Sym): string {
  return ((symbol.device ? project?.devices?.[symbol.device]?.tag.product : undefined) ?? symbol.reference).trim();
}

/** 機能と位置の入力値。 */
export interface Aspects {
  function: string;
  location: string;
}

/** 機能と位置に入力できない記号を含む。 */
export function invalidAspect(value: string): boolean {
  return /[=+-]/.test(value);
}

/** 選択した部品のシンボルの数と、そのデバイス (ケーブルを除く)。 */
export function selectedDevices(project: Project | null, sheet: Sheet | null | undefined, selection: Set<string>) {
  if (!project || !sheet || selection.size < 2) return { symbols: 0, devices: [] as Device[] };
  const symbols = [...selection].flatMap((id) => {
    const e = sheet.entities[id];
    return e?.kind === "symbol" && e.device && project.devices?.[e.device] ? [e.device] : [];
  });
  return { symbols: symbols.length, devices: [...new Set(symbols)].map((id) => project.devices![id]) };
}

/** 入力した欄 (空でないもの) だけを、各デバイスへ適用するコマンド。 */
export function aspectCommands(devices: Device[], input: Aspects): Command[] {
  const fn = input.function.trim();
  const location = input.location.trim();
  return devices.flatMap((d): Command[] => {
    const tag = { ...d.tag, ...(fn ? { function: fn } : {}), ...(location ? { location } : {}) };
    const same = (d.tag.function ?? "") === (tag.function ?? "") && (d.tag.location ?? "") === (tag.location ?? "");
    return same ? [] : [{ type: "update_device", id: d.id, tag }];
  });
}

/** 末尾の番号を分けた接頭文字。番号が無ければnull。 */
function prefixOf(reference: string): string | null {
  return /^(.*?\D)\d+$/.exec(reference.trim())?.[1] ?? null;
}

/** `current`と同じ接頭文字で、使っていない一番小さい番号。 */
export function freeReference(project: Project, current: string): string | null {
  const prefix = prefixOf(current);
  if (!prefix) return null;
  const used = new Set(placedSymbols(project).map((p) => productOf(project, p.symbol)));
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
function hasRoom(target: Device, placed: PlacedSymbol[], kind: NonNullable<ReturnType<typeof contactKind>>, symbolId: string): boolean {
  if (!hasRelayFunctions(target)) return true;
  const taken = new Set(placed.filter((p) => p.symbol.device === target.id).map((p) => p.symbol.function));
  const fits = { coil: ["coil"], no: ["contact_no", "contact_co"], nc: ["contact_nc", "contact_co"], co: ["contact_co"], main: ["main_pole"] }[kind];
  // 接点は遅延の区分も合うもの
  const delay = (f: { delay?: string }) => kind === "coil" || kind === "main" || f.delay === delayOf(symbolId);
  return (target.functions ?? []).some((f) => fits.includes(f.kind) && delay(f) && !taken.has(f.key));
}

/** 別のシンボルで描く接点を持つ本体 (遮断器、サーマルリレーのヒータ)。 */
const BREAKERS = ["breaker_1p", "breaker_2p", "breaker_3p", "thermal_overload_3p"];
const OVERLOAD_CONTACTS = ["thermal_overload_contact_nc", "thermal_overload_contact_no"];
const PUSH_BUTTONS = ["pushbutton_no", "pushbutton_nc", "emergency_stop"];
const MATE_HALVES = ["connector_plug", "connector_socket"];

/** 1つのデバイスを分けて描けるシンボルの組か (エンジンの分け合いの規則のうち、画面から選べるもの)。 */
function canShare(symbols: Sym[]): boolean {
  const all = (test: (s: Sym) => boolean) => symbols.every(test);
  const breakers = symbols.filter((s) => BREAKERS.includes(s.symbol_id)).length;
  const coils = symbols.filter((s) => relayRole(s.symbol_id) === "coil").length;
  if (all((s) => BREAKERS.includes(s.symbol_id) || OVERLOAD_CONTACTS.includes(s.symbol_id) || contactKind(s.symbol_id) !== null)) {
    if (breakers) return breakers === 1 && coils === 0 && !symbols.some((s) => s.symbol_id === "contactor_3p");
    return coils <= 1;
  }
  if (all((s) => PUSH_BUTTONS.includes(s.symbol_id))) return symbols.some((s) => !!s.attrs?.[CONTACT_CONFIG_ATTR]?.trim());
  return (
    all((s) => MATE_HALVES.includes(s.symbol_id)) || all(isBlockView) || all((s) => s.symbol_id === "connector_contact")
  );
}

/** デバイスの機能と位置。 */
export function placeOf(device: Device | undefined): Aspects {
  return { function: device?.tag.function ?? "", location: device?.tag.location ?? "" };
}

function samePlace(a: Aspects, b: Aspects): boolean {
  return a.function === b.function && a.location === b.location;
}

/** 機能と位置の入力値 (省略は、いまの値)。 */
function enteredPlace(device: Device | undefined, aspects: Aspects | undefined): Aspects {
  return aspects ? { function: aspects.function.trim(), location: aspects.location.trim() } : placeOf(device);
}

/**
 * 参照記号`reference`のシンボルを移す先のデバイス。機能か位置を入力していればそのデバイスだけ、入力していなければ
 * いまと同じ機能と位置、どちらも無いデバイス、1台だけのときのそのデバイスの順 (エンジンの規則と同じ)。
 */
export function targetDevice(project: Project, entity: Sym, reference: string, aspects?: Aspects): Device | undefined {
  const own = entity.device ? project.devices?.[entity.device] : undefined;
  const holders = placedDevices(project, placedSymbols(project)).filter(
    (d) => d.id !== own?.id && d.kind !== "cable" && d.tag.product === reference.trim(),
  );
  const at = (place: Aspects) => holders.find((d) => samePlace(placeOf(d), place));
  const place = enteredPlace(own, aspects);
  if (!samePlace(place, placeOf(own))) return at(place);
  return at(place) ?? at({ function: "", location: "" }) ?? (holders.length === 1 ? holders[0] : undefined);
}

/**
 * 1個だけのシンボルを、使用中の参照記号のデバイスへ移すか。配置した接点の参照記号をコイルと同じにする操作で、
 * 移っても元のデバイスには何も残らないので、「変更の対象」を選ばなくてもよい。
 */
export function joinsDevice(project: Project, entity: Sym, reference: string, aspects?: Aspects): boolean {
  const to = reference.trim();
  const own = entity.device ? project.devices?.[entity.device] : undefined;
  if (!to || !entity.device) return false;
  if (to === productOf(project, entity) && samePlace(enteredPlace(own, aspects), placeOf(own))) return false;
  const placed = placedSymbols(project);
  if (placed.filter((p) => p.symbol.device === entity.device).length !== 1) return false;
  const target = targetDevice(project, entity, to, aspects);
  const others = target ? placed.filter((p) => p.symbol.device === target.id).map((p) => p.symbol) : [];
  return others.length > 0 && canShare([entity, ...others]);
}

export function referenceState(
  project: Project,
  entity: Sym,
  input: string,
  scope: ReferenceScope,
  aspects?: Aspects,
): ReferenceState {
  const placed = placedSymbols(project);
  const device = entity.device ? project.devices?.[entity.device] : undefined;
  const mine = device ? placed.filter((p) => p.symbol.device === device.id) : [];
  const count = mine.length;
  const state: ReferenceState = { count, showScope: count >= 2, hint: null, error: null, suggestion: null };
  const to = input.trim();
  const from = productOf(project, entity);
  if (!device) return state;
  if (!to) return { ...state, error: { key: "deviceRef.empty", values: {} } };
  const place = enteredPlace(device, aspects);
  const moved = !samePlace(place, placeOf(device));
  // 同じ参照記号でも、機能か位置が違えば別のデバイスとして使える
  const holders = placedDevices(project, placed).filter((d) => d.tag.product === to && samePlace(placeOf(d), place));
  if (to === from && !moved) {
    return holders.length > 1
      ? { ...state, error: { key: "deviceRef.duplicate", values: { reference: to, count: holders.length } } }
      : state;
  }
  const one = (scope === "one" && count >= 2) || joinsDevice(project, entity, to, aspects);
  if (!one) {
    if (holders.some((d) => d.id !== device.id)) {
      if (place.function || place.location || to === from) {
        return { ...state, error: { key: "deviceAspects.duplicate", values: { name: designation({ ...place, product: to }) } } };
      }
      return { ...state, error: { key: "deviceRef.used", values: { reference: to } }, suggestion: freeReference(project, to) };
    }
    if (count < 2 || to === from) return state;
    const sheets = [...new Set(mine.map((p) => p.sheetNo))].sort((a, b) => a - b).join("、");
    return { ...state, hint: { key: "deviceRef.renameAll", values: { from, to, count, sheets } } };
  }
  const other = targetDevice(project, entity, to, aspects);
  // 機能か位置のある移り先は、図面の表示が同じでも区別できる名前で示す
  const goal = other ? placeOf(other) : place;
  const name = goal.function || goal.location ? designation({ ...goal, product: to }) : to;
  const kind = contactKind(entity.symbol_id);
  if (other && kind && !hasRoom(other, placed, kind, entity.symbol_id)) {
    return { ...state, error: { key: "deviceRef.noFree", values: { reference: name, contact: kind } } };
  }
  // コイルは1台に1個だけ
  const target = other && placed.filter((p) => p.symbol.device === other.id);
  if (kind === "coil" && target?.some((p) => relayRole(p.symbol.symbol_id) === "coil")) {
    return { ...state, error: { key: "deviceRef.used", values: { reference: name } }, suggestion: freeReference(project, to) };
  }
  const key = kind === "coil" ? "deviceRef.moveCoil" : kind && kind !== "main" ? "deviceRef.moveContact" : "deviceRef.moveSymbol";
  // 元のデバイスにほかのシンボルが無ければ、移すことだけを案内する
  if (count < 2) return { ...state, hint: { key: `${key}Alone`, values: { to: name } } };
  return { ...state, hint: { key, values: { from, to: name, others: count - 1 } } };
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
