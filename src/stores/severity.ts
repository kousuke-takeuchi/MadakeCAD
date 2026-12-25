// 指摘の重さ。ストアの件数と画面の絞り込みが同じ基準を使う。

export type Severity = "error" | "warning" | "info";

/** 知らない重さは「情報」の見た目・件数・絞り込みで扱う。 */
export function severityOf(severity: string): Severity {
  return severity === "error" || severity === "warning" ? severity : "info";
}

/** 重さごとの件数。 */
export function countSeverities(findings: readonly { severity: string }[]): Record<Severity, number> {
  const counts = { error: 0, warning: 0, info: 0 };
  for (const f of findings) counts[severityOf(f.severity)] += 1;
  return counts;
}

/**
 * 「判定できなかった」を表す指摘コード。重さに関わらず「未評価」として見せ、合格とは数えない。
 * Rust側 (madake-cli `src/format.rs` の `is_unevaluated`) も同じ一覧を持つ。コードを足す・外すときは両方を直す。
 */
const UNEVALUATED_CODES = new Set([
  "elec.not_evaluated",
  "elec.wire_unchecked",
  "elec.voltage_drop_unevaluated",
  "elec.voltage_drop_unevaluated_load",
  "elec.no_current_attr",
  "elec.rating_unreadable",
  "elec.load_not_energized",
  "elec.device_excluded",
  "sim.wire_unchecked",
  "sim.rating_unreadable",
]);

export function isUnevaluated(code: string): boolean {
  return UNEVALUATED_CODES.has(code);
}

/** 画面の表示区分 (重さ + 未評価)。件数の印と絞り込みはこの区分を使う。 */
export type FindingClass = Severity | "unevaluated";

export const FINDING_CLASSES: readonly FindingClass[] = ["error", "warning", "info", "unevaluated"];

export function classOf(finding: { severity: string; code?: string }): FindingClass {
  return finding.code && isUnevaluated(finding.code) ? "unevaluated" : severityOf(finding.severity);
}

/** 表示区分ごとの件数。 */
export function countClasses(findings: readonly { severity: string; code?: string }[]): Record<FindingClass, number> {
  const counts = { error: 0, warning: 0, info: 0, unevaluated: 0 };
  for (const f of findings) counts[classOf(f)] += 1;
  return counts;
}
