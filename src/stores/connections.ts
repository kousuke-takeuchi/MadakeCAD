// 接続順の編集 (画面35) と、接続がなくなったデータの削除。編集は set_connection_data などのコマンドで行い、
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
  type EndRef,
  type EndTreatment,
  type NetOrderView,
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

const keyText = (c: ConnectionInfo) => JSON.stringify(c.key);
const endsOf = (view: NetOrderView) => view.terminals.map((t) => t.end);

/** 接続順の変更のコマンド。順を変えていなければnull。 */
export function orderCommand(base: NetOrderView | null, asked: EndRef[] | null, reset: boolean): Command | null {
  if (!base) return null;
  if (reset) return base.stored ? { type: "remove_net_sequence", ends: endsOf(base) } : null;
  if (asked) return { type: "set_net_sequence", ends: asked };
  // 使えなくなった指定は、表示している順を確認して適用すると指定し直す
  return base.stale && base.confirmable ? { type: "set_net_sequence", ends: endsOf(base) } : null;
}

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
    /** 開いているダイアログの、対象の配線。検証結果から開いたときは、指摘のシンボル。 */
    target: null as { sheetId: string; wireId?: string; terminals?: string[] } | null,
    /** 図面の順序 (開いたときの内容) と、画面に表示している内容。 */
    base: null as NetOrderView | null,
    view: null as NetOrderView | null,
    /** 最後に受け取った内容。移動した行は、問い合わせの結果を待たずに並べ替えて表示する。 */
    received: null as NetOrderView | null,
    /** 指定しようとしている順。図面に保存した順のままならnull。 */
    asked: null as EndRef[] | null,
    /** 図面の順に戻す。 */
    reset: false,
    rows: [] as ConnectionInfo[],
    drafts: [] as ConnectionDraft[],
    /** 順を変える前に入力した内容 (接続ごと)。 */
    kept: {} as Record<string, ConnectionDraft>,
    selected: 0,
    /** 選択している端子の行。 */
    terminal: 0,
    previewing: false,
    latest: 0,
    /** 接続がなくなったデータの確認を開いているときの一覧。 */
    orphans: null as OrphanInfo[] | null,
    busy: false,
  }),
  getters: {
    invalid: (s) =>
      s.drafts.some((d) => [d.length, d.from.strip_mm, d.to.strip_mm].some((text) => positive(text) === undefined)),
    /** 画面の順が、指定した順。 */
    custom: (s) => !s.reset && (s.asked !== null || s.base?.custom === true),
    canReset: (s) => !s.reset && (s.asked !== null || s.base?.stored === true),
    canApply(): boolean {
      return (this.rows.length > 0 || this.reset) && !this.invalid && !this.busy && !this.previewing && !(this.asked && this.view?.error);
    },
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

    async ask(order: EndRef[] | null, reset: boolean) {
      if (!this.target) return undefined;
      const { sheetId, wireId, terminals } = this.target;
      try {
        return await ipc.getNetOrder({ sheet_id: sheetId, wire_id: wireId, terminals, order, reset });
      } catch (e) {
        useUiStore().log(String(e), "error");
        return undefined;
      }
    },

    /** 接続の一覧を入れ替える。入力した内容は、同じ接続に残す。 */
    show(view: NetOrderView | null) {
      this.rows.forEach((row, i) => {
        if (!same(this.drafts[i], draftOf(row))) this.kept[keyText(row)] = this.drafts[i];
        else delete this.kept[keyText(row)];
      });
      this.view = view;
      this.received = view;
      this.rows = view?.connections ?? [];
      this.drafts = this.rows.map((r) => this.kept[keyText(r)] ?? draftOf(r));
      this.selected = Math.min(this.selected, Math.max(0, this.rows.length - 1));
    },

    /** 対象のネットを読み込む。`needed`なら、ネットがなければ閉じる。 */
    async start(target: NonNullable<typeof this.target>, needed: boolean): Promise<boolean> {
      this.close();
      this.target = target;
      const ticket = this.latest;
      const view = await this.ask(null, false);
      // 待つ間に閉じたか、別のネットを開いた
      if (ticket !== this.latest) return false;
      if (view === undefined || (needed && !view)) {
        this.close();
        return false;
      }
      this.base = view;
      this.show(view);
      return true;
    },

    /** 検証結果の、使っていない接続順のネットを開く。検証の後で図面が変わって見つからなければ、何も開かない。 */
    async openFinding(sheetId: string, terminals: string[]) {
      await this.start({ sheetId, terminals }, true);
    },

    /** 配線のネットの接続を開く。 */
    async open(sheetId: string, wireId: string) {
      if (!(await this.start({ sheetId, wireId }, false))) return;
      const has = (c: ConnectionInfo) => c.wires.some(([s, w]) => s === sheetId && w === wireId);
      this.selected = Math.max(0, this.rows.findIndex(has));
    },

    close() {
      this.target = null;
      this.base = null;
      this.view = null;
      this.received = null;
      this.asked = null;
      this.reset = false;
      this.rows = [];
      this.drafts = [];
      this.kept = {};
      this.selected = 0;
      this.terminal = 0;
      this.previewing = false;
      this.latest += 1;
    },

    async preview(order: EndRef[] | null, reset: boolean) {
      const ticket = ++this.latest;
      this.previewing = true;
      const view = order || reset ? await this.ask(order, reset) : this.base;
      // 後の操作の結果だけを表示する
      if (ticket !== this.latest) return;
      this.previewing = false;
      if (view === undefined) {
        this.view = this.received;
        return;
      }
      this.asked = order;
      this.reset = reset;
      this.show(view);
    },

    /** 端子の行を`from`から`to`へ移動する。端子が3個以上のネットだけ。 */
    async move(from: number, to: number) {
      const terminals = this.view?.terminals ?? [];
      const inside = (i: number) => i >= 0 && i < terminals.length;
      if (terminals.length < 3 || from === to || !inside(from) || !inside(to)) return;
      const moved = [...terminals];
      moved.splice(to, 0, ...moved.splice(from, 1));
      this.view = { ...this.view!, terminals: moved };
      const ends = moved.map((t) => t.end);
      this.terminal = to;
      // 保存した順のままに戻ったら、指定し直さない
      const unchanged = !this.base?.stale && !!this.base && same(ends, endsOf(this.base));
      await this.preview(unchanged ? null : ends, false);
    },

    async resetOrder() {
      if (!this.canReset) return;
      await this.preview(null, !!this.base?.stored);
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
      if (this.invalid || this.previewing || (this.asked && this.view?.error)) return;
      // 長さと端末処理は順の接続に記録するので、順が先
      const order = orderCommand(this.base, this.asked, this.reset);
      const commands = [...(order ? [order] : []), ...commandsOf(this.rows, this.drafts)];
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
