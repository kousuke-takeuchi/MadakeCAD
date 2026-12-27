// 線番自動採番ダイアログの状態 (仕様: docs/internal/specs/m2-drawing-parity.md §2)。
// 選んだ内容は renumber_wires コマンド1回に変換して実行する (undo一発で戻る)。
// モデル(document ストアのミラー)を直接書き換えてはならない。

import { defineStore } from "pinia";
import { ipc, type Command, type NumberCounts, type Patch, type Sheet } from "../ipc";
import { useDocumentStore } from "./document";

/** 採番の対象範囲。 */
export type NumberingScope = "project" | "sheet" | "selection";

interface WireNumbersState {
  open: boolean;
  sheetId: string | null;
  scope: NumberingScope;
  mode: RenumberMode;
  /** ダイアログを開いたときに選んでいた配線。 */
  selected: string[];
  /** 対象の状態ごとの件数 (問い合わせ中は null)。 */
  counts: NumberCounts | null;
  /** 「線番の状態の変更」を開いている。 */
  stateOpen: boolean;
  /** 「線番の書式」を開いている。 */
  formatOpen: boolean;
  /** プロパティの線番欄へ移る要求の回数 (F2・右クリックメニュー)。 */
  focusRequest: number;
  sheetName: string;
  running: boolean;
  error: string | null;
  /** 直前の採番で変わった、付いていた線番 (「前→後」の形)。 */
  changed: string[];
  /** 直前の採番で線番を書いた、対象のほかのシートの名前。 */
  otherSheets: string[];
}

export type RenumberMode = "append" | "except_manual" | "renumber";

/** 採番したネット数 = patchで書き換わった線番の種類数 (番号が同じで状態だけ変わったものも数える)。 */
function numberedNetCount(patch: Patch): number {
  const nets = new Set<string>();
  for (const op of patch.ops) {
    if (op.op === "wire_number_upserted") nets.add(op.number.text.trim());
    if (op.op !== "entity_upserted") continue;
    if (op.entity.kind !== "wire") continue;
    const net = (op.entity.net ?? "").trim();
    if (net) nets.add(net);
  }
  return nets.size;
}

export const useWireNumbersStore = defineStore("wireNumbers", {
  state: (): WireNumbersState => ({
    open: false,
    sheetId: null,
    sheetName: "",
    scope: "project",
    mode: "append",
    selected: [],
    counts: null,
    stateOpen: false,
    formatOpen: false,
    focusRequest: 0,
    running: false,
    error: null,
    changed: [],
    otherSheets: [],
  }),

  getters: {
    /** 対象のシート (プロジェクト全体は null)。 */
    targetSheet(state): string | null {
      return state.scope === "project" ? null : state.sheetId;
    },
    targetWires(state): string[] {
      return state.scope === "selection" ? state.selected : [];
    },
    /** 実行するコマンド。シートが無ければnull。 */
    command(state): Command | null {
      if (!state.sheetId) return null;
      const wires = this.targetWires;
      return {
        type: "renumber_wires",
        sheet_id: this.targetSheet,
        mode: state.mode,
        ...(wires.length ? { wires } : {}),
      };
    },
    /** いまの対象と方式で、採番するものがある。 */
    canRun(state): boolean {
      const c = state.counts;
      if (!c) return false;
      if (state.mode === "append") return c.changes;
      return c.unnumbered + c.auto + (state.mode === "renumber" ? c.manual : 0) > 0;
    },
  },

  actions: {
    /** 対象シートと選んでいる配線を覚えて、既定値でダイアログを開く。 */
    openFor(sheet: Sheet, selected: string[] = []) {
      this.sheetId = sheet.id;
      this.sheetName = sheet.name;
      this.scope = "project";
      this.mode = "append";
      this.selected = selected;
      this.counts = null;
      this.error = null;
      this.open = true;
    },

    /** 対象の件数を問い合わせる。待つ間に対象が変わった答えは使わない。 */
    async refreshCounts() {
      const sheetId = this.targetSheet;
      const wires = this.targetWires;
      this.counts = null;
      try {
        const counts = await ipc.getWireNumberCounts(sheetId, wires);
        if (sheetId === this.targetSheet && wires.join() === this.targetWires.join()) this.counts = counts;
      } catch (e) {
        this.error = String(e);
      }
    },

    /** 「線番の状態の変更」を開く。 */
    openState(sheet: Sheet, selected: string[] = []) {
      this.sheetId = sheet.id;
      this.sheetName = sheet.name;
      this.selected = selected;
      this.stateOpen = true;
    },

    /** 「線番の書式」を開く。自動採番のダイアログの上には重ねない。 */
    openFormat() {
      this.open = false;
      this.formatOpen = true;
    },

    cancel() {
      this.open = false;
      this.error = null;
    },

    /**
     * renumber_wiresコマンドを1回実行して閉じる。
     * 戻り値=採番したネット数 (実行しなかった・失敗したときはnull)。
     */
    async run(): Promise<number | null> {
      const command = this.command;
      if (!command || this.running) return null;
      this.running = true;
      this.error = null;
      try {
        const patch = await useDocumentStore().execute(command);
        this.open = false;
        this.changed = (patch.renumbered?.changed ?? []).map((c) => `${c.old}→${c.new}`);
        this.otherSheets = patch.renumbered?.other_sheets ?? [];
        return numberedNetCount(patch);
      } catch (e) {
        this.error = String(e);
        return null;
      } finally {
        this.running = false;
      }
    },
  },
});
