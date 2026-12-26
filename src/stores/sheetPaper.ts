// 用紙変更ダイアログの状態 (G15)。編集はこのストアの下書き(draft)の上だけで行い、
// 保存時に set_sheet_paper コマンドを1回だけ実行する。
// モデル(document ストアのミラー)を直接書き換えてはならない。

import { defineStore } from "pinia";
import type { Orientation, PaperSize, Sheet } from "../ipc";
import { isPanelSheet, scaleFactor } from "../canvas/sheets";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";

interface SheetPaperState {
  open: boolean;
  sheetId: string | null;
  sheetName: string;
  size: PaperSize;
  orientation: Orientation;
  originalSize: PaperSize;
  originalOrientation: Orientation;
  /** 開いたシート (盤の収まりの判定に使う)。 */
  sheet: Sheet | null;
  /** 盤レイアウトシートの尺度の分母 (回路図シートは1のままで、送らない)。 */
  scale: number;
  originalScale: number;
  saving: boolean;
  error: string | null;
}

export const useSheetPaperStore = defineStore("sheetPaper", {
  state: (): SheetPaperState => ({
    open: false,
    sheetId: null,
    sheetName: "",
    size: "A3",
    orientation: "Landscape",
    originalSize: "A3",
    originalOrientation: "Landscape",
    sheet: null,
    scale: 1,
    originalScale: 1,
    saving: false,
    error: null,
  }),

  getters: {
    /** 開いた時点から内容が変わったか。 */
    dirty(state): boolean {
      return (
        state.size !== state.originalSize ||
        state.orientation !== state.originalOrientation ||
        state.scale !== state.originalScale
      );
    },
  },

  actions: {
    /** シートの現在の用紙サイズ・向きを下書きへ複製してダイアログを開く。 */
    openFor(sheet: Sheet) {
      this.sheetId = sheet.id;
      this.sheetName = sheet.name;
      this.size = sheet.size;
      this.orientation = sheet.orientation;
      this.originalSize = sheet.size;
      this.originalOrientation = sheet.orientation;
      this.sheet = sheet;
      this.scale = scaleFactor(sheet);
      this.originalScale = this.scale;
      this.error = null;
      this.open = true;
    },

    /** 編集を捨てて閉じる (コマンドは送らない)。 */
    cancel() {
      this.open = false;
      this.sheetId = null;
      this.error = null;
    },

    /**
     * ステータスバーとトーストからの尺度の切り替え。ダイアログと同じ set_sheet_paper を1回送る
     * (サイズと向きは今のまま)。同じ尺度・回路図シートには何も送らない。
     */
    async applyScale(sheetId: string, scale: number): Promise<void> {
      const doc = useDocumentStore();
      const sheet = doc.project?.sheets.find((s) => s.id === sheetId);
      if (!sheet || !isPanelSheet(sheet) || scaleFactor(sheet) === scale) return;
      try {
        await doc.execute({ type: "set_sheet_paper", sheet_id: sheetId, size: sheet.size, orientation: sheet.orientation, scale });
      } catch (e) {
        useUiStore().log(String(e), "error");
      }
    },

    /**
     * set_sheet_paperコマンドを1回実行して閉じる。既存のエンティティ座標は動かない
     * (Rust側の仕様どおり)。変更が無ければ何も送らない。
     * 失敗したら開いたままエラーを表示する。戻り値=送信したか。
     */
    async save(): Promise<boolean> {
      if (!this.sheetId || this.saving) return false;
      if (!this.dirty) {
        this.cancel();
        return false;
      }
      const doc = useDocumentStore();
      this.saving = true;
      this.error = null;
      try {
        await doc.execute({
          type: "set_sheet_paper",
          sheet_id: this.sheetId,
          size: this.size,
          orientation: this.orientation,
          ...(isPanelSheet(this.sheet) ? { scale: this.scale } : {}),
        });
      } catch (e) {
        this.error = String(e);
        return false;
      } finally {
        this.saving = false;
      }
      this.cancel();
      return true;
    },
  },
});
