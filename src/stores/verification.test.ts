import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Diagnostic, type SolveStatus, type VerifyReport } from "../ipc";
import { useDocumentStore } from "./document";
import { useVerificationStore } from "./verification";

const diag = (severity: Diagnostic["severity"], code: string): Diagnostic => ({
  severity,
  code,
  message: "m",
  sheet_id: "s1",
  entity_ids: ["e1"],
});

/** 検証の結果。revisionを省くと、いまの図面のrevisionで計算した結果になる。 */
const report = (
  diagnostics: Diagnostic[] = [],
  solve: SolveStatus = { state: "solved" },
  assumptions: string[] = [],
  revision: number = useDocumentStore().revision,
): VerifyReport => ({
  revision,
  diagnostics,
  solve,
  assumptions,
});
const answer = (r: VerifyReport) => vi.spyOn(ipc, "verifyReport").mockResolvedValue(r);

describe("verification store", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  // ja: 検証を実行すると指摘を取得してパネルを開き、エラー、警告、情報、未評価の件数を数える
  it("run fetches the findings, opens the panel, and counts errors, warnings, info and not evaluated", async () => {
    const store = useVerificationStore();
    const spy = answer(report([
      diag("error", "erc.duplicate_reference"),
      diag("warning", "erc.unconnected_pin"),
      diag("warning", "elec.voltage_drop"),
      diag("info", "panel.rail_fill"),
      diag("info", "elec.no_current_attr"),
    ]));
    await store.run("s1");
    expect(spy).toHaveBeenCalledWith("s1");
    expect(store.panelOpen).toBe(true);
    expect(store.diagnostics).toHaveLength(5);
    expect(store.counts).toEqual({ error: 1, warning: 2, info: 1, unevaluated: 1 });
    expect(store.ranAt).toBeInstanceOf(Date);
    expect(store.sheetId).toBe("s1");
  });

  // ja: 検査の項目数と、一部だけ近似計算かどうかを結果から受け取る
  it("keeps the number of checks and whether the result is partly approximate", async () => {
    const store = useVerificationStore();
    answer({ ...report(), checks: { drawing: 41, electrical: 6 }, partial: true });
    await store.run(null);
    expect(store.checks).toEqual({ drawing: 41, electrical: 6 });
    expect(store.partial).toBe(true);
  });

  // ja: シートの絞り込みは、全シートの結果では再検証せずに切り替える
  it("switches the sheet filter without checking again when all sheets were checked", async () => {
    const store = useVerificationStore();
    const spy = answer(report());
    await store.run(null);
    await store.filterSheet("s2");
    expect(store.sheetFilter).toBe("s2");
    expect(spy).toHaveBeenCalledTimes(1);
  });

  // ja: 1シートの結果で別のシートを選ぶと、全シートを検証し直してから絞り込む
  it("checks all sheets before showing another sheet after a one sheet check", async () => {
    const store = useVerificationStore();
    const spy = answer(report());
    await store.run("s1");
    expect(store.sheetFilter).toBe("s1");
    await store.filterSheet("s2");
    expect(spy).toHaveBeenLastCalledWith(null);
    expect(store.sheetFilter).toBe("s2");
    await store.run("s1");
    await store.filterSheet(null);
    expect(spy).toHaveBeenLastCalledWith(null);
    expect(store.sheetFilter).toBeNull();
  });

  /** 呼ばれた順に、あとから答えを返せる検証。 */
  const pending = () => {
    const calls: ((r: VerifyReport) => void)[] = [];
    vi.spyOn(ipc, "verifyReport").mockImplementation(() => new Promise((resolve) => calls.push(resolve)));
    return calls;
  };

  // ja: 検証が重なったときは、あとから始めた検証の結果を残し、先に始めた検証の答えが遅れて届いても使わない
  it("keeps the result of the latest check when an earlier one answers later", async () => {
    const store = useVerificationStore();
    const calls = pending();
    const first = store.run("s1");
    const second = store.run(null);
    calls[1](report([diag("error", "erc.new")]));
    await second;
    calls[0](report([diag("error", "erc.old")]));
    await first;
    expect(store.diagnostics.map((d) => d.code)).toEqual(["erc.new"]);
    expect(store.sheetId).toBeNull();
    expect(store.running).toBe(false);
  });

  // ja: 先に始めた検証が終わっても、あとの検証が終わるまでは実行中のままにする
  it("stays running until the latest check answers", async () => {
    const store = useVerificationStore();
    const calls = pending();
    const first = store.run(null);
    const second = store.run(null);
    calls[0](report());
    await first;
    expect(store.running).toBe(true);
    calls[1](report());
    await second;
    expect(store.running).toBe(false);
  });

  // ja: 絞り込みで始めた検証の途中に別の検証を始めたら、絞り込みはあとの検証に合わせる
  it("drops a sheet choice when another check started while it was waiting", async () => {
    const store = useVerificationStore();
    answer(report());
    await store.run("s1");
    const calls = pending();
    const chosen = store.filterSheet("s2");
    const later = store.run("s1");
    calls[1](report());
    await later;
    calls[0](report());
    await chosen;
    expect(store.sheetFilter).toBe("s1");
  });

  // ja: 絞り込んだシートを削除したら、すべてのシートの指摘を出す
  it("shows all sheets when the chosen sheet was deleted", async () => {
    const store = useVerificationStore();
    const doc = useDocumentStore();
    doc.project = { sheets: [{ id: "s1" }, { id: "s2" }] } as never;
    answer(report());
    await store.run(null);
    await store.filterSheet("s2");
    expect(store.shownSheet).toBe("s2");
    doc.project = { sheets: [{ id: "s1" }] } as never;
    expect(store.shownSheet).toBeNull();
  });

  // ja: 検査を1つもしていない結果 (盤レイアウト1枚だけの検証など) は、合格にしない
  it("does not pass a result in which nothing was checked", async () => {
    const store = useVerificationStore();
    answer({ ...report([], { state: "not_run", reason: "r", cause: "not_applicable" }), checks: { drawing: 0, electrical: 0 } });
    await store.run("p1");
    expect(store.passed).toBe(false);
  });

  // ja: 知らない重さの指摘は「情報」の件数に入る
  it("counts a finding of unknown severity under info", async () => {
    const store = useVerificationStore();
    answer(report([diag("not_evaluated" as Diagnostic["severity"], "erc.brand_new")]));
    await store.run(null);
    expect(store.counts).toEqual({ error: 0, warning: 0, info: 1, unevaluated: 0 });
  });

  // ja: 計算の前提、計算の失敗、近似計算の知らせは行にも件数にも入れない
  it("keeps the assumption, solve failure and approximation notices out of the rows and counts", async () => {
    const store = useVerificationStore();
    answer(report(
      [diag("info", "elec.assumptions"), diag("warning", "elec.solve_failed"), diag("info", "elec.approximate_mode")],
      { state: "solved" },
      ["直流で計算します。"],
    ));
    await store.run(null);
    expect(store.diagnostics).toEqual([]);
    expect(store.counts).toEqual({ error: 0, warning: 0, info: 0, unevaluated: 0 });
    expect(store.assumptions).toEqual(["直流で計算します。"]);
  });

  // ja: 計算済みで指摘がなければ合格とする。情報だけの指摘は合格を妨げない
  it("passes when solved with no findings, or with info findings only", async () => {
    const store = useVerificationStore();
    answer(report([]));
    await store.run(null);
    expect(store.passed).toBe(true);
    answer(report([diag("info", "panel.rail_fill")]));
    await store.run(null);
    expect(store.passed).toBe(true);
  });

  // ja: エラー、警告、未評価のどれかが1件でもあれば合格としない
  it("does not pass with any error, warning or unjudged finding", async () => {
    const store = useVerificationStore();
    for (const d of [diag("error", "erc.duplicate_reference"), diag("warning", "erc.dangling_wire"), diag("info", "elec.not_evaluated")]) {
      answer(report([d]));
      await store.run(null);
      expect(store.passed, d.code).toBe(false);
    }
  });

  // ja: 計算に失敗した場合や計算プログラムがない場合は、指摘がなくても合格としない
  it("does not pass when the calculation failed or the solver is missing", async () => {
    const store = useVerificationStore();
    answer(report([], { state: "failed", reason: "x" }));
    await store.run(null);
    expect(store.passed).toBe(false);
    answer(report([], { state: "not_run", reason: "x", cause: "no_solver" }));
    await store.run(null);
    expect(store.passed).toBe(false);
  });

  // ja: 計算の対象がない図面は、指摘がなければ合格とする
  it("passes a drawing that has nothing to calculate", async () => {
    const store = useVerificationStore();
    for (const cause of ["no_source", "not_applicable"] as const) {
      answer(report([], { state: "not_run", reason: "x", cause }));
      await store.run(null);
      expect(store.passed, cause).toBe(true);
    }
  });

  // ja: 検証のあとに図面を編集すると結果は古くなり、合格の扱いではなくなる
  it("marks the result stale and no longer passed after the drawing changes", async () => {
    const doc = useDocumentStore();
    doc.revision = 3;
    const store = useVerificationStore();
    expect(store.stale).toBe(false);
    answer(report([]));
    await store.run(null);
    expect(store.stale).toBe(false);
    doc.revision = 4;
    expect(store.stale).toBe(true);
    expect(store.passed).toBe(false);
  });

  // ja: 検証中に図面を編集すると、その結果は最初から古いとみなす
  it("treats a result as stale when the drawing changed while it was running", async () => {
    const doc = useDocumentStore();
    doc.revision = 3;
    const store = useVerificationStore();
    vi.spyOn(ipc, "verifyReport").mockImplementation(async () => {
      const result = report([]);
      doc.revision = 4;
      return result;
    });
    await store.run(null);
    expect(store.stale).toBe(true);
  });

  // ja: 図面の変更の通知が検証の結果より遅れて届いても、結果は古い扱いにならない
  it("does not treat a result as stale when the drawing's change arrives after the result", async () => {
    const doc = useDocumentStore();
    doc.revision = 3;
    const store = useVerificationStore();
    answer(report([], { state: "solved" }, [], 5));
    await store.run(null);
    expect(store.stale).toBe(false);
    doc.revision = 5;
    expect(store.stale).toBe(false);
    expect(store.passed).toBe(true);
    doc.revision = 6;
    expect(store.stale).toBe(true);
  });

  // ja: 閉じるとパネルは隠れるが、指摘は保持する
  it("close hides the panel but keeps the findings", async () => {
    const store = useVerificationStore();
    answer(report([diag("error", "x")]));
    await store.run(null);
    store.close();
    expect(store.panelOpen).toBe(false);
    expect(store.diagnostics).toHaveLength(1);
  });

  // ja: 検証を実行できないときはパネルを開いて理由を保持し、前回の指摘を消す
  it("opens the panel with the reason and drops the old findings when the check cannot run", async () => {
    const store = useVerificationStore();
    const spy = answer(report([diag("error", "x")], { state: "solved" }, ["a"]));
    await store.run(null);
    store.close();
    spy.mockRejectedValue(new Error("down"));
    await store.run(null);
    expect(store.running).toBe(false);
    expect(store.panelOpen).toBe(true);
    expect(store.error).toBe("down");
    expect(store.diagnostics).toEqual([]);
    expect(store.assumptions).toEqual([]);
    expect(store.ranAt).toBeNull();
    expect(store.passed).toBe(false);
    expect(store.stale).toBe(false);
  });

  // ja: 次の検証が成功すると、前回の失敗の理由は消える
  it("clears the failure reason on the next successful run", async () => {
    const store = useVerificationStore();
    const spy = vi.spyOn(ipc, "verifyReport").mockRejectedValue("down");
    await store.run(null);
    expect(store.error).toBe("down");
    spy.mockResolvedValue(report([]));
    await store.run(null);
    expect(store.error).toBeNull();
  });
});
