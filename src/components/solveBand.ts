// 下部パネル (検証結果・シミュレーション) の「計算状態の帯」に何を出すかを決める純ロジック。
// 文章はi18nのキーで返し、バックエンドや例外の文はそのまま text に入れる。

import type { CheckCounts, SolveStatus } from "../ipc";

export type SolveBandKind = "ok" | "err" | "off";

export interface SolveBandState {
  kind: SolveBandKind;
  titleKey: string;
  /** 説明の文のキー。 */
  textKey?: string;
  params?: Record<string, string | number>;
  /** 翻訳せずに出す説明の文。 */
  text?: string;
  /** 「詳細」で開く計算プログラムの出力。 */
  detail?: string;
}

/** 実行した時刻 (端末の時刻で MM-DD HH:mm)。 */
export function formatRunTime(at: Date | null): string {
  if (!at) return "";
  const two = (n: number) => String(n).padStart(2, "0");
  return `${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}`;
}

export interface VerificationBandState {
  error: string | null;
  solve: SolveStatus | null;
  stale: boolean;
  passed: boolean;
  counts: { error: number; warning: number };
  ranAt: Date | null;
  /** 検査の項目数。 */
  checks?: CheckCounts | null;
  /** 一部の回路だけを近似計算で判定したか。 */
  partial?: boolean;
}

export function verificationBand(s: VerificationBandState): SolveBandState | null {
  if (s.error !== null) return { kind: "err", titleKey: "verification.band.callFailed", text: s.error };
  if (!s.solve) return null;
  const time = formatRunTime(s.ranAt);
  if (s.stale) {
    return {
      kind: "off",
      titleKey: "verification.band.notRun",
      textKey: "verification.band.staleText",
      params: { error: s.counts.error, warning: s.counts.warning, time },
    };
  }
  const solve = s.solve;
  if (solve.state === "failed") {
    // 一部だけの近似は、全部を近似したと書かない。本体の理由がそのまま範囲を述べる
    if (s.partial) return { kind: "err", titleKey: "verification.band.solveFailed", text: solve.reason };
    if (solve.cause === "deck") {
      return { kind: "err", titleKey: "verification.band.solveFailed", textKey: "verification.band.deckFailed", params: { reason: solve.reason } };
    }
    return { kind: "err", titleKey: "verification.band.solveFailed", textKey: "verification.band.approxFallback", detail: solve.reason };
  }
  if (solve.state === "not_run") {
    if (solve.cause === "no_solver") {
      return { kind: "off", titleKey: "verification.band.approxTitle", textKey: "verification.band.noSolver" };
    }
    if (!s.passed) return { kind: "off", titleKey: "verification.band.notEvaluated", text: solve.reason };
    if (s.checks?.drawing) {
      return { kind: "ok", titleKey: "verification.band.passed", textKey: "verification.band.nothingToSolveChecks", params: { time, drawing: s.checks.drawing } };
    }
    return { kind: "ok", titleKey: "verification.band.passed", textKey: "verification.band.nothingToSolve", params: { time } };
  }
  const titleKey = s.passed ? "verification.band.passed" : "verification.band.solved";
  if (s.checks?.drawing) {
    const textKey = s.passed ? "verification.band.passedChecks" : "verification.band.ranAtChecks";
    return { kind: "ok", titleKey, textKey, params: { time, ...s.checks } };
  }
  return { kind: "ok", titleKey, textKey: "verification.band.ranAt", params: { time } };
}

export interface SimulationBandState {
  error: string | null;
  stale: boolean;
  hasResult: boolean;
  sheetName: string;
  ranAt: Date | null;
  /** 交流の計算の要約 (交流の電源がない図面では無い)。 */
  ac?: { with_dc: boolean };
  /** 計算の状態。交流だけの図面で、計算できた負荷がなければ not_run。 */
  status?: SolveStatus;
  /** プロジェクト全体を計算したか (false = `sheetName` のシートだけ)。 */
  project?: boolean;
}

// 計算プログラム (ngspice) の失敗。文の頭は madake-base の sim.rs (`SimError::Ngspice`) と
// ngspice.rs (`NgspiceError::Spawn` / `Io`) に合わせる。合わなければ、受け取った文をそのまま出す。
const SOLVER_FAILURE = /^ngspiceの実行に失敗しました: ([\s\S]+)$/;
const SOLVER_NOT_STARTED = /^(?:ngspiceの実行に失敗しました|一時ファイルの作成に失敗しました): /;

/**
 * 計算できなかったときの帯。計算プログラムの出力は「詳細」に入れ、帯には確認することを書く。
 * 電源がないなど、図面の直し方を述べている文はそのまま出す。
 */
export function simulationFailure(error: string): SolveBandState {
  const band = { kind: "err", titleKey: "simulation.band.failed" } as const;
  // ブラウザで開いたときは、Link APIの状態の番号が頭に付く (ipc.ts の http)
  const detail = SOLVER_FAILURE.exec(error.replace(/^Link API \d+: /, ""))?.[1];
  if (!detail) return { ...band, text: error };
  const textKey = SOLVER_NOT_STARTED.test(detail) ? "simulation.band.solverNotStarted" : "simulation.band.solverFailed";
  return { ...band, textKey, detail };
}

/** 帯と同じ、読める1文 (ログに使う)。 */
export function failureSentence(error: string, t: (key: string) => string): string {
  const band = simulationFailure(error);
  return band.textKey ? t(band.textKey) : error;
}

export function simulationBand(s: SimulationBandState): SolveBandState | null {
  if (s.error !== null) return simulationFailure(s.error);
  if (!s.hasResult) return null;
  if (s.stale) return { kind: "off", titleKey: "simulation.band.notRun", textKey: "simulation.band.staleText" };
  const key = (name: string) => `simulation.band.${name}${s.project ? "Project" : ""}`;
  if (s.status?.state === "not_run") {
    // 交流の計算がないのに電源がない = 計算できる電源が1つもない
    if (s.status.cause === "no_source" && !s.ac) return { kind: "off", titleKey: "simulation.band.notCalculated", textKey: "simulation.band.noSource" };
    return {
      kind: "off",
      titleKey: "simulation.band.notEvaluated",
      textKey: key("notEvaluatedAc"),
      params: { sheet: s.sheetName, time: formatRunTime(s.ranAt) },
    };
  }
  return {
    kind: "ok",
    titleKey: "simulation.band.solved",
    textKey: key(!s.ac ? "solvedText" : s.ac.with_dc ? "solvedBothText" : "solvedAcText"),
    params: { sheet: s.sheetName, time: formatRunTime(s.ranAt) },
  };
}
