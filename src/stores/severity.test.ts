// 指摘の重さの仕様。
import { describe, expect, it } from "vitest";
import { classOf, countClasses, countSeverities, isUnevaluated, severityOf } from "./severity";

describe("finding severity", () => {
  // ja: 読み取れない値はエラーとして数え、未評価にはしません。
  it("counts an unreadable value as an error, not as unevaluated", () => {
    expect(classOf({ severity: "error", code: "elec.unreadable_value" })).toBe("error");
    expect(classOf({ severity: "error", code: "sim.unreadable_value" })).toBe("error");
  });

  // ja: 知らない重さは「情報」として扱う。
  it("treats an unknown severity as info", () => {
    expect(severityOf("not_evaluated")).toBe("info");
    expect(severityOf("error")).toBe("error");
  });

  // ja: 判定できなかった指摘のコードは「未評価」とみなし、それ以外のコードはみなさない。
  it("recognises the codes that mean a check could not be judged", () => {
    for (const code of [
      "elec.not_evaluated", "elec.wire_unchecked", "elec.voltage_drop_unevaluated", "elec.voltage_drop_unevaluated_load",
      "elec.no_current_attr", "elec.not_judged", "elec.load_not_energized", "elec.device_excluded",
      "sim.wire_unchecked", "sim.not_judged",
    ]) {
      expect(isUnevaluated(code), code).toBe(true);
    }
    expect(isUnevaluated("elec.voltage_drop")).toBe(false);
    expect(isUnevaluated("erc.unconnected_pin")).toBe(false);
  });

  // ja: 判定できなかった指摘は、重さに関わらず「未評価」として表示する。
  it("shows an unjudged finding as not evaluated whatever its severity", () => {
    expect(classOf({ severity: "warning", code: "sim.wire_unchecked" })).toBe("unevaluated");
    expect(classOf({ severity: "info", code: "elec.no_current_attr" })).toBe("unevaluated");
    expect(classOf({ severity: "warning", code: "elec.voltage_drop" })).toBe("warning");
    expect(classOf({ severity: "brand_new", code: "erc.brand_new" })).toBe("info");
  });

  // ja: 件数はエラー、警告、情報、未評価に分けて数え、1件を二重に数えない。
  it("counts errors, warnings, info and not evaluated without counting a finding twice", () => {
    const findings = [
      { severity: "error", code: "erc.duplicate_reference" },
      { severity: "warning", code: "elec.wire_unchecked" },
      { severity: "info", code: "panel.rail_fill" },
    ];
    expect(countClasses(findings)).toEqual({ error: 1, warning: 0, info: 1, unevaluated: 1 });
    expect(countClasses([])).toEqual({ error: 0, warning: 0, info: 0, unevaluated: 0 });
    expect(countSeverities(findings)).toEqual({ error: 1, warning: 1, info: 1 });
  });
});
