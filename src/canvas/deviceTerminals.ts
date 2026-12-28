// 機器の機能の端子番号。Rust側 madake-base/src/device_function.rs の pin_labels / contact_text と同一ルール。
// 機能の割り当てはエンジンが行い、画面は配られた機器表を読むだけ。

import type { Device, Project, SymbolInstance } from "../ipc";
import { delayOf } from "./relayXref";

type DeviceFunction = NonNullable<Device["functions"]>[number];
type Devices = Project["devices"];

const RELAY_KINDS = ["coil", "contact_no", "contact_nc", "contact_co", "main_pole"];

/** シンボルid → (機能の種類, ピン番号)。ピン番号は機能の端子の並び。 */
const USES: Record<string, { kind: string; pins: string[] }> = {
  relay_coil: { kind: "coil", pins: ["A1", "A2"] },
  relay_contact_no: { kind: "contact_no", pins: ["1", "2"] },
  relay_contact_nc: { kind: "contact_nc", pins: ["1", "2"] },
  relay_contact_co: { kind: "contact_co", pins: ["11", "14", "12"] },
  contactor_3p: { kind: "main_pole", pins: ["1", "2", "3", "4", "5", "6"] },
  // タイマのコイルと限時接点 (c接点のピン番号は15・18・16)
  timer_on_coil: { kind: "coil", pins: ["A1", "A2"] },
  timer_off_coil: { kind: "coil", pins: ["A1", "A2"] },
  timer_on_contact_no: { kind: "contact_no", pins: ["1", "2"] },
  timer_off_contact_no: { kind: "contact_no", pins: ["1", "2"] },
  timer_on_contact_nc: { kind: "contact_nc", pins: ["1", "2"] },
  timer_off_contact_nc: { kind: "contact_nc", pins: ["1", "2"] },
  timer_on_contact_co: { kind: "contact_co", pins: ["15", "18", "16"] },
  timer_off_contact_co: { kind: "contact_co", pins: ["15", "18", "16"] },
};

function fits(use: { kind: string; pins: string[] }, f: DeviceFunction): boolean {
  const borrowed = (use.kind === "contact_no" || use.kind === "contact_nc") && f.kind === "contact_co";
  const count = f.kind === "contact_co" ? 3 : use.pins.length;
  return (f.kind === use.kind || borrowed) && (f.terminals?.length ?? 0) === count;
}

/** 機能の端子を1つの表記にしたもの。c接点は「共通-b-a」の順。 */
export function functionText(f: DeviceFunction): string {
  const t = f.terminals ?? [];
  return f.kind === "contact_co" && t.length === 3 ? `${t[0]}-${t[2]}-${t[1]}` : t.join("-");
}

/** 機器がリレー・電磁接触器の機能を持つか。 */
export function hasRelayFunctions(device: Device): boolean {
  return (device.functions ?? []).some((f) => RELAY_KINDS.includes(f.kind));
}

function placed(devices: Devices, inst: SymbolInstance): DeviceFunction | null {
  const use = USES[inst.symbol_id];
  const device = inst.device ? devices?.[inst.device] : undefined;
  const f = device?.functions?.find((x) => x.key === inst.function);
  // 接点は遅延の区分も合うもの
  const sameDelay = use?.kind === "coil" || use?.kind === "main_pole" || f?.delay === delayOf(inst.symbol_id);
  return use && f && fits(use, f) && sameDelay ? f : null;
}

/** ピン番号 → 端子番号。機能が無ければnull (ピン番号のまま書く)。 */
export function pinTerminals(devices: Devices, inst: SymbolInstance): Record<string, string> | null {
  const f = placed(devices, inst);
  if (!f) return null;
  const use = USES[inst.symbol_id];
  const t = f.terminals ?? [];
  const terminals =
    f.kind === "contact_co" && use.kind === "contact_no"
      ? [t[0], t[1]]
      : f.kind === "contact_co" && use.kind === "contact_nc"
        ? [t[0], t[2]]
        : t;
  return Object.fromEntries(use.pins.map((pin, i) => [pin, terminals[i]]));
}

/** 接点表に書く接点の端子。機能の無い接点はnull。 */
export function contactTerminals(devices: Devices, inst: SymbolInstance): string | null {
  const f = placed(devices, inst);
  if (!f) return null;
  if (f.kind === "contact_co" && USES[inst.symbol_id].kind !== "contact_co") {
    return Object.values(pinTerminals(devices, inst)!).join("-");
  }
  return functionText(f);
}
