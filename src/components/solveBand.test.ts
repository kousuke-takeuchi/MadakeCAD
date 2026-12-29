// 下部パネルの「計算状態の帯」に何を出すかの仕様。
import { describe, expect, it } from "vitest";
import { formatRunTime, simulationBand, verificationBand, type VerificationBandState } from "./solveBand";

const ranAt = new Date(2026, 0, 5, 9, 7);
const base: VerificationBandState = {
  error: null,
  solve: { state: "solved" },
  stale: false,
  passed: true,
  counts: { error: 0, warning: 0 },
  ranAt,
};
const band = (over: Partial<VerificationBandState> = {}) => verificationBand({ ...base, ...over });

describe("run time on the status band", () => {
  // ja: 実行した時刻は、端末の時刻で「月-日 時:分」を2桁ずつ表示する。
  it("shows the run time as MM-DD HH:mm in local time", () => {
    expect(formatRunTime(ranAt)).toBe("01-05 09:07");
    expect(formatRunTime(new Date(2026, 11, 25, 14, 40))).toBe("12-25 14:40");
  });

  // ja: 時刻が無ければ空にする。
  it("is empty without a time", () => {
    expect(formatRunTime(null)).toBe("");
  });
});

describe("verification status band", () => {
  // ja: まだ検証していなければ帯を出さない。
  it("shows no band before the first run", () => {
    expect(band({ solve: null, ranAt: null, passed: false })).toBeNull();
  });

  // ja: 検証を実行できなかったときは、赤い帯に理由を出す。
  it("shows a red band with the message when the check could not run", () => {
    expect(band({ error: "down", solve: null })).toEqual({ kind: "err", titleKey: "verification.band.callFailed", text: "down" });
  });

  // ja: 図面を変更したあとは「未実行」にし、前回のエラーと警告の件数と時刻を出す。
  it("shows not run with the previous counts after the drawing changed", () => {
    expect(band({ stale: true, passed: false, counts: { error: 2, warning: 3 } })).toEqual({
      kind: "off",
      titleKey: "verification.band.notRun",
      textKey: "verification.band.staleText",
      params: { error: 2, warning: 3, time: "01-05 09:07" },
    });
  });

  // ja: 電気の計算に失敗したときは赤い帯にし、詳しい理由は「詳細」で開けるようにする。
  it("shows a red band and keeps the raw reason as a detail when the calculation failed", () => {
    expect(band({ solve: { state: "failed", reason: "timestep too small" }, passed: false })).toEqual({
      kind: "err",
      titleKey: "verification.band.solveFailed",
      textKey: "verification.band.approxFallback",
      detail: "timestep too small",
    });
  });

  // ja: 計算プログラムが無いときは、近似計算で判定していることを灰色の帯で知らせる。
  it("says that the values are approximate when the solver is missing", () => {
    expect(band({ solve: { state: "not_run", reason: "r", cause: "no_solver" }, passed: false })).toEqual({
      kind: "off",
      titleKey: "verification.band.approxTitle",
      textKey: "verification.band.noSolver",
    });
  });

  // ja: 計算の対象が無く指摘も無ければ「問題はありません」と出す。
  it("shows no problems when there is nothing to calculate and nothing was found", () => {
    expect(band({ solve: { state: "not_run", reason: "r", cause: "no_source" } })).toEqual({
      kind: "ok",
      titleKey: "verification.band.passed",
      textKey: "verification.band.nothingToSolve",
      params: { time: "01-05 09:07" },
    });
  });

  // ja: 計算の対象が無く指摘があれば、評価していないことと理由を出す。
  it("shows not evaluated with the reason when there is nothing to calculate but something was found", () => {
    expect(band({ solve: { state: "not_run", reason: "電源がありません。", cause: "no_source" }, passed: false })).toEqual({
      kind: "off",
      titleKey: "verification.band.notEvaluated",
      text: "電源がありません。",
    });
  });

  // ja: 計算済みで合格なら「問題はありません」、そうでなければ「計算済み」と実行した時刻を出す。
  it("shows no problems when solved and passed, and solved otherwise", () => {
    const params = { time: "01-05 09:07" };
    expect(band()).toEqual({ kind: "ok", titleKey: "verification.band.passed", textKey: "verification.band.ranAt", params });
    expect(band({ passed: false })).toEqual({ kind: "ok", titleKey: "verification.band.solved", textKey: "verification.band.ranAt", params });
  });

  const failed = (cause: "deck" | "solver") => ({ state: "failed" as const, reason: "理由", cause });
  const checks = { drawing: 41, electrical: 6 };

  // ja: 一部の回路だけを近似計算にしたときは、全部を近似計算したとは書かず、本体の理由を出す。
  it("shows the backend reason alone when only some circuits were approximated", () => {
    expect(band({ solve: failed("deck"), partial: true, passed: false })).toEqual({ kind: "err", titleKey: "verification.band.solveFailed", text: "理由" });
  });

  // ja: 回路を組み立てられなかったときは、理由と、近似計算で判定していることを出す。
  it("gives the reason and says the values are approximate when no circuit could be built", () => {
    expect(band({ solve: failed("deck"), partial: false, passed: false })).toEqual({
      kind: "err",
      titleKey: "verification.band.solveFailed",
      textKey: "verification.band.deckFailed",
      params: { reason: "理由" },
    });
  });

  // ja: 合格の帯には、実行した時刻、検査の項目数、未評価が0件であることを出す。
  it("shows the number of checks and no unevaluated items when passed", () => {
    expect(band({ checks })).toEqual({
      kind: "ok",
      titleKey: "verification.band.passed",
      textKey: "verification.band.passedChecks",
      params: { time: "01-05 09:07", drawing: 41, electrical: 6 },
    });
  });

  // ja: 指摘があるときも、実行した時刻と検査の項目数を出す。
  it("shows the number of checks when something was found", () => {
    expect(band({ checks, passed: false })?.textKey).toBe("verification.band.ranAtChecks");
  });

  // ja: 計算の対象が無い合格では、図面の検査の項目数だけを出す。
  it("counts only the drawing checks when there is nothing to calculate", () => {
    expect(band({ checks, solve: { state: "not_run", reason: "r", cause: "no_source" } })).toEqual({
      kind: "ok",
      titleKey: "verification.band.passed",
      textKey: "verification.band.nothingToSolveChecks",
      params: { time: "01-05 09:07", drawing: 41 },
    });
  });
});

describe("simulation status band", () => {
  const sim = { error: null, stale: false, hasResult: true, sheetName: "制御回路", ranAt };

  // ja: 計算していなければ帯を出さない。
  it("shows no band before the first run", () => {
    expect(simulationBand({ ...sim, hasResult: false })).toBeNull();
  });

  // ja: 計算できなかったときは、赤い帯に理由を出す。
  it("shows a red band with the message when the calculation failed", () => {
    expect(simulationBand({ ...sim, hasResult: false, error: "電源がありません。" })).toEqual({
      kind: "err",
      titleKey: "simulation.band.failed",
      text: "電源がありません。",
    });
  });

  // ja: 計算プログラムが失敗したときは、帯に確認することを書き、プログラムの出力は「詳細」に入れる。
  it("says what to check and keeps the program output as the details when the solver failed", () => {
    const error = "ngspiceの実行に失敗しました: ngspiceがエラー終了しました: singular matrix";
    expect(simulationBand({ ...sim, hasResult: false, error })).toEqual({
      kind: "err",
      titleKey: "simulation.band.failed",
      textKey: "simulation.band.solverFailed",
      detail: "ngspiceがエラー終了しました: singular matrix",
    });
  });

  // ja: ブラウザで開いているときも、計算プログラムの失敗を同じように表示する。
  it("shows a solver failure the same way in the browser", () => {
    const error = "Link API 400: ngspiceの実行に失敗しました: ngspiceがエラー終了しました: singular matrix";
    expect(simulationBand({ ...sim, hasResult: false, error })).toMatchObject({
      textKey: "simulation.band.solverFailed",
      detail: "ngspiceがエラー終了しました: singular matrix",
    });
  });

  // ja: 計算プログラムを起動できなかったときは、図面の接続ではなく、起動できないことを伝える。
  it.each(["ngspiceの実行に失敗しました: Permission denied", "一時ファイルの作成に失敗しました: disk full"])(
    "says that the solver could not be started, not that the drawing is wrong: %s",
    (detail) => {
      const band = simulationBand({ ...sim, hasResult: false, error: `ngspiceの実行に失敗しました: ${detail}` });
      expect(band).toMatchObject({ textKey: "simulation.band.solverNotStarted", detail });
    },
  );

  // ja: 図面を変更したあとは「未実行」にする。
  it("shows not run after the drawing changed", () => {
    expect(simulationBand({ ...sim, stale: true })).toEqual({ kind: "off", titleKey: "simulation.band.notRun", textKey: "simulation.band.staleText" });
  });

  // ja: 結果があれば「計算済み」と、計算したシートと時刻を出す。
  it("shows solved with the sheet and time of the result", () => {
    expect(simulationBand(sim)).toEqual({
      kind: "ok",
      titleKey: "simulation.band.solved",
      textKey: "simulation.band.solvedText",
      params: { sheet: "制御回路", time: "01-05 09:07" },
    });
  });
});

describe("simulationBand with AC", () => {
  const solved = { error: null, stale: false, hasResult: true, sheetName: "1", ranAt: null };

  // ja: 交流の計算があるときは、直流の動作点だけとは表示しない
  it("does not call an AC calculation a DC operating point", () => {
    expect(simulationBand({ ...solved, ac: { with_dc: false } })?.textKey).toBe("simulation.band.solvedAcText");
    expect(simulationBand({ ...solved, ac: { with_dc: true } })?.textKey).toBe("simulation.band.solvedBothText");
    expect(simulationBand(solved)?.textKey).toBe("simulation.band.solvedText");
  });

  // ja: 計算できた交流の負荷がないときは、「計算済み」と表示しない
  it("does not say calculated when no AC load could be calculated", () => {
    const band = simulationBand({ ...solved, ac: { with_dc: false }, status: { state: "not_run", reason: "x", cause: "no_source" } });
    expect(band?.kind).toBe("off");
    expect(band?.titleKey).toBe("simulation.band.notEvaluated");
  });

  // ja: プロジェクト全体を計算した結果は、シートの名前ではなく「プロジェクト全体」と表示する
  it("says the whole project for a project wide run", () => {
    expect(simulationBand({ ...solved, project: true })?.textKey).toBe("simulation.band.solvedTextProject");
  });

  // ja: 計算できる電源がないときは、「計算していません」と表示する
  it("says not calculated when there is no usable supply", () => {
    const band = simulationBand({ ...solved, status: { state: "not_run", reason: "x", cause: "no_source" } });
    expect([band?.kind, band?.titleKey, band?.textKey]).toEqual(["off", "simulation.band.notCalculated", "simulation.band.noSource"]);
  });
});
