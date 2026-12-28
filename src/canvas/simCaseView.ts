// 計算ケースを画面に出すための純ロジック (spec 2026-11-17-sim-cases-design §3)。
// 選んだ部品で編集できる値の並びと、図面に描く故障の印の位置。

import type { Point, RatingValue, Sheet, SimCase, SymbolDef, SymbolInstance } from "../ipc";
import { transformLocal } from "./dynamicSymbol";
import { relayRole } from "./relayXref";

const ROLE_ATTRIBUTES: Record<string, string[]> = {
  source: ["voltage", "r_int_ohm", "i_max_a"],
  load: ["current_a", "v_min"],
  fuse: ["rating_a"],
  converter: ["v_out", "eta", "i_out_a", "i_limit_a", "v_in_min"],
};

/** 定義の役割。同梱シンボルは役割を持たないので、id と分類から補う。 */
export function effectiveRole(def: SymbolDef): string | undefined {
  if (def.sim) return def.sim.role;
  if (def.id === "battery") return "source";
  if (def.id === "fuse") return "fuse";
  // 6端子の三相電動機は計算しない
  if (def.id === "motor_3ph_6t") return undefined;
  if (def.category === "output" || relayRole(def.id) === "coil" || def.id === "led") return "load";
  return undefined;
}

/** 部品の役割に関係する属性 (最後に必ずピン定格)。 */
export function roleAttributes(def: SymbolDef | undefined): string[] {
  const role = def ? effectiveRole(def) : undefined;
  return [...(role ? ROLE_ATTRIBUTES[role] ?? [] : []), "pin_rating_a"];
}

/**
 * 値の欄に出す表示名のi18nキー。プロパティパネルの「電気特性」の同じ項目の名前を使う。
 * ピン定格は電気特性に無いので、超過の種類の名前を使う。
 */
export function attributeLabelKey(def: SymbolDef | undefined, attr: string): string {
  if (attr === "pin_rating_a") return "simulation.limitKinds.pin_rating";
  const coil = !!def && relayRole(def.id) === "coil";
  const field = attr === "voltage" ? "nominal_v" : attr === "current_a" ? (coil ? "coil_a" : "rated_a") : attr === "rating_a" ? "rated_a" : attr;
  return `electrical.field.${field}`;
}

/** 属性と同じ値を表す、電気特性の項目 (Rust側 electrical::check_attr)。書いていない属性は同じ名前の項目。 */
const ATTRIBUTE_FIELDS: Record<string, string[]> = {
  voltage: ["nominal_v"],
  current_a: ["coil_a", "rated_a"],
  rating_a: ["rated_a"],
};

/** 図面の値。計算と同じ順に、属性、機器の入力値、部品DBの値から読む。どれもなければ null。 */
export function drawingValue(
  attrs: Record<string, string>,
  inputs: Record<string, RatingValue> | undefined,
  attr: string,
): string | null {
  if (attrs[attr]?.trim()) return attrs[attr];
  let part: Record<string, RatingValue> = {};
  try {
    part = JSON.parse(attrs.part_ratings ?? "{}") ?? {};
  } catch {
    // 読み取れない定格は、ないものとして扱う (計算も同じ)
  }
  for (const source of [inputs ?? {}, part]) {
    for (const field of ATTRIBUTE_FIELDS[attr] ?? [attr]) {
      if (source[field] !== undefined) return String(source[field]);
    }
  }
  return null;
}

/** 電線の長さの半分の所。 */
function halfway(points: Point[]): Point {
  const lens = points.slice(1).map((p, i) => Math.hypot(p.x - points[i].x, p.y - points[i].y));
  let rest = lens.reduce((a, b) => a + b, 0) / 2;
  for (let i = 0; i < lens.length; i += 1) {
    if (rest <= lens[i] && lens[i] > 0) {
      const t = rest / lens[i];
      return { x: points[i].x + (points[i + 1].x - points[i].x) * t, y: points[i].y + (points[i + 1].y - points[i].y) * t };
    }
    rest -= lens[i];
  }
  return points[points.length - 1];
}

/** 故障の印 (短絡 = 電線の始点かピン、断線 = 電線の長さの半分)。対象が無いものは飛ばす。 */
export function faultPoints(
  simCase: SimCase | null,
  sheet: Sheet,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
): { kind: "short" | "open"; at: Point }[] {
  const out: { kind: "short" | "open"; at: Point }[] = [];
  for (const f of simCase?.faults ?? []) {
    if (f.kind === "open") {
      const w = sheet.entities[f.wire_id];
      if (w && w.kind === "wire" && w.points.length >= 2) out.push({ kind: "open", at: halfway(w.points) });
    } else if ("wire_id" in f.target) {
      const w = sheet.entities[f.target.wire_id];
      if (w && w.kind === "wire" && w.points.length) out.push({ kind: "short", at: w.points[0] });
    } else {
      const target = f.target;
      const s = sheet.entities[target.entity_id];
      if (!s || s.kind !== "symbol") continue;
      const pin = resolve(s)?.pins.find((p) => p.number.trim() === target.pin.trim());
      if (pin) out.push({ kind: "short", at: transformLocal(pin.at, s) });
    }
  }
  return out;
}
