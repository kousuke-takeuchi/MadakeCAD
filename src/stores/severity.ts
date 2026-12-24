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
