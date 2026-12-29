// デバイスナビゲータ (左パネル「デバイス」タブ, spec §10) の状態。
//
// ツリーの中身はRust側 (madake-base/src/search.rs の `device_tree`) が作る。ここは
// 「読み込み・折りたたみ・選択行・削除」だけを持つ。削除もCommandエンジン経由なので
// Cmd+Zで戻せる (アーキテクチャの絶対原則)。

import { defineStore } from "pinia";
import { deviceDeleteIds, deviceRows, type DeviceFilter, type DeviceRow } from "../canvas/deviceTree";
import { ipc, type Command, type DeviceNode } from "../ipc";
import { useDocumentStore } from "./document";

interface DevicesState {
  devices: DeviceNode[];
  /** 折りたたんでいるデバイスの参照記号。 */
  collapsed: Set<string>;
  /** 選択中の行のキー (`参照記号` または `参照記号#シンボルと端子`)。 */
  selectedKey: string | null;
  loading: boolean;
  /** 最後に読み込んだときのドキュメントrevision (図面が変わったら読み直す)。 */
  revision: number;
  /** 最後に始めた読み込みの番号 (遅れて届いた前の図面のツリーを捨てる)。 */
  loadRun: number;
  /** ツリーの絞り込み (すべて / 未配置あり / 配置済み)。 */
  filter: DeviceFilter;
}

/** ツリーの行のキー (選択状態の保持に使う)。 */
export function rowKey(row: DeviceRow): string {
  if (row.type === "device") return row.reference;
  if (row.type === "unplaced") return `${row.reference}#u${row.index}`;
  // 行の順番は編集で変わるので、描いているシンボルで見分ける (1つのブロックが複数の機能を持つこともある)
  return `${row.reference}#${row.fn.entity_id}/${row.fn.terminals}`;
}

export const useDevicesStore = defineStore("devices", {
  state: (): DevicesState => ({
    devices: [],
    collapsed: new Set<string>(),
    selectedKey: null,
    loading: false,
    revision: -1,
    loadRun: 0,
    filter: "all",
  }),

  getters: {
    /** 折りたたみを反映した描画用の行 (親=デバイス、子=機能)。 */
    rows(state): DeviceRow[] {
      return deviceRows(state.devices, state.collapsed, state.filter);
    },
    count(state): number {
      return state.devices.length;
    },
  },

  actions: {
    /** ツリーを読み込む。図面が変わっていなければ何もしない (`force`で強制)。 */
    async load(force = false) {
      const revision = useDocumentStore().revision;
      if (!force && this.revision === revision) return;
      const run = ++this.loadRun;
      this.loading = true;
      try {
        const devices = await ipc.getDeviceTree();
        if (run !== this.loadRun) return;
        this.devices = devices;
        this.revision = revision;
      } finally {
        if (run === this.loadRun) this.loading = false;
      }
    },

    /** デバイス行の ▾ / ▸ の切替。 */
    toggle(reference: string) {
      if (this.collapsed.has(reference)) this.collapsed.delete(reference);
      else this.collapsed.add(reference);
    },

    select(key: string | null) {
      this.selectedKey = key;
    },

    /**
     * デバイスを図面から削除する (右クリックメニュー)。
     * シートを跨いでいる場合はシートごとに1コマンドを作り、まとめて1回の編集として実行する
     * (元に戻す1回で全シートが戻り、途中で失敗しても一部だけ消えない)。戻り値=消したエンティティ数。
     */
    async deleteDevice(device: DeviceNode): Promise<number> {
      const store = useDocumentStore();
      const ids = deviceDeleteIds(device);
      const bySheet = new Map<string, string[]>();
      for (const fn of device.functions) {
        if (!ids.includes(fn.entity_id)) continue;
        const list = bySheet.get(fn.sheet_id);
        if (list) {
          if (!list.includes(fn.entity_id)) list.push(fn.entity_id);
        } else {
          bySheet.set(fn.sheet_id, [fn.entity_id]);
        }
      }
      await store.executeBatch(
        [...bySheet].map(([sheet_id, sheetIds]): Command => ({ type: "delete_entities", sheet_id, ids: sheetIds })),
      );
      if (this.selectedKey?.split("#")[0] === device.reference) this.selectedKey = null;
      // 削除は済んでいるので、読み直しの失敗を削除の失敗として扱わない (次の読み込みで取り直す)
      await this.load(true).catch(() => {});
      return ids.length;
    },
  },
});
