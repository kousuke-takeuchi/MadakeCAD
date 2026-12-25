// 指摘の重さによる絞り込みの仕様。
import { describe, expect, it } from "vitest";
import { effectScope, nextTick, shallowRef } from "vue";

import { filterFindings, useSeverityFilter } from "./severityFilter";

const findings = [
  { severity: "error", id: 1 },
  { severity: "warning", id: 2 },
  { severity: "info", id: 3 },
  { severity: "warning", id: 4 },
];

describe("severity filter", () => {
  // ja: 何も絞り込んでいないときは、すべての指摘を表示する。
  it("shows every finding when nothing is filtered out", () => {
    expect(filterFindings(findings, new Set())).toEqual({ rows: findings, hiddenCount: 0 });
  });

  // ja: 選んだ重さの指摘だけを隠す。
  it("hides only the findings of the chosen severities", () => {
    const { rows } = filterFindings(findings, new Set(["warning", "info"] as const));
    expect(rows.map((f) => f.id)).toEqual([1]);
  });

  // ja: 絞り込みで隠れている件数を返す。
  it("reports how many findings the filter hides", () => {
    expect(filterFindings(findings, new Set(["warning"] as const)).hiddenCount).toBe(2);
  });

  // ja: 知らない重さの指摘は「情報」と一緒に隠れる。
  it("hides a finding of unknown severity together with info", () => {
    const odd = [{ severity: "not_evaluated" }];
    expect(filterFindings(odd, new Set(["info"] as const))).toEqual({ rows: [], hiddenCount: 1 });
  });

  // ja: 重さのボタンをもう一度押すと、隠した指摘を再び表示する。
  it("shows the findings again when the same severity is toggled twice", () => {
    const scope = effectScope();
    const filter = scope.run(() => useSeverityFilter(() => findings, () => findings))!;
    filter.toggleSeverity("warning");
    expect(filter.hiddenCount.value).toBe(2);
    filter.toggleSeverity("warning");
    expect(filter.hiddenCount.value).toBe(0);
    scope.stop();
  });

  // ja: 再実行で新しい結果が出ると、絞り込みを解除してすべて表示する。
  it("clears the filter when a new run produces results", async () => {
    const scope = effectScope();
    const result = shallowRef(findings);
    const filter = scope.run(() => useSeverityFilter(() => result.value, () => result.value))!;
    filter.toggleSeverity("error");
    expect(filter.hiddenCount.value).toBe(1);
    result.value = [...findings];
    await nextTick();
    expect(filter.rows.value).toHaveLength(4);
    expect(filter.hiddenCount.value).toBe(0);
    scope.stop();
  });

  // ja: 「未評価」を隠すと判定できなかった指摘だけが隠れ、同じ重さのほかの指摘は残る。
  it("hides only the unjudged findings when not evaluated is filtered out", () => {
    const mixed = [
      { severity: "warning", code: "elec.wire_unchecked" },
      { severity: "warning", code: "elec.voltage_drop" },
    ];
    expect(filterFindings(mixed, new Set(["unevaluated"] as const)).rows).toEqual([mixed[1]]);
    expect(filterFindings(mixed, new Set(["warning"] as const)).rows).toEqual([mixed[0]]);
  });
});
