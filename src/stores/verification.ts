// 検証結果ストア (spec §3.5)。検証はRust側の純関数で、ここは結果の保持とパネル状態のみ。

import { defineStore } from "pinia";
import { ipc, type Diagnostic } from "../ipc";
import { countSeverities, type Severity } from "./severity";

interface VerificationState {
  diagnostics: Diagnostic[];
  panelOpen: boolean;
  running: boolean;
}

export const useVerificationStore = defineStore("verification", {
  state: (): VerificationState => ({
    diagnostics: [],
    panelOpen: false,
    running: false,
  }),

  getters: {
    /** 重さごとの件数 (知らない重さは「情報」に数える)。 */
    counts(state): Record<Severity, number> {
      return countSeverities(state.diagnostics);
    },
  },

  actions: {
    /** 検証を実行して結果パネルを開く。sheetId=nullで全シート。 */
    async run(sheetId: string | null) {
      this.running = true;
      try {
        this.diagnostics = await ipc.verify(sheetId);
        this.panelOpen = true;
      } finally {
        this.running = false;
      }
    },
    close() {
      this.panelOpen = false;
    },
  },
});
