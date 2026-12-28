// 電気の設定のダイアログの状態 (design/opendesign/screens/42-electrical-settings.html)。
// リボンのほか、ほかの画面からも `openDialog()` で開ける。「適用」で set_electrical_settings を1回実行する。
// 許容電流の表と初期値はコアから読む (画面に数値を持たない)。

import { defineStore } from "pinia";
import { inlineErrorText } from "../composables/errorText";
import { ipc, type ElectricalReference, type ElectricalSettings } from "../ipc";
import { useDocumentStore } from "./document";

/** 下書き。数値は入力中の文字列のまま持つ。 */
export interface ElectricalDraft {
  reduction: string;
  drop: string;
  voltage: string;
}

export type ElectricalField = keyof ElectricalDraft;

const toDraft = (s: ElectricalSettings): ElectricalDraft => ({
  reduction: String(s.reduction_factor),
  drop: String(s.voltage_drop_percent),
  voltage: String(s.default_source_voltage),
});

const num = (text: string) => (text.trim() === "" ? NaN : Number(text.trim()));

/** Rust側 ElectricalSettings::validate と同じ範囲。 */
const RULES: Record<ElectricalField, (v: number) => boolean> = {
  reduction: (v) => v > 0 && v <= 1,
  drop: (v) => v > 0 && v <= 100,
  voltage: (v) => v > 0 && Number.isFinite(v),
};

const same = (a: ElectricalDraft, b: ElectricalDraft) =>
  (Object.keys(RULES) as ElectricalField[]).every((k) => num(a[k]) === num(b[k]));

/** プロジェクトのいまの設定。初期値のままのプロジェクトは設定を持たないので、初期値を使う。 */
function projectDraft(reference: ElectricalReference): ElectricalDraft {
  return toDraft(useDocumentStore().project?.electrical ?? reference.defaults);
}

interface State {
  open: boolean;
  reference: ElectricalReference | null;
  draft: ElectricalDraft;
  original: ElectricalDraft;
  showTable: boolean;
  saving: boolean;
  saveError: string | null;
}

const empty = (): ElectricalDraft => ({ reduction: "", drop: "", voltage: "" });

const closed = (): State => ({
  open: false,
  reference: null,
  draft: empty(),
  original: empty(),
  showTable: false,
  saving: false,
  saveError: null,
});

export const useElectricalSettingsStore = defineStore("electricalSettings", {
  state: closed,

  getters: {
    invalid(state): ElectricalField[] {
      return (Object.keys(RULES) as ElectricalField[]).filter((k) => !RULES[k](num(state.draft[k])));
    },
    outdated(state): boolean {
      return state.open && !!state.reference && !same(state.original, projectDraft(state.reference));
    },
    canApply(state): boolean {
      if (!state.reference || state.saving) return false;
      const valid = (Object.keys(RULES) as ElectricalField[]).every((k) => RULES[k](num(state.draft[k])));
      return valid && !same(state.draft, projectDraft(state.reference));
    },
    canReset(state): boolean {
      return !!state.reference && !same(state.draft, toDraft(state.reference.defaults));
    },
  },

  actions: {
    /** ダイアログを開く。表と初期値を読めなければ開かずに例外を投げる。 */
    async openDialog() {
      const reference = await ipc.electricalReference();
      this.$patch({ ...closed(), open: true });
      this.reference = reference;
      this.draft = projectDraft(reference);
      this.original = projectDraft(reference);
    },

    cancel() {
      if (this.saving) return; // 送った編集は取り消せない
      this.$patch(closed());
    },

    update(field: ElectricalField, value: string) {
      this.saveError = null;
      this.draft[field] = value;
    },

    /** 3つの値を初期値にする。「適用」まで保存しない。 */
    reset() {
      if (!this.reference) return;
      this.saveError = null;
      this.draft = toDraft(this.reference.defaults);
    },

    toggleTable() {
      this.showTable = !this.showTable;
    },

    /** set_electrical_settingsを1回実行して閉じる。戻り値=保存したか。 */
    async apply(): Promise<boolean> {
      if (!this.open || !this.canApply || !this.reference) return false;
      const current = useDocumentStore().project?.electrical ?? this.reference.defaults;
      const settings: ElectricalSettings = {
        ...current,
        reduction_factor: num(this.draft.reduction),
        voltage_drop_percent: num(this.draft.drop),
        default_source_voltage: num(this.draft.voltage),
      };
      this.saving = true;
      this.saveError = null;
      try {
        await useDocumentStore().execute({ type: "set_electrical_settings", settings });
      } catch (e) {
        this.saveError = inlineErrorText(e, "write");
        return false;
      } finally {
        this.saving = false;
      }
      this.cancel();
      return true;
    },
  },
});
