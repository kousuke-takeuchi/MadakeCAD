// プロパティの「端子の容量」の行と、ダイアログの状態 (design/opendesign/screens/38-termination-rules.html)。
// 保存先は部品DBで元に戻せない。「図面の部品にも反映する」は、部品DBに保存できたあとに図面を1回で書き換える。

import { defineStore } from "pinia";
import { capacityCommands, placedParts } from "../components/terminalCapacity";
import { ipc } from "../ipc";
import { useDocumentStore } from "./document";
import { usePartsStore } from "./parts";

/** 読み込みの順番。後から始めた読み込みがあれば、古い結果は捨てる。 */
let rowSeq = 0;

const text = (v: number | null | undefined) => (v == null ? "" : String(v));
/** 空欄はnull。 */
const num = (s: string): number | null => (s.trim() === "" ? null : Number(s.trim()));

const validWires = (v: number | null) => v === null || (Number.isInteger(v) && v >= 1 && v <= 0xffffffff);
const validSq = (v: number | null) => v === null || (Number.isFinite(v) && v > 0);

export const useTerminalCapacityStore = defineStore("terminalCapacity", {
  state: () => ({
    /** `wires`と`sq`は部品DBの値 (登録があるときだけ)。 */
    row: null as { partNo: string; registered: boolean; wires?: string; sq?: string } | null,
    open: false,
    partNo: "",
    wires: "",
    sq: "",
    original: { wires: "", sq: "" },
    reflect: true,
    saving: false,
    /** 部品DBへの保存の失敗 (図面は変えていない)。 */
    saveFailed: false,
    /** 部品DBには保存できたが、図面に反映できなかった。 */
    applyFailed: false,
  }),

  getters: {
    wiresBad: (state) => !validWires(num(state.wires)),
    sqBad: (state) => !validSq(num(state.sq)),
    /** この図面の同じ型番の部品の個数。 */
    count(state): number {
      return placedParts(useDocumentStore().project, state.partNo).count;
    },
    canSave(state): boolean {
      const wires = num(state.wires);
      const sq = num(state.sq);
      if (!state.open || state.saving || !validWires(wires) || !validSq(sq)) return false;
      if (wires !== num(state.original.wires) || sq !== num(state.original.sq)) return true;
      // 部品DBが同じでも、図面の部品の値が違えば反映できる
      return state.reflect && capacityCommands(useDocumentStore().project, state.partNo, wires, sq).length > 0;
    },
  },

  actions: {
    /** 型番が部品DBにあるかを読む。型番が空か、DBを読めなければ行を出さない。 */
    async loadRow(partNo: string) {
      const seq = ++rowSeq;
      if (this.row?.partNo !== partNo) this.row = null;
      if (!partNo) return;
      try {
        const part = await ipc.getPart(partNo);
        if (seq !== rowSeq) return;
        this.row = part
          ? { partNo, registered: true, wires: text(part.terminal_max_wires), sq: text(part.terminal_max_sq) }
          : { partNo, registered: false };
      } catch {
        if (seq === rowSeq) this.row = null;
      }
    },

    async openFor(partNo: string) {
      const part = await ipc.getPart(partNo).catch(() => null);
      if (!part) return this.loadRow(partNo);
      this.partNo = part.part_no;
      this.wires = text(part.terminal_max_wires);
      this.sq = text(part.terminal_max_sq);
      this.original = { wires: this.wires, sq: this.sq };
      this.reflect = true;
      this.saving = false;
      this.saveFailed = false;
      this.applyFailed = false;
      this.open = true;
    },

    edit(patch: { wires?: string; sq?: string; reflect?: boolean }) {
      this.saveFailed = false;
      this.applyFailed = false;
      Object.assign(this, patch);
    },

    /** 閉じる。保存中は、取り消せない保存を取り消したように見せないため閉じない。 */
    cancel() {
      if (!this.saving) this.open = false;
    },

    /**
     * 部品DBに保存し、指定があれば図面の同じ型番の部品を1回の編集で書き換える。
     * 戻り値=書き換えたシンボルの数 (保存できなければnull)。
     */
    async save(): Promise<number | null> {
      if (!this.canSave) return null;
      // 保存を始めたときの内容だけを使う (部品DBへの保存を待つ間に画面の状態が変わっても混ざらない)
      const { partNo, reflect } = this;
      const saved = { wires: this.wires, sq: this.sq };
      const wires = num(saved.wires);
      const sq = num(saved.sq);
      this.saving = true;
      this.saveFailed = false;
      this.applyFailed = false;
      try {
        try {
          await ipc.setPartTerminalCapacity(partNo, wires, sq);
        } catch {
          this.saveFailed = true;
          return null;
        }
        this.original = saved;
        usePartsStore().changed();
        const store = useDocumentStore();
        const commands = reflect ? capacityCommands(store.project, partNo, wires, sq) : [];
        try {
          await store.executeBatch(commands);
        } catch {
          this.applyFailed = true;
          return null;
        }
        this.open = false;
        return commands.length;
      } finally {
        this.saving = false;
      }
    },
  },
});
