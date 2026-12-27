// 下部パネルの表を組み立てる純ロジック。検証結果の「シート・位置」と、シミュレーションの部品ごとの行。
// 値と判定の材料はバックエンドが返し、ここでは並べるだけにする。

import type { Diagnostic, Entity, Project, SimDevice, SimFinding, SimOpResult } from "../ipc";
import { entityBounds } from "../canvas/leader";
import { wireAnchor } from "../canvas/surfer";
import { zoneAt } from "../canvas/xref";
import { classOf, isUnevaluated, type FindingClass } from "../stores/severity";

/** 位置の欄に並べる数の上限。 */
const MAX_PLACES = 2;

function anchorOf(entity: Entity): { x: number; y: number } | null {
  if (entity.kind === "wire") return wireAnchor(entity.points);
  if ("at" in entity && typeof entity.at === "object") return entity.at;
  return entityBounds(entity, new Map())?.min ?? null;
}

/** 対象を持つシートの番号 (0始まり)。同じ id が複数のシートにあれば、指摘のシートを優先する。 */
function sheetIndexOf(id: string, d: Diagnostic, project: Project): number {
  const own = project.sheets.findIndex((s) => s.id === d.sheet_id);
  return own >= 0 && id in project.sheets[own].entities ? own : project.sheets.findIndex((s) => id in s.entities);
}

/** 指摘の対象の場所 (例「2 · C2」)。対象の無い指摘は null。対象がもう無ければシートの番号だけ。 */
export function diagnosticPlace(d: Diagnostic, project: Project | null): string | null {
  if (!project || !d.entity_ids.length) return null;
  const places = new Set<string>();
  for (const id of d.entity_ids) {
    const index = sheetIndexOf(id, d, project);
    if (index < 0) continue;
    const sheet = project.sheets[index];
    const at = anchorOf(sheet.entities[id]);
    if (at) places.add(`${index + 1} · ${zoneAt(sheet, at)}`);
    if (places.size > MAX_PLACES) break;
  }
  if (!places.size) {
    const own = project.sheets.findIndex((s) => s.id === d.sheet_id);
    return own < 0 ? null : `${own + 1}`;
  }
  const list = [...places];
  return list.slice(0, MAX_PLACES).join(" / ") + (list.length > MAX_PLACES ? " …" : "");
}

/** 検証結果の1行。場所は検証したときの図面で決め、あとの編集では変えない。 */
export interface FindingRow {
  diagnostic: Diagnostic;
  severity: Diagnostic["severity"];
  code: string;
  place: string | null;
  /** 指摘のシートと、対象があるシート。対象の無い指摘 (図面全体) は空。 */
  sheetIds: string[];
  sheetNames: string;
}

/** 重さの順: 直すもの、判定できなかったもの、お知らせ。 */
const CLASS_ORDER: Record<FindingClass, number> = { error: 0, warning: 1, unevaluated: 2, info: 3 };

/** 検証結果の行。問題を先に、未評価をその次に並べる (同じ区分の中は本体の順)。 */
export function findingRows(diagnostics: readonly Diagnostic[], project: Project | null): FindingRow[] {
  const rows = diagnostics.map((d): FindingRow => {
    const ids = new Set<string>();
    if (d.entity_ids.length) {
      ids.add(d.sheet_id);
      for (const id of project ? d.entity_ids : []) {
        const index = sheetIndexOf(id, d, project!);
        if (index >= 0) ids.add(project!.sheets[index].id);
      }
    }
    const names = [...ids].map((id) => project?.sheets.find((s) => s.id === id)?.name ?? "").filter(Boolean);
    return { diagnostic: d, severity: d.severity, code: d.code, place: diagnosticPlace(d, project), sheetIds: [...ids], sheetNames: names.join(" / ") };
  });
  return rows.sort((a, b) => CLASS_ORDER[classOf(a)] - CLASS_ORDER[classOf(b)]);
}

/** `sheetId` のシートに関わる行。図面全体の指摘はどのシートでも残す。null はすべて。 */
export function onSheet(rows: readonly FindingRow[], sheetId: string | null): FindingRow[] {
  return rows.filter((r) => sheetId === null || !r.sheetIds.length || r.sheetIds.includes(sheetId));
}

/** 行を押したときに開くシート。絞り込んだシートに対象があればそのシート。移る先が無ければ null。 */
export function sheetToOpen(row: FindingRow, filter: string | null, project: Project | null): string | null {
  if (!row.sheetIds.length) return null;
  const id = filter !== null && row.sheetIds.includes(filter) ? filter : row.diagnostic.sheet_id;
  return project?.sheets.some((s) => s.id === id) ? id : null;
}

/** 行を押したときに開く画面 (画面35)。`orphans` = 接続がなくなったデータの削除、`order` = 接続順の編集。 */
export type FindingDialog = "orphans" | "order" | null;

/** 行を押したときの動作。接続がなくなったデータは図面上に対象がないので、シートを開かずに確認の画面を開く。 */
export function findingAction(row: FindingRow, filter: string | null, project: Project | null): { dialog: FindingDialog; sheetId: string | null } {
  if (row.diagnostic.code === "conn.data_orphaned") return { dialog: "orphans", sheetId: null };
  const sheetId = sheetToOpen(row, filter, project);
  return { dialog: row.diagnostic.code === "conn.sequence_stale" && sheetId ? "order" : null, sheetId };
}

export type Judgement = "over" | "error" | "warning" | "unevaluated" | "info" | "ok";
export const JUDGEMENT_FILTERS: readonly Exclude<Judgement, "ok">[] = ["over", "error", "warning", "info", "unevaluated"];

export interface SimRow {
  key: string;
  entity_ids: string[];
  reference: string;
  /** 部品のシンボル (電線とケーブルの行では空)。 */
  symbolId: string;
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

/** 並べる順: 直すもの、判定していないもの、お知らせ、定格内。 */
const JUDGEMENT_ORDER: Record<Judgement, number> = { error: 0, over: 1, warning: 2, unevaluated: 3, info: 4, ok: 5 };
function rowOrder(r: SimRow): number {
  return r.findings.some((f) => f.severity === "error") ? 0 : JUDGEMENT_ORDER[r.judgement];
}

/** 部品ごとの行と、部品の行にまとめられない指摘 (電線など) の行。問題を先に並べる。 */
export function simRows(result: SimOpResult): SimRow[] {
  const findings = result.findings ?? [];
  const used = new Set<SimFinding>();
  const byPart = new Map<string, SimFinding[]>();
  for (const f of findings) {
    const id = f.entity_ids[0];
    if (id === undefined || OWN_ROW_CODES.has(f.code)) continue;
    const list = byPart.get(id);
    if (list) list.push(f);
    else byPart.set(id, [f]);
  }
  const rows: SimRow[] = (result.devices ?? []).map((d) => {
    const own = byPart.get(d.entity_id) ?? [];
    for (const f of own) used.add(f);
    // 理由が無くても、定格が無ければ合格にしない
    const reason = d.unjudged ?? (d.rating === null ? "no_rating" : null);
    return {
      key: d.entity_id,
      entity_ids: [d.entity_id],
      reference: d.reference,
      symbolId: d.symbol_id,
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
      symbolId: "",
      volts: null,
      amps: wire ? f.value : null,
      rating: wire && f.limit > 0 ? f.limit : null,
      ratingUnit: wire && f.limit > 0 ? "A" : null,
      judgement: judge([f], false),
      findings: [f],
      reason: null,
    });
  });
  return rows.sort((a, b) => rowOrder(a) - rowOrder(b));
}

/** 電流が分からない負荷の数。電源やヒューズの電流は、その負荷の分を含まない。 */
export function unknownLoadCount(rows: readonly SimRow[]): number {
  return rows.filter((r) => r.reason === "no_current").length;
}

/** 行に添える、判定していない理由。指摘がすでに述べていれば null。 */
export function shownReason(r: SimRow): SimRow["reason"] {
  return r.findings.some((f) => isUnevaluated(f.code) || f.code === "sim.unreadable_value") ? null : r.reason;
}

/** 未評価の行をまとめる単位。理由か、指摘のコード。 */
export interface UnevaluatedGroup {
  key: string;
  reason: SimRow["reason"];
  code: string | null;
  count: number;
  open: boolean;
}
export type TableItem = { key: string; row: SimRow; group?: undefined } | { key: string; group: UnevaluatedGroup; row?: undefined };

/** この数までの未評価は、まとめずに1行ずつ出す。 */
export const GROUP_ABOVE = 3;
const REASON_ORDER = ["no_current", "not_in_circuit", "no_rating", "open"];

/** 表に出す行。同じ理由の未評価が多いときは、件数と理由の見出しにまとめ、`opened` のものだけを開く。 */
export function tableItems(rows: readonly SimRow[], opened: ReadonlySet<string>): TableItem[] {
  const groups = new Map<string, SimRow[]>();
  for (const r of rows) {
    if (r.judgement !== "unevaluated") continue;
    const key = r.reason ?? r.findings[0]?.code ?? "";
    const list = groups.get(key);
    if (list) list.push(r);
    else groups.set(key, [r]);
  }
  const rank = (key: string) => (REASON_ORDER.includes(key) ? REASON_ORDER.indexOf(key) : REASON_ORDER.length);
  const unevaluated: TableItem[] = [];
  for (const [key, list] of [...groups].sort((a, b) => rank(a[0]) - rank(b[0]))) {
    const open = list.length <= GROUP_ABOVE || opened.has(key);
    if (list.length > GROUP_ABOVE) {
      const { reason, findings } = list[0];
      unevaluated.push({ key: `group:${key}`, group: { key, reason, code: reason ? null : (findings[0]?.code ?? null), count: list.length, open } });
    }
    if (open) unevaluated.push(...list.map((row) => ({ key: row.key, row })));
  }
  const item = (row: SimRow): TableItem => ({ key: row.key, row });
  const before = rows.filter((r) => r.judgement !== "unevaluated" && rowOrder(r) < JUDGEMENT_ORDER.unevaluated);
  const after = rows.filter((r) => r.judgement !== "unevaluated" && rowOrder(r) > JUDGEMENT_ORDER.unevaluated);
  return [...before.map(item), ...unevaluated, ...after.map(item)];
}
