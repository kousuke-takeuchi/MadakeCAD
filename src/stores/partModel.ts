// 部品の3Dモデル (画面29): プロパティの行と設定ダイアログの状態。
// 値は図面ではなく部品DBの型番に登録するため、Commandエンジンは通らない (元に戻せない)。

import { defineStore } from "pinia";
import { modelPathError, type ModelPathError } from "../components/partModel";
import { ipc } from "../ipc";

export interface PartModelRowState {
  partNo: string;
  /** 型番が部品DBにあるか。 */
  registered: boolean;
  path: string;
  /** 登録したファイルがこのコンピュータに無い。 */
  missing: boolean;
}

/** 読み込みの順番。後から始めた読み込みがあれば、古い結果は捨てる。 */
let rowSeq = 0;
let checkSeq = 0;

export const usePartModelStore = defineStore("partModel", {
  state: () => ({
    row: null as PartModelRowState | null,
    open: false,
    partNo: "",
    path: "",
    original: "",
    missing: false,
    saving: false,
    error: null as string | null,
  }),

  getters: {
    pathError(state): ModelPathError | null {
      return modelPathError(state.path.trim());
    },
    canSave(state): boolean {
      const path = state.path.trim();
      return !state.saving && path !== state.original && modelPathError(path) === null;
    },
  },

  actions: {
    /** 選択中の型番の行を部品DBから読む。型番が空か、DBを読めなければ行を出さない。 */
    async loadRow(partNo: string) {
      const seq = ++rowSeq;
      if (this.row?.partNo !== partNo) this.row = null;
      if (!partNo) return;
      try {
        const part = await ipc.getPart(partNo);
        const path = part?.model_3d ?? "";
        const missing = path !== "" && !(await ipc.partModelExists(path));
        if (seq === rowSeq) this.row = { partNo, registered: part !== null, path, missing };
      } catch {
        if (seq === rowSeq) this.row = null;
      }
    },

    async openFor(partNo: string) {
      const part = await ipc.getPart(partNo).catch(() => null);
      if (!part) return;
      this.partNo = partNo;
      this.original = part.model_3d;
      this.error = null;
      this.saving = false;
      this.open = true;
      await this.setPath(part.model_3d);
    },

    async setPath(path: string) {
      this.path = path;
      this.missing = false;
      this.error = null;
      const seq = ++checkSeq;
      const trimmed = path.trim();
      if (!trimmed || modelPathError(trimmed)) return;
      const exists = await ipc.partModelExists(trimmed).catch(() => true);
      if (seq === checkSeq) this.missing = !exists;
    },

    cancel() {
      this.open = false;
      this.error = null;
    },

    /** 3Dモデルのパスだけを書き込んで閉じる。戻り値=書き込んだか。 */
    async save(): Promise<boolean> {
      if (!this.open || !this.canSave) return false;
      this.saving = true;
      this.error = null;
      try {
        await ipc.setPartModel3d(this.partNo, this.path.trim());
      } catch (e) {
        this.error = String(e);
        return false;
      } finally {
        this.saving = false;
      }
      this.cancel();
      if (this.row?.partNo === this.partNo) await this.loadRow(this.partNo);
      return true;
    },
  },
});
