// 接続の編集 (画面35) と、接続がなくなったデータの削除。編集は set_connection_data などのコマンドで行い、
// 1回の適用は元に戻す1回で戻る。
import { defineStore } from "pinia";
import {
  ipc,
  type Command,
  type ConnectionData,
  type ConnectionDataChange,
  type ConnectionInfo,
  type ConnectionKey,
  type EndKind,
  type EndTreatment,
  type OrphanInfo,
  type ProposedEnd,
} from "../ipc";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";

/** 端の処理の入力欄。 */
export interface EndDraft {
  kind: EndKind;
  part_no: string;
  strip_mm: string;
}

export interface ConnectionDraft {
  length: string;
  from: EndDraft;
  to: EndDraft;
}

const endDraft = (end: ProposedEnd | null): EndDraft => ({
  kind: end?.treatment.kind ?? "none",
  part_no: end?.treatment.part_no ?? "",
  strip_mm: end?.treatment.strip_mm == null ? "" : String(end.treatment.strip_mm),
});

export const draftOf = (c: ConnectionInfo): ConnectionDraft => ({
  length: c.length_m == null ? "" : String(c.length_m),
  from: endDraft(c.from_end),
  to: endDraft(c.to_end),
});

/** 入力した数値。空欄はnull、0より大きい数値でなければundefined。 */
export function positive(text: string): number | null | undefined {
  if (!text.trim()) return null;
  const value = Number(text);
  return Number.isFinite(value) && value > 0 ? value : undefined;
}

function treatment(draft: EndDraft): EndTreatment {
  const out: EndTreatment = { kind: draft.kind };
  if (draft.part_no.trim()) out.part_no = draft.part_no.trim();
  const strip = positive(draft.strip_mm);
  if (strip != null) out.strip_mm = strip;
  return out;
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** 入力の変更をコマンドにする。 */
export function commandsOf(rows: ConnectionInfo[], drafts: ConnectionDraft[]): Command[] {
  const entries: ConnectionDataChange[] = [];
  const emptied: { key: ConnectionKey; length_m: null; source: "manual" }[] = [];
  rows.forEach((row, i) => {
    const before = draftOf(row);
    const after = drafts[i];
    const data: ConnectionData = { ...row.data };
    if (after.length !== before.length) {
      const value = positive(after.length);
      if (value != null) Object.assign(data, { length_m: value, length_source: "manual" });
      else {
        delete data.length_m;
        delete data.length_source;
        // 記録が無い長さ (配線に入力した長さ) は、長さの削除として送る
        if (row.data.length_m == null) emptied.push({ key: row.key, length_m: null, source: "manual" });
      }
    }
    // 鍵のaがTo側の接続は、FromとToを入れ替えて記録する
    if (!same(after.from, before.from)) data[row.swapped ? "b_end" : "a_end"] = treatment(after.from);
    if (!same(after.to, before.to)) data[row.swapped ? "a_end" : "b_end"] = treatment(after.to);
    if (!same(data, row.data)) entries.push({ key: row.key, data: Object.keys(data).length ? data : null });
  });
  const commands: Command[] = [];
  if (entries.length) commands.push({ type: "set_connection_data", entries });
  if (emptied.length) commands.push({ type: "set_connection_lengths", lengths: emptied });
  return commands;
}

export const useConnectionsStore = defineStore("connections", {
  state: () => ({
    /** 開いているダイアログの、対象の配線。 */
    target: null as { sheetId: string; wireId: string } | null,
    rows: [] as ConnectionInfo[],
    drafts: [] as ConnectionDraft[],
    selected: 0,
    /** 接続がなくなったデータの確認を開いているときの一覧。 */
    orphans: null as OrphanInfo[] | null,
    busy: false,
  }),
  getters: {
    invalid: (s) =>
      s.drafts.some((d) => [d.length, d.from.strip_mm, d.to.strip_mm].some((text) => positive(text) === undefined)),
  },
  actions: {
    async load() {
      try {
        return await ipc.getConnections();
      } catch (e) {
        useUiStore().log(String(e), "error");
        return null;
      }
    },

    /** 配線のネットの接続を開く。 */
    async open(sheetId: string, wireId: string) {
      const listing = await this.load();
      if (!listing) return;
      const wired = listing.connections.filter((c) => c.conductor === "wire" || c.conductor === "core");
      const has = (c: ConnectionInfo) => c.wires.some(([s, w]) => s === sheetId && w === wireId);
      const net = wired.find(has)?.net;
      this.rows = wired.filter((c) => c.net === net);
      this.drafts = this.rows.map(draftOf);
      this.selected = Math.max(0, this.rows.findIndex(has));
      this.target = { sheetId, wireId };
    },

    close() {
      this.target = null;
      this.rows = [];
      this.drafts = [];
    },

    async run(commands: Command[]): Promise<boolean> {
      if (this.busy) return false;
      this.busy = true;
      try {
        const document = useDocumentStore();
        if (commands.length === 1) await document.execute(commands[0]);
        else await document.executeBatch(commands);
        return true;
      } catch (e) {
        useUiStore().log(String(e), "error");
        return false;
      } finally {
        this.busy = false;
      }
    },

    async apply() {
      if (this.invalid) return;
      const commands = commandsOf(this.rows, this.drafts);
      if (!commands.length || (await this.run(commands))) this.close();
    },

    async openOrphans() {
      const listing = await this.load();
      if (listing?.orphans.length) this.orphans = listing.orphans;
    },

    closeOrphans() {
      this.orphans = null;
    },

    async prune() {
      if (await this.run([{ type: "prune_connection_data" }])) this.closeOrphans();
    },
  },
});
