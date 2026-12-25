// 下部パネル (検証結果・シミュレーション) の「計算状態の帯」に何を出すかを決める純ロジック。
// 文章はi18nのキーで返し、バックエンドや例外の文はそのまま text に入れる。

import type { SolveStatus } from "../ipc";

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
    return { kind: "err", titleKey: "verification.band.solveFailed", textKey: "verification.band.approxFallback", detail: solve.reason };
  }
  if (solve.state === "not_run") {
    if (solve.cause === "no_solver") {
      return { kind: "off", titleKey: "verification.band.approxTitle", textKey: "verification.band.noSolver" };
    }
    if (!s.passed) return { kind: "off", titleKey: "verification.band.notEvaluated", text: solve.reason };
    return { kind: "ok", titleKey: "verification.band.passed", textKey: "verification.band.nothingToSolve", params: { time } };
  }
  const titleKey = s.passed ? "verification.band.passed" : "verification.band.solved";
  return { kind: "ok", titleKey, textKey: "verification.band.ranAt", params: { time } };
}

export interface SimulationBandState {
  error: string | null;
  stale: boolean;
  hasResult: boolean;
  sheetName: string;
  ranAt: Date | null;
}

export function simulationBand(s: SimulationBandState): SolveBandState | null {
  if (s.error !== null) return { kind: "err", titleKey: "simulation.band.failed", text: s.error };
  if (!s.hasResult) return null;
  if (s.stale) return { kind: "off", titleKey: "simulation.band.notRun", textKey: "simulation.band.staleText" };
  return {
    kind: "ok",
    titleKey: "simulation.band.solved",
    textKey: "simulation.band.solvedText",
    params: { sheet: s.sheetName, time: formatRunTime(s.ranAt) },
  };
}
