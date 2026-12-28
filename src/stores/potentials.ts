// ネットの電位。一覧 (下部のパネル) とプロパティの「電位」が同じ読み込み結果を使う。
// 読み込むのは使う側が ensure() を呼んだときだけで、図面が変わっていなければ読み直さない。

import { defineStore } from "pinia";
import { markRaw } from "vue";
import { ipc, type PotentialRow } from "../ipc";
import { i18n } from "../i18n";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";

/** 一覧の絞り込み。バッジを押すと、その区分だけを表示する。 */
export type PotentialFilter = "unset" | "conflict";

interface PotentialsState {
  rows: PotentialRow[];
  /** `rows`を読み込んだときの図面の版 (null = 未読み込み)。 */
  revision: number | null;
  /** 読み込みに失敗した図面の版。同じ版は、一覧を開き直すまで読み直さない。 */
  failedRevision: number | null;
  panelOpen: boolean;
  sheetFilter: string | null;
  only: PotentialFilter | null;
  /** 内訳を開いている不一致の行 (undefined = 最初の不一致、null = すべて閉じる)。 */
  openKey: string | null | undefined;
  selectedKey: string | null;
}

export const isConflict = (r: PotentialRow) => !!r.conflicted;
export const isUnset = (r: PotentialRow) => !r.conflicted && (r.origin === "unknown" || (r.kind === "unknown" && r.origin !== "entered"));

/**
 * 行の識別子。名前のないネットの自動の名前はシートごとに重なることがあるので、要素を添える。
 * `targets`の先頭は電位を指定すると変わるので、ラベルか配線があればそれを使う。
 */
export const rowKey = (r: PotentialRow) => `${r.name}|${r.labels[0]?.entity_id ?? Object.values(r.wires)[0]?.[0] ?? r.targets[0]?.entity_id ?? ""}`;

const rank = (r: PotentialRow) => (isConflict(r) ? 0 : !isUnset(r) ? 1 : r.unnamed ? 3 : 2);

const byName = new Intl.Collator(undefined, { numeric: true });

/** 不一致、決定した電位、未設定、名前のないネットの順。同じ区分は名前順。 */
export function sortRows(rows: PotentialRow[]): PotentialRow[] {
  return [...rows].sort((a, b) => rank(a) - rank(b) || byName.compare(a.name, b.name));
}

/** その要素 (ラベル、印、配線) が載っているネット。 */
export function rowOfEntity(rows: PotentialRow[], sheetId: string, entityId: string): PotentialRow | null {
  const same = (ref: { sheet_id: string; entity_id: string }) => ref.entity_id === entityId && ref.sheet_id === sheetId;
  return rows.find((r) => r.labels.some(same) || !!r.wires[sheetId]?.includes(entityId)) ?? null;
}

let pending: Promise<void> | null = null;

export const usePotentialsStore = defineStore("potentials", {
  state: (): PotentialsState => ({
    rows: [],
    revision: null,
    failedRevision: null,
    panelOpen: false,
    sheetFilter: null,
    only: null,
    openKey: undefined,
    selectedKey: null,
  }),

  getters: {
    /** 一覧に出すシート (null = すべて)。削除したシートでは絞り込まない。 */
    shownSheet(state): string | null {
      return useDocumentStore().project?.sheets.some((s) => s.id === state.sheetFilter) ? state.sheetFilter : null;
    },
    /** シートの絞り込みを通った行 (並べ替え済み)。件数はこの中を数える。 */
    onSheet(state): PotentialRow[] {
      const sheet = this.shownSheet;
      return sortRows(sheet ? state.rows.filter((r) => r.sheet_ids.includes(sheet)) : state.rows);
    },
    visible(state): PotentialRow[] {
      if (!state.only) return this.onSheet;
      return this.onSheet.filter(state.only === "unset" ? isUnset : isConflict);
    },
    openRow(state): string | null {
      if (state.openKey === null) return null;
      // 開いていた不一致が解消したら、残りの最初の不一致を開く
      const conflicts = this.visible.filter(isConflict).map(rowKey);
      return conflicts.find((key) => key === state.openKey) ?? conflicts[0] ?? null;
    },
  },

  actions: {
    /**
     * いまの版の図面の電位を読み込む。読み込み中に呼んでも要求は重ねず、待つ間に図面が変わったら
     * 読み終えてからもう一度だけ読む。
     */
    ensure(): Promise<void> {
      if (pending) return pending;
      const doc = useDocumentStore();
      if (this.revision === doc.revision || this.failedRevision === doc.revision) return Promise.resolve();
      pending = (async () => {
        try {
          while (this.revision !== doc.revision) {
            const asked = doc.revision;
            const list = await ipc.potentialList();
            this.rows = markRaw(list.nets);
            this.revision = asked;
          }
        } catch (e) {
          // 前の内容を残し、読めなかったことを知らせる。次に図面が変わったら読み直す
          this.failedRevision = doc.revision;
          useUiStore().log(i18n.global.t("potential.loadFailedLog", { message: String(e) }), "error");
        } finally {
          pending = null;
        }
      })();
      return pending;
    },

    open() {
      if (!this.panelOpen) {
        this.openKey = undefined;
        this.failedRevision = null;
      }
      this.panelOpen = true;
    },
    close() {
      this.panelOpen = false;
    },
    /** 「電位の一覧で確認」。絞り込みを解いて、そのネットの行を開く。 */
    reveal(row: PotentialRow) {
      this.panelOpen = true;
      this.only = null;
      this.sheetFilter = null;
      this.openKey = rowKey(row);
      this.selectedKey = rowKey(row);
    },
    toggleFilter(filter: PotentialFilter) {
      this.only = this.only === filter ? null : filter;
    },
    filterSheet(sheetId: string | null) {
      this.sheetFilter = sheetId;
    },
  },
});
