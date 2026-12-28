// 端末処理のルールのダイアログの状態 (design/opendesign/screens/38-termination-rules.html)。
// 編集は下書きの上だけで行い、「保存」で set_termination_rules を1回実行する (元に戻す1回で戻る)。

import { defineStore } from "pinia";
import { SQ_EPS } from "../canvas/wireParts";
import { inlineErrorText } from "../composables/errorText";
import type { EndKind, TerminationRule } from "../ipc";
import { useDocumentStore } from "./document";

/** 下書きの1行。数値は入力中の文字列のまま持つ。 */
export interface RuleRow {
  sqMin: string;
  sqMax: string;
  /** 端子台の端子の種類。空は「すべて」。 */
  terminalKind: string;
  treatment: EndKind;
  partNo: string;
  strip: string;
}

export type RuleField = "sqMin" | "sqMax" | "strip";

export interface RuleError {
  row: number;
  kind: "range" | "sq" | "strip";
  fields: RuleField[];
}

/** 使用されない行。`all`は、先の行がすべての接続に合うか。 */
export interface UnusedRule {
  row: number;
  first: number;
  all: boolean;
}

const toRow = (r: TerminationRule): RuleRow => ({
  sqMin: r.sq_min == null ? "" : String(r.sq_min),
  sqMax: r.sq_max == null ? "" : String(r.sq_max),
  terminalKind: r.terminal_kind ?? "",
  treatment: r.treatment.kind,
  partNo: r.treatment.part_no ?? "",
  strip: r.treatment.strip_mm == null ? "" : String(r.treatment.strip_mm),
});

/** 空欄はundefined、数値でない文字はNaN。 */
const num = (text: string): number | undefined => (text.trim() === "" ? undefined : Number(text.trim()));

const toRule = (r: RuleRow): TerminationRule => {
  const min = num(r.sqMin);
  const max = num(r.sqMax);
  const strip = num(r.strip);
  const partNo = r.partNo.trim();
  return {
    ...(min === undefined ? {} : { sq_min: min }),
    ...(max === undefined ? {} : { sq_max: max }),
    ...(r.terminalKind ? { terminal_kind: r.terminalKind } : {}),
    treatment: {
      kind: r.treatment,
      ...(partNo ? { part_no: partNo } : {}),
      ...(strip === undefined ? {} : { strip_mm: strip }),
    },
  };
};

const projectRows = () => (useDocumentStore().project?.termination_rules ?? []).map(toRow);

const sameRules = (a: RuleRow[], b: RuleRow[]) => JSON.stringify(a.map(toRule)) === JSON.stringify(b.map(toRule));

/** 行の内容の誤り。 */
function rowErrors(r: RuleRow, row: number): RuleError[] {
  const out: RuleError[] = [];
  const bad = (v: number | undefined) => v !== undefined && !(Number.isFinite(v) && v >= 0);
  const min = num(r.sqMin);
  const max = num(r.sqMax);
  const badSq: RuleField[] = [...(bad(min) ? ["sqMin" as const] : []), ...(bad(max) ? ["sqMax" as const] : [])];
  if (badSq.length) out.push({ row, kind: "sq", fields: badSq });
  else if (min !== undefined && max !== undefined && min > max) {
    out.push({ row, kind: "range", fields: ["sqMin", "sqMax"] });
  }
  const strip = num(r.strip);
  if (strip !== undefined && !(Number.isFinite(strip) && strip > 0)) out.push({ row, kind: "strip", fields: ["strip"] });
  return out;
}

/** 行`a`に合う接続が、行`b`に合う接続をすべて含むか (Rust側 TerminationRule::matches と同じ条件)。 */
function covers(a: TerminationRule, b: TerminationRule): boolean {
  if (a.terminal_kind && a.terminal_kind !== b.terminal_kind) return false;
  if (a.sq_min === undefined && a.sq_max === undefined) return true;
  // 線径の条件がある行は、線径が未入力の接続に合わない
  if (b.sq_min === undefined && b.sq_max === undefined) return false;
  const lower = a.sq_min === undefined || (b.sq_min !== undefined && b.sq_min >= a.sq_min - SQ_EPS);
  const upper = a.sq_max === undefined || (b.sq_max !== undefined && b.sq_max <= a.sq_max + SQ_EPS);
  return lower && upper;
}

interface State {
  open: boolean;
  draft: RuleRow[];
  /** 開いた時点のプロジェクトのルール。ほかの操作による変更の判定に使う。 */
  original: RuleRow[];
  selected: number | null;
  saving: boolean;
  saveError: string | null;
}

const closed = (): State => ({ open: false, draft: [], original: [], selected: null, saving: false, saveError: null });

export const useTerminationRulesStore = defineStore("terminationRules", {
  state: closed,

  getters: {
    errors(state): RuleError[] {
      return state.draft.flatMap(rowErrors);
    },
    unused(state): UnusedRule[] {
      const rules = state.draft.map(toRule);
      return rules.flatMap((rule, row) => {
        if (rowErrors(state.draft[row], row).length) return [];
        const first = rules.findIndex((r, i) => i < row && !rowErrors(state.draft[i], i).length && covers(r, rule));
        if (first < 0) return [];
        const a = rules[first];
        const all = !a.terminal_kind && a.sq_min === undefined && a.sq_max === undefined;
        return [{ row, first, all }];
      });
    },
    /** 開いている間に、プロジェクトのルールがほかの操作で変わったか。 */
    outdated(state): boolean {
      return state.open && !sameRules(state.original, projectRows());
    },
    canSave(state): boolean {
      return !state.saving && state.draft.flatMap(rowErrors).length === 0 && !sameRules(state.draft, projectRows());
    },
  },

  actions: {
    openDialog() {
      this.$patch({ ...closed(), open: true });
      this.draft = projectRows();
      this.original = projectRows();
    },

    /** 編集を捨てて閉じる (コマンドは送らない)。 */
    cancel() {
      if (this.saving) return; // 送った編集は取り消せない
      this.$patch(closed());
      this.draft = [];
      this.original = [];
    },

    addRow() {
      this.saveError = null;
      this.draft.push({ sqMin: "", sqMax: "", terminalKind: "", treatment: "ferrule", partNo: "", strip: "" });
      this.selected = this.draft.length - 1;
    },

    updateRow(index: number, patch: Partial<RuleRow>) {
      const row = this.draft[index];
      if (!row) return;
      this.saveError = null;
      Object.assign(row, patch);
    },

    removeRow(index: number) {
      if (index < 0 || index >= this.draft.length) return;
      this.saveError = null;
      this.draft.splice(index, 1);
      this.selected = null;
    },

    /** 行を1つ上 (-1) か下 (+1) へ移動する。 */
    moveRow(index: number, step: -1 | 1) {
      const to = index + step;
      if (index < 0 || index >= this.draft.length || to < 0 || to >= this.draft.length) return;
      this.saveError = null;
      const [row] = this.draft.splice(index, 1);
      this.draft.splice(to, 0, row);
      this.selected = to;
    },

    /** set_termination_rulesを1回実行して閉じる。戻り値=保存した行数 (送らなければnull)。 */
    async save(): Promise<number | null> {
      if (!this.open || !this.canSave) return null;
      const rules = this.draft.map(toRule);
      this.saving = true;
      this.saveError = null;
      try {
        await useDocumentStore().execute({ type: "set_termination_rules", rules });
      } catch (e) {
        this.saveError = inlineErrorText(e, "write");
        return null;
      } finally {
        this.saving = false;
      }
      this.cancel();
      return rules.length;
    },
  },
});
