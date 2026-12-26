// 電線品番表ダイアログの状態 (design/opendesign/screens/28-wire-part-table.html)。
// 編集はこのストアの下書き(draft)の上だけで行い、保存時に set_wire_parts コマンドを
// 1回だけ実行する (undo一発)。CSVの解析と書き出しはRust側の規則をそのまま使う。

import { defineStore } from "pinia";
import { colorKey, SQ_EPS, WIRE_COLORS } from "../canvas/wireParts";
import { colorJa } from "../canvas/wireNotes";
import { inlineErrorText } from "../composables/errorText";
import { ipc, type WirePart } from "../ipc";
import { useDocumentStore } from "./document";

/** 下書きの1行。線径は入力中の文字列のまま持つ。 */
export interface WirePartRow {
  color: string;
  sq: string;
  partNo: string;
  note: string;
}

export type WirePartField = "color" | "sq" | "partNo";

/** 保存していない色名の表記を、一覧の線色のキーへ読み替える (一覧に無ければnull)。 */
export function colorKeyOf(color: string): (typeof WIRE_COLORS)[number] | null {
  const key = colorKey(color);
  return WIRE_COLORS.find((c) => colorKey(c) === key) ?? null;
}

/** 一覧から選んだ線色を表に入れる値 (CSVの書き方に合わせて日本語の色名)。 */
export function colorValueOf(key: string): string {
  return colorJa(key);
}

const toSq = (text: string): number => (text.trim() === "" ? NaN : Number(text.trim()));
const validSq = (sq: number) => Number.isFinite(sq) && sq > 0;

const toRow = (p: WirePart): WirePartRow => ({
  color: p.color,
  sq: String(p.sq),
  partNo: p.part_no,
  note: p.note ?? "",
});

const toPart = (r: WirePartRow): WirePart => ({
  part_no: r.partNo.trim(),
  color: r.color.trim(),
  sq: toSq(r.sq),
  note: r.note.trim(),
});

/** 同じ線色と線径か (引き当てと同じ比較)。 */
function sameWire(a: { color: string; sq: number }, b: { color: string; sq: number }): boolean {
  return colorKey(a.color) === colorKey(b.color) && Math.abs(a.sq - b.sq) < SQ_EPS;
}

/** 2つの表が同じ内容か (保存する値で比べる)。 */
const sameTable = (a: WirePartRow[], b: WirePartRow[]) =>
  JSON.stringify(a.map(toPart)) === JSON.stringify(b.map(toPart));

/** プロジェクトのいまの表。 */
const projectRows = () => (useDocumentStore().project?.wire_parts ?? []).map(toRow);

interface WirePartTableState {
  open: boolean;
  draft: WirePartRow[];
  /** 開いた時点 (警告したあとはその時点) のプロジェクトの表。ほかの操作による変更の判定に使う。 */
  original: WirePartRow[];
  /** 開いている間に、プロジェクトの表がほかの操作で変わったと警告したか。 */
  outdated: boolean;
  selected: number | null;
  /** 直前のCSV読み込みの行数 (知らせを出すあいだ)。 */
  imported: number | null;
  importError: string | null;
  saveError: string | null;
  exportError: string | null;
  saving: boolean;
}

function closed(): WirePartTableState {
  return {
    open: false,
    draft: [],
    original: [],
    outdated: false,
    selected: null,
    imported: null,
    importError: null,
    saveError: null,
    exportError: null,
    saving: false,
  };
}

export const useWirePartTableStore = defineStore("wirePartTable", {
  state: closed,

  getters: {
    errors(state): { row: number; field: WirePartField }[] {
      return state.draft.flatMap((r, row) => {
        const fields: WirePartField[] = [];
        if (!r.color.trim()) fields.push("color");
        if (!validSq(toSq(r.sq))) fields.push("sq");
        if (!r.partNo.trim()) fields.push("partNo");
        return fields.map((field) => ({ row, field }));
      });
    },
    /** 先の行と同じ線色と線径を持つ行 (品番は先の行が使われる)。 */
    duplicates(state): { row: number; first: number }[] {
      const parts = state.draft.map(toPart);
      return parts.flatMap((p, row) => {
        if (!p.color || !validSq(p.sq)) return [];
        const first = parts.findIndex((q) => sameWire(p, q));
        return first < row ? [{ row, first }] : [];
      });
    },
    /** 行ごとの「図面で使用」。重複する行は引き当てに使われないので付けない。 */
    used(state): boolean[] {
      const wires = (useDocumentStore().project?.sheets ?? []).flatMap((s) =>
        Object.values(s.entities).flatMap((e) => (e.kind === "wire" ? [e] : [])),
      );
      const parts = state.draft.map(toPart);
      return parts.map(
        (p, row) =>
          !!p.color &&
          validSq(p.sq) &&
          parts.findIndex((q) => sameWire(p, q)) === row &&
          wires.some((w) => sameWire(p, w)),
      );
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
      this.$patch(closed());
      this.draft = [];
      this.original = [];
    },

    edited() {
      this.imported = null;
      this.importError = null;
      this.saveError = null;
      this.exportError = null;
    },

    addRow() {
      this.edited();
      this.draft.push({ color: "", sq: "", partNo: "", note: "" });
      this.selected = this.draft.length - 1;
    },

    updateRow(index: number, patch: Partial<WirePartRow>) {
      const row = this.draft[index];
      if (!row) return;
      this.edited();
      Object.assign(row, patch);
    },

    removeRow(index: number) {
      if (index < 0 || index >= this.draft.length) return;
      this.edited();
      this.draft.splice(index, 1);
      this.selected = null;
    },

    /** CSVを読み込んで表の内容を置き換える。読めなければ表は変えない。 */
    async importCsv(csv: string) {
      this.edited();
      try {
        const rows = await ipc.parseWirePartsCsv(csv);
        if (!this.open) return;
        this.draft = rows.map(toRow);
        this.selected = null;
        this.imported = rows.length;
      } catch (e) {
        // ブラウザ検証モードはHTTPの状態が前に付くので外してから判定する
        this.importError = inlineErrorText(String(e).replace(/^(Error: )?Link API \d+: /, ""), "read");
      }
    },

    /** 表示中の行 (保存していない変更を含む) をCSVに書き出す。 */
    async exportCsv(path: string): Promise<boolean> {
      if (this.errors.length > 0) return false;
      this.exportError = null;
      try {
        await ipc.exportWirePartsCsv(this.draft.map(toPart), path);
        return true;
      } catch (e) {
        this.exportError = inlineErrorText(e, "write");
        return false;
      }
    },

    /**
     * set_wire_partsを1回実行して閉じる。戻り値=保存した行数 (未送信ならnull)。
     * 表がほかの操作で変わっていたら、送らずに警告する (もう一度呼ぶと置き換える)。
     */
    async save(): Promise<number | null> {
      if (this.saving || this.errors.length > 0) return null;
      const current = projectRows();
      if (sameTable(this.draft, current)) {
        this.cancel();
        return null;
      }
      if (!sameTable(this.original, current)) {
        this.original = current;
        this.outdated = true;
        return null;
      }
      const wire_parts = this.draft.map(toPart);
      this.saving = true;
      this.saveError = null;
      try {
        await useDocumentStore().execute({ type: "set_wire_parts", wire_parts });
      } catch (e) {
        this.saveError = String(e);
        return null;
      } finally {
        this.saving = false;
      }
      this.cancel();
      return wire_parts.length;
    },
  },
});
