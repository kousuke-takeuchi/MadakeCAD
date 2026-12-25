// 検証・シミュレーションの指摘を重さで絞り込む。新しい結果が出たら絞り込みを解除する。
import { computed, ref, watch } from "vue";
import { classOf, type FindingClass } from "../stores/severity";

/** 表示する指摘と、絞り込みで隠れている件数。 */
export function filterFindings<T extends { severity: string; code?: string }>(
  findings: readonly T[],
  hidden: ReadonlySet<FindingClass>,
): { rows: T[]; hiddenCount: number } {
  const rows = findings.filter((f) => !hidden.has(classOf(f)));
  return { rows, hiddenCount: findings.length - rows.length };
}

/** `result` は実行ごとに別のオブジェクトになる値 (差し替わりを新しい結果とみなす)。 */
export function useSeverityFilter<T extends { severity: string; code?: string }>(findings: () => readonly T[], result: () => unknown) {
  const hidden = ref(new Set<FindingClass>());

  function toggleSeverity(severity: FindingClass) {
    const next = new Set(hidden.value);
    if (next.has(severity)) next.delete(severity);
    else next.add(severity);
    hidden.value = next;
  }
  watch(result, () => {
    hidden.value = new Set();
  });

  const filtered = computed(() => filterFindings(findings(), hidden.value));
  const rows = computed(() => filtered.value.rows);
  const hiddenCount = computed(() => filtered.value.hiddenCount);
  return { hidden, toggleSeverity, rows, hiddenCount };
}
