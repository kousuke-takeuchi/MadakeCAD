// 検証結果ストア (spec §3.5)。検証はRust側の純関数で、ここは結果の保持とパネル状態のみ。

import { defineStore } from "pinia";
import { ipc, type CheckCounts, type Diagnostic, type SolveStatus } from "../ipc";
import { inRustLanguage } from "../composables/rustLanguage";
import { countClasses, type FindingClass } from "./severity";
import { useDocumentStore } from "./document";

/** 行にも件数にも出さない知らせ (前提は「計算の前提」、失敗と近似は状態の帯で見せる)。 */
const BAND_CODES = new Set(["elec.assumptions", "elec.solve_failed", "elec.approximate_mode"]);

interface VerificationState {
  diagnostics: Diagnostic[];
  /** 電気の計算の状態 (null = 結果なし)。 */
  solve: SolveStatus | null;
  assumptions: string[];
  checks: CheckCounts | null;
  /** 一部の回路だけを近似計算で判定したか。 */
  partial: boolean;
  /** 一覧に出すシート (null = すべて)。 */
  sheetFilter: string | null;
  ranAt: Date | null;
  /** 検証を始めたときの文書の revision (今と違えば結果は古い)。 */
  resultRevision: number | null;
  sheetId: string | null;
  /** 検証そのものを実行できなかった理由。 */
  error: string | null;
  panelOpen: boolean;
  running: boolean;
  /** 最後に始めた検証の番号。それより前に始めた検証の答えは使わない。 */
  runNo: number;
}

export const useVerificationStore = defineStore("verification", {
  state: (): VerificationState => ({
    diagnostics: [],
    solve: null,
    assumptions: [],
    checks: null,
    partial: false,
    sheetFilter: null,
    ranAt: null,
    resultRevision: null,
    sheetId: null,
    error: null,
    panelOpen: false,
    running: false,
    runNo: 0,
  }),

  getters: {
    /** 重さ (と未評価) ごとの件数。知らない重さは「情報」に数える。 */
    counts(state): Record<FindingClass, number> {
      return countClasses(state.diagnostics);
    },
    /**
     * 検証の後で図面が変わったか。結果のrevisionは計算した側が返した番号。画面の図面は変更の通知が
     * 遅れて届くことがあり、その間は結果より古い番号を持つので、結果より先へ進んだときだけ古いとする。
     */
    stale(state): boolean {
      return state.solve !== null && state.resultRevision !== null && useDocumentStore().revision > state.resultRevision;
    },
    /** 一覧に出すシート (null = すべて)。検証のあとで削除したシートでは絞り込まない。 */
    shownSheet(state): string | null {
      return useDocumentStore().project?.sheets.some((s) => s.id === state.sheetFilter) ? state.sheetFilter : null;
    },
    /** 問題がないと言えるか。古い結果、失敗、計算プログラムなし、未評価があるとき、検査を1つもしていないときは言えない。 */
    passed(): boolean {
      const solve = this.solve;
      if (!solve || this.stale || this.error !== null || solve.state === "failed") return false;
      if (solve.state === "not_run" && solve.cause === "no_solver") return false;
      if (this.checks && this.checks.drawing + this.checks.electrical === 0) return false;
      return this.counts.error === 0 && this.counts.warning === 0 && this.counts.unevaluated === 0;
    },
  },

  actions: {
    /**
     * 検証を実行して結果パネルを開く。sheetId=nullで全シート。失敗しても例外にせず error に残す。
     * 待つ間に別の検証が始まったら、この結果は使わずに false を返す。openPanel=false ではパネルの開閉を変えない。
     */
    async run(sheetId: string | null, openPanel = true): Promise<boolean> {
      const no = (this.runNo += 1);
      this.running = true;
      // 古い版のアプリ本体は結果にrevisionを付けないので、そのときは始めたときの図面の番号を使う
      const revisionAtStart = useDocumentStore().revision;
      try {
        const report = await inRustLanguage(() => ipc.verifyReport(sheetId));
        if (no !== this.runNo) return false;
        this.diagnostics = report.diagnostics.filter((d) => !BAND_CODES.has(d.code));
        this.solve = report.solve;
        this.assumptions = report.assumptions;
        this.checks = report.checks ?? null;
        this.partial = report.partial ?? false;
        // 1シートの検証ではそのシートを、全シートの検証では今の絞り込み (消えたシートは解除) を使う
        const known = useDocumentStore().project?.sheets.some((s) => s.id === this.sheetFilter);
        this.sheetFilter = sheetId ?? (known ? this.sheetFilter : null);
        this.ranAt = new Date();
        this.resultRevision = report.revision ?? revisionAtStart;
        this.sheetId = sheetId;
        this.error = null;
      } catch (e) {
        if (no !== this.runNo) return false;
        this.diagnostics = [];
        this.solve = null;
        this.assumptions = [];
        this.checks = null;
        this.partial = false;
        this.ranAt = null;
        this.resultRevision = null;
        this.sheetId = sheetId;
        this.error = e instanceof Error ? e.message : String(e);
      }
      this.running = false;
      if (openPanel) this.panelOpen = true;
      return true;
    },
    /** 表示言語が変わったときに、出ている結果を同じ範囲で受け取り直す。実行中の検証は、自分で新しい言語の結果を受け取る。 */
    async relocalize() {
      if (this.running || (this.solve === null && this.error === null)) return;
      await this.run(this.sheetId, false);
    },
    /** 一覧に出すシートを選ぶ。検証していないシートを選んだときは、全シートを検証し直す。 */
    async filterSheet(sheetId: string | null) {
      if (this.sheetId !== null && this.sheetId !== sheetId && !(await this.run(null))) return;
      this.sheetFilter = sheetId;
    },
    /** 検証以外の照合 (下書きと元の図) の指摘を一覧に出す。再検証すると置き換わる。 */
    showFindings(diagnostics: Diagnostic[]) {
      this.runNo += 1; // 実行中の検証の答えで上書きしない
      this.$patch({ solve: null, assumptions: [], checks: null, partial: false, sheetFilter: null });
      this.$patch({ ranAt: null, resultRevision: null, sheetId: null, error: null, running: false });
      this.diagnostics = diagnostics;
      this.panelOpen = true;
    },
    close() {
      this.panelOpen = false;
    },
  },
});
