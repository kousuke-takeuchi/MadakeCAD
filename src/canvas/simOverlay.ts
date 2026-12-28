
// シミュレーション結果を図面に重ねる表示の中身 (spec 2026-11-17-sim-overlay-design §2)。
// 結果 (SimOpResult.loads) から「エンティティ id → 色の段階と札」を作る純ロジック。描画は renderer.ts。

import type { EntityLoad, Sheet, SimOpResult } from "../ipc";

/** path = 「電圧降下」で選んだ負荷までの配線。 */
export type OverlayLevel = "none" | "near" | "over" | "path";

/** この負荷率から「注意」(橙)。 */
export const NEAR_RATIO = 0.8;

export interface OverlayItem {
  entityId: string;
  kind: "wire" | "component";
  level: OverlayLevel;
  /** 超過だけに付く札 (例 "71.0A / 50A")。 */
  label: string | null;
}

export function loadLevel(ratio: number | null): OverlayLevel {
  if (ratio === null || ratio < NEAR_RATIO) return "none";
  return ratio > 1 ? "over" : "near";
}

export function overLabel(l: EntityLoad): string {
  return `${(l.amps ?? 0).toFixed(1)}A / ${l.limit}A`;
}

/** 注意・超過の電線と部品 (計算の後で消えたものは除く)。 */
export function buildOverlay(result: SimOpResult, sheet: Sheet): Map<string, OverlayItem> {
  const out = new Map<string, OverlayItem>();
  for (const l of result.loads ?? []) {
    if (!(l.entity_id in sheet.entities)) continue;
    const level = loadLevel(l.ratio);
    if (level === "none") continue;
    out.set(l.entity_id, { entityId: l.entity_id, kind: l.kind, level, label: level === "over" ? overLabel(l) : null });
  }
  return out;
}

/** `wireIds` の配線を強調に足す (定格の超過と注意の色はそのまま)。 */
export function addPath(items: Map<string, OverlayItem>, wireIds: readonly string[], sheet: Sheet): Map<string, OverlayItem> {
  for (const id of wireIds) {
    if (id in sheet.entities && !items.has(id)) items.set(id, { entityId: id, kind: "wire", level: "path", label: null });
  }
  return items;
}

/** 電流の文字。0.01 A より小さい電流は小数第3位まで出し、流れていない電流と区別する。 */
export function formatAmps(amps: number): string {
  return `${amps.toFixed(amps >= 0.0005 && amps < 0.01 ? 3 : 2)} A`;
}

/** ネットの電圧の文字。計算していないネットは `none`。 */
export function formatNetVolts(n: { volts_min: number | null; volts_max: number | null }, none: string): string {
  if (n.volts_min === null || n.volts_max === null) return none;
  if (Math.abs(n.volts_max - n.volts_min) < 0.005) return `${n.volts_max.toFixed(2)} V`;
  return `${n.volts_min.toFixed(2)} 〜 ${n.volts_max.toFixed(2)} V`;
}

/** プローブ (吹き出し) の文字。電線の電圧は「始点 → 終点」、部品はピンの順に「/」で区切る。計算していない値は `none`。 */
export function formatProbe(l: EntityLoad, none: string): { amps: string; volts: string; limit: string | null; ratio: string | null } {
  const v = (x: number | null) => x?.toFixed(2) ?? none;
  const known = l.volts.some((x) => x !== null);
  const wire = l.kind === "wire" && l.volts.length === 2;
  const volts = !known ? none : wire ? l.volts.map((x) => `${v(x)} V`).join(" → ") : `${l.volts.map(v).join(" / ")} V`;
  return {
    amps: l.amps === null ? none : formatAmps(l.amps),
    volts,
    limit: l.limit === null ? null : `${l.limit} A`,
    ratio: l.ratio === null ? null : `${Math.round(l.ratio * 100)}%`,
  };
}
