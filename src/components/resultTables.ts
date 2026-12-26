// 下部パネルの表を組み立てる純ロジック。検証結果の「シート・位置」と、シミュレーションの部品ごとの行。
// 値と判定の材料はバックエンドが返し、ここでは並べるだけにする。

import type { Diagnostic, Entity, Project, SimDevice, SimFinding, SimOpResult } from "../ipc";
import { entityBounds } from "../canvas/leader";
import { wireAnchor } from "../canvas/surfer";
import { zoneAt } from "../canvas/xref";
import { isUnevaluated } from "../stores/severity";

/** 位置の欄に並べる数の上限。 */
const MAX_PLACES = 2;

function anchorOf(entity: Entity): { x: number; y: number } | null {
  if (entity.kind === "wire") return wireAnchor(entity.points);
  if ("at" in entity && typeof entity.at === "object") return entity.at;
  return entityBounds(entity, new Map())?.min ?? null;
}

/** 指摘の対象の場所 (例「2 · C2」)。対象が無ければ null。 */
export function diagnosticPlace(d: Diagnostic, project: Project | null): string | null {
  const places = new Set<string>();
  for (const id of d.entity_ids) {
    const index = project?.sheets.findIndex((s) => id in s.entities) ?? -1;
    if (index < 0) continue;
    const sheet = project!.sheets[index];
    const at = anchorOf(sheet.entities[id]);
    if (at) places.add(`${index + 1} · ${zoneAt(sheet, at)}`);
  }
  if (!places.size) return null;
  const list = [...places];
  return list.slice(0, MAX_PLACES).join(" / ") + (list.length > MAX_PLACES ? " …" : "");
}

/** `sheetId` のシートの指摘と、そのシートに対象がある指摘。null はすべて。 */
export function onSheet(diagnostics: readonly Diagnostic[], sheetId: string | null, project: Project | null): Diagnostic[] {
  if (sheetId === null) return [...diagnostics];
  const entities = project?.sheets.find((s) => s.id === sheetId)?.entities ?? {};
  return diagnostics.filter((d) => d.sheet_id === sheetId || d.entity_ids.some((id) => id in entities));
}

export type Judgement = "over" | "error" | "warning" | "unevaluated" | "info" | "ok";
export const JUDGEMENT_FILTERS: readonly Exclude<Judgement, "ok">[] = ["over", "error", "warning", "info", "unevaluated"];

export interface SimRow {
  key: string;
  entity_ids: string[];
  reference: string;
  volts: number | null;
  amps: number | null;
  rating: number | null;
  ratingUnit: "A" | "V" | null;
  judgement: Judgement;
  findings: SimFinding[];
  /** 定格を判定していない理由。 */
  reason: SimDevice["unjudged"];
}

/** 定格を超えた指摘。 */
const OVER_CODES = new Set([
  "sim.fuse_rating",
  "sim.pin_rating",
  "sim.source_overload",
  "sim.converter_overload",
  "sim.wire_ampacity",
]);
/** 部品ではなく回路の状態の指摘 (部品の行にまとめない)。 */
const OWN_ROW_CODES = new Set(["sim.contacts_unstable"]);

function judge(findings: SimFinding[], unjudged: boolean): Judgement {
  if (findings.some((f) => OVER_CODES.has(f.code))) return "over";
  const judged = findings.filter((f) => !isUnevaluated(f.code));
  if (judged.some((f) => f.severity === "error")) return "error";
  if (judged.some((f) => f.severity === "warning")) return "warning";
  if (unjudged || judged.length < findings.length) return "unevaluated";
  return judged.length ? "info" : "ok";
}

/** 部品ごとの行と、部品の行にまとめられない指摘 (電線など) の行。 */
export function simRows(result: SimOpResult): SimRow[] {
  const findings = result.findings ?? [];
  const used = new Set<SimFinding>();
  const rows: SimRow[] = (result.devices ?? []).map((d) => {
    const own = findings.filter((f) => !OWN_ROW_CODES.has(f.code) && f.entity_ids[0] === d.entity_id);
    for (const f of own) used.add(f);
    // 理由が無くても、定格が無ければ合格にしない
    const reason = d.unjudged ?? (d.rating === null ? "no_rating" : null);
    return {
      key: d.entity_id,
      entity_ids: [d.entity_id],
      reference: d.reference,
      volts: d.volts,
      amps: d.amps,
      rating: d.rating,
      ratingUnit: d.rating_unit,
      judgement: judge(own, reason !== null),
      findings: own,
      reason,
    };
  });
  findings.forEach((f, i) => {
    if (used.has(f)) return;
    // 電線とケーブルの指摘は電流 (A) を持つ。限度が無いもの (判定していない) は定格を出さない
    const wire = f.code.startsWith("sim.wire_");
    rows.push({
      key: `${f.code}:${i}`,
      entity_ids: f.entity_ids,
      reference: f.reference,
      volts: null,
      amps: wire ? f.value : null,
      rating: wire && f.limit > 0 ? f.limit : null,
      ratingUnit: wire && f.limit > 0 ? "A" : null,
      judgement: judge([f], false),
      findings: [f],
      reason: null,
    });
  });
  return rows;
}
