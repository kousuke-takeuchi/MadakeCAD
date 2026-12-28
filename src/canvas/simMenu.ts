// シミュレーションの右クリックメニューの中身 (spec 2026-11-17-sim-cases-design §3)。
// 右クリックした電線・部品と、選んでいる計算ケースから、出す項目を決める純ロジック。

import type { Point, Project, Sheet, SimCase, SimFault, SymbolDef, SymbolInstance } from "../ipc";
import { pinTerminals } from "./deviceTerminals";
import { relayRole } from "./relayXref";
import { shownReference } from "./deviceTag";
import { throughPinKey, transformLocal } from "./dynamicSymbol";

export type SimMenuItem =
  | { kind: "short_wire"; wireId: string }
  | { kind: "open_wire"; wireId: string }
  | { kind: "short_pin"; entityId: string; pin: string; /** 図面に印字した端子番号 (ピン番号と同じなら省く) */ label?: string }
  | { kind: "operate"; reference: string }
  | { kind: "release"; reference: string }
  | { kind: "open_switch"; reference: string }
  | { kind: "close_switch"; reference: string }
  | { kind: "remove"; fault: SimFault };

/** マウスに一番近いピンの番号 (ピンが無ければ null)。 */
export function nearestPin(inst: SymbolInstance, def: SymbolDef, world: Point): string | null {
  let best: string | null = null;
  let bestDist = Infinity;
  for (const pin of def.pins) {
    const p = transformLocal(pin.at, inst);
    const d = Math.hypot(p.x - world.x, p.y - world.y);
    if (d < bestDist) {
      best = throughPinKey(inst, def, pin.number);
      bestDist = d;
    }
  }
  return best;
}

/** 故障がその電線・部品を指すか。 */
function faultOn(f: SimFault, id: string): boolean {
  if (f.kind === "open") return f.wire_id === id;
  return "wire_id" in f.target ? f.target.wire_id === id : f.target.entity_id === id;
}

/** 操作や開路で回路が変わる部品か。コイルとコネクタ接点 (貫通) は切り替えない。 */
function isSwitchable(def: SymbolDef): boolean {
  if (def.through || relayRole(def.id) === "coil") return false;
  const role = def.sim?.role;
  if (role === "conductor" || role === "fuse") return true;
  if (!role && ["switch", "protection", "relay"].includes(def.category)) return true;
  return def.id.includes("contact");
}

/** 操作すると接点が切り替わる部品か。ヒューズと遮断器は常に閉じているので、開路だけを選べる。 */
function isOperable(def: SymbolDef): boolean {
  const role = def.sim?.role;
  if (role === "fuse" || def.id === "fuse") return false;
  return !(!role && def.category === "protection");
}

/** サーマルリレーのヒータ。操作すると、同じ参照記号の接点が動作した状態になる。 */
const OVERLOAD_HEATER = "thermal_overload_3p";

/** ヒータ`heater`のサーマルリレーに、操作で切り替わる接点が描いてあるか。 */
function hasOverloadContact(heater: SymbolInstance, sheet: Sheet, project?: Project | null): boolean {
  return (project?.sheets.length ? project.sheets : [sheet]).some((s) =>
    Object.values(s.entities).some(
      (e) =>
        e.kind === "symbol" &&
        e.symbol_id.startsWith("thermal_overload_contact_") &&
        (heater.device ? e.device === heater.device : e.reference === heater.reference),
    ),
  );
}

/** 右クリックで出す項目。電線・部品以外や何も無い所では空。 */
export function simMenuItems(
  hitId: string | null,
  sheet: Sheet,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
  world: Point,
  simCase: SimCase | null,
  project?: Project | null,
): SimMenuItem[] {
  if (!hitId) return [];
  const e = sheet.entities[hitId];
  if (!e) return [];
  const removes: SimMenuItem[] = (simCase?.faults ?? []).filter((f) => faultOn(f, hitId)).map((fault) => ({ kind: "remove", fault }));
  if (e.kind === "wire") {
    return [{ kind: "short_wire", wireId: hitId }, { kind: "open_wire", wireId: hitId }, ...removes];
  }
  if (e.kind === "symbol") {
    const def = resolve(e);
    const pin = def ? nearestPin(e, def, world) : null;
    const label = pin ? pinTerminals(project?.devices, e)?.[pin] : undefined;
    const items: SimMenuItem[] = pin
      ? [{ kind: "short_pin", entityId: hitId, pin, ...(label && label !== pin ? { label } : {}) }]
      : [];
    if (def && e.reference && isSwitchable(def)) {
      const reference = shownReference(project, e);
      const operated = simCase?.operated?.includes(reference) ?? false;
      // すでに操作指定がある部品は、種類によらず解除できる
      const operable = isOperable(def) || (def.id === OVERLOAD_HEATER && hasOverloadContact(e, sheet, project));
      if (operated || operable) items.push({ kind: operated ? "release" : "operate", reference });
      items.push({ kind: simCase?.open_switches.includes(reference) ? "close_switch" : "open_switch", reference });
    }
    return [...items, ...removes];
  }
  return [];
}
