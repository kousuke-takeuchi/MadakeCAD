// 接続順の編集ダイアログと、接続がなくなったデータの削除の仕様。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type ConnectionInfo, type ConnectionListing, type NetOrderView } from "../ipc";
import { useConnectionsStore } from "./connections";

const end = (entity: string) => ({ entity, pin: "1" });
const connection = (n: number, over: Partial<ConnectionInfo> = {}): ConnectionInfo =>
  ({
    key: { a: end(`a${n}`), b: end(`b${n}`) },
    from: `TB1:${n}`,
    to: `TB2:${n}`,
    swapped: false,
    net: 0,
    net_name: "",
    numbers: ["101"],
    conductor: "wire",
    colors: ["red"],
    sqs: [0.75],
    cores: [],
    length_m: null,
    length_source: null,
    from_end: null,
    to_end: null,
    data: {},
    wires: [["s1", `w${n}`]],
    sheet_id: "s1",
    ...over,
  }) as ConnectionInfo;

const ferrule = { kind: "ferrule" as const, part_no: "F075", strip_mm: 8 };

/** 一覧を返し、送られたコマンドを記録する。 */
/** 一覧から、配線のネットの接続順の画面の内容を作る。 */
function viewOf(listing: ConnectionListing, sheetId: string, wireId: string): NetOrderView | null {
  const wired = listing.connections.filter((c) => c.conductor === "wire" || c.conductor === "core");
  const net = wired.find((c) => c.wires.some(([s, w]) => s === sheetId && w === wireId))?.net;
  const rows = wired.filter((c) => c.net === net);
  if (!rows.length) return null;
  return { net_name: "", numbers: [], terminals: [], custom: false, stored: false, stale: null, confirmable: false, error: null, connections: rows, changed: 0, lost: 0 };
}

function backend(listing: ConnectionListing): Command[] {
  vi.spyOn(ipc, "getNetOrder").mockImplementation(async ({ sheet_id, wire_id }) => viewOf(listing, sheet_id, wire_id ?? ""));
  const sent: Command[] = [];
  vi.spyOn(ipc, "getConnections").mockResolvedValue(listing);
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  return sent;
}

async function opened(listing: ConnectionListing) {
  const sent = backend(listing);
  const store = useConnectionsStore();
  await store.open("s1", "w1");
  return { sent, store };
}

describe("connection editing store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 選んだ配線と同じネットの接続だけを一覧にし、その配線の接続を選択する
  it("lists the connections of the net of the wire and selects the one of the wire", async () => {
    const { store } = await opened({
      connections: [connection(2), connection(1), connection(3, { net: 5 }), connection(4, { conductor: "jumper" })],
      orphans: [],
      printed_lengths: [],
    });
    expect(store.rows.map((r) => r.from)).toEqual(["TB1:2", "TB1:1"]);
    expect(store.rows[store.selected].from).toBe("TB1:1");
  });

  // ja: 何も変更していないときは、コマンドを送らずに閉じる
  it("sends nothing when nothing changed", async () => {
    const { sent, store } = await opened({ connections: [connection(1)], orphans: [], printed_lengths: [] });
    await store.apply();
    expect(sent).toEqual([]);
    expect(store.target).toBeNull();
  });

  // ja: 変更した接続だけを1回の操作で記録し、変更していない端の初期値は記録しない
  it("records only the changed connections in one command, without the proposed values", async () => {
    const proposed = { treatment: ferrule, source: "rule" as const };
    const { sent, store } = await opened({ connections: [connection(1, { to_end: proposed }), connection(2)], orphans: [], printed_lengths: [] });
    store.drafts[0].length = "0.42";
    store.drafts[0].from.kind = "ring";
    await store.apply();
    expect(sent).toEqual([
      {
        type: "set_connection_data",
        entries: [{ key: connection(1).key, data: { length_m: 0.42, length_source: "manual", a_end: { kind: "ring" } } }],
      },
    ]);
  });

  // ja: FromとToが鍵と逆の接続は、Fromの端末処理を鍵のbの端に記録する
  it("records the From treatment on the key's b end when the connection is shown swapped", async () => {
    const { sent, store } = await opened({ connections: [connection(1, { swapped: true })], orphans: [], printed_lengths: [] });
    store.drafts[0].from = { kind: "ferrule", part_no: " F075 ", strip_mm: "8" };
    await store.apply();
    expect(sent[0]).toMatchObject({ entries: [{ data: { b_end: ferrule } }] });
    expect(JSON.stringify(sent[0])).not.toContain("a_end");
  });

  // ja: 長さを空にすると記録した長さを削除し、ほかの記録は残す。何も残らなければ記録を削除する
  it("removes an emptied length and keeps the rest of the record", async () => {
    const kept = connection(1, { length_m: 1, data: { length_m: 1, a_end: ferrule }, from_end: { treatment: ferrule, source: "stored" } });
    const only = connection(2, { length_m: 2, data: { length_m: 2 } });
    const { sent, store } = await opened({ connections: [kept, only], orphans: [], printed_lengths: [] });
    store.drafts[0].length = "";
    store.drafts[1].length = "";
    await store.apply();
    expect(sent[0]).toMatchObject({
      entries: [
        { key: kept.key, data: { a_end: ferrule } },
        { key: only.key, data: null },
      ],
    });
  });

  // ja: 配線に入力した長さだけがある接続の長さを空にすると、長さを削除する指示を送る
  it("asks to remove a length that was only on the wire", async () => {
    const { sent, store } = await opened({ connections: [connection(1, { length_m: 3 })], orphans: [], printed_lengths: [] });
    store.drafts[0].length = "";
    await store.apply();
    expect(sent).toEqual([{ type: "set_connection_lengths", lengths: [{ key: connection(1).key, length_m: null, source: "manual" }] }]);
  });

  // ja: 0以下の値や数値でない値があるときは、適用できない
  it("cannot apply a length or stripping length that is not above zero", async () => {
    const { sent, store } = await opened({ connections: [connection(1)], orphans: [], printed_lengths: [] });
    for (const bad of ["-1", "0", "abc"]) {
      store.drafts[0].length = bad;
      expect(store.invalid, bad).toBe(true);
    }
    await store.apply();
    expect(sent).toEqual([]);
    store.drafts[0].length = "";
    store.drafts[0].from.strip_mm = "-8";
    expect(store.invalid).toBe(true);
  });

  // ja: 長さを消した接続と記録した接続が混ざる適用は、1回の操作で送る
  it("sends both kinds of change as one batch", async () => {
    const { store } = await opened({ connections: [connection(1, { length_m: 3 }), connection(2)], orphans: [], printed_lengths: [] });
    const batch = vi.spyOn(ipc, "executeBatch").mockResolvedValue({ revision: 2, ops: [] });
    store.drafts[0].length = "";
    store.drafts[1].length = "1.5";
    await store.apply();
    expect(batch).toHaveBeenCalledTimes(1);
    expect(batch.mock.calls[0][0].map((c) => c.type)).toEqual(["set_connection_data", "set_connection_lengths"]);
  });

  // ja: 接続がなくなったデータは、一覧で確認してから削除のコマンドを1回送る
  it("shows the data without a connection and deletes it with one command", async () => {
    const orphan = { key: connection(1).key, from: "K3:13", to: "X1:5", data: { length_m: 0.55 } };
    const sent = backend({ connections: [], orphans: [orphan], printed_lengths: [] });
    const store = useConnectionsStore();
    await store.openOrphans();
    expect(store.orphans).toEqual([orphan]);
    await store.prune();
    expect(sent).toEqual([{ type: "prune_connection_data" }]);
    expect(store.orphans).toBeNull();
  });
});

const chainView = (patch: Partial<NetOrderView> = {}): NetOrderView => ({
  net_name: "P24",
  numbers: ["101"],
  terminals: ["a", "b", "c"].map((e) => ({
    end: { entity: e, pin: "1" },
    text: `${e}:1`,
    part: "Resistor",
    part_ja: "抵抗器",
    sheet: 1,
    zone: "C2",
    added: false,
  })),
  custom: false,
  stored: false,
  stale: null,
  confirmable: false,
  error: null,
  connections: [connection(1), connection(2)],
  changed: 0,
  lost: 0,
  ...patch,
});

/** 尋ねた順をそのまま返すバックエンド。 */
async function ordered(base: Partial<NetOrderView> = {}, preview: Partial<NetOrderView> = {}) {
  const sent: Command[][] = [];
  const view = chainView(base);
  const asked = vi.spyOn(ipc, "getNetOrder").mockImplementation(async (request) => {
    if (!request.order && !request.reset) return view;
    const terminals = request.order
      ? request.order.map((end) => view.terminals.find((t) => t.end.entity === end.entity)!)
      : view.terminals;
    return chainView({ terminals, custom: !request.reset, connections: [connection(1), connection(3)], changed: 1, ...preview });
  });
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push([command]);
    return { revision: 1, ops: [] };
  });
  vi.spyOn(ipc, "executeBatch").mockImplementation(async (commands) => {
    sent.push(commands);
    return { revision: 1, ops: [] };
  });
  const store = useConnectionsStore();
  await store.open("s1", "w1");
  return { sent, store, asked };
}

const e = (entity: string) => ({ entity, pin: "1" });

describe("connection order in the store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 端子を移動すると、その順の接続を問い合わせて一覧を入れ替え、適用で接続順の指定を1回送る
  it("previews a moved terminal and sends the order on apply", async () => {
    const { sent, store, asked } = await ordered();
    await store.move(2, 1);
    expect(asked.mock.calls[1][0]).toMatchObject({ sheet_id: "s1", wire_id: "w1", order: [e("a"), e("c"), e("b")] });
    expect(store.rows.map((r) => r.from)).toEqual(["TB1:1", "TB1:3"]);
    expect(store.custom).toBe(true);
    await store.apply();
    expect(sent).toEqual([[{ type: "set_net_sequence", ends: [e("a"), e("c"), e("b")] }]]);
  });

  // ja: 順を変えても接続の入力は残り、適用では順の指定の後に長さを記録する
  it("keeps the input of a connection across a move and records it after the order", async () => {
    const { sent, store } = await ordered();
    store.drafts[0].length = "0.4";
    await store.move(2, 1);
    expect(store.drafts[0].length).toBe("0.4");
    await store.apply();
    expect(sent[0].map((c) => c.type)).toEqual(["set_net_sequence", "set_connection_data"]);
  });

  // ja: 移動して元の順に戻すと、順の指定は送らない
  it("sends no order when the terminals are moved back", async () => {
    const { sent, store } = await ordered();
    await store.move(2, 1);
    await store.move(1, 2);
    expect(store.custom).toBe(false);
    expect(store.canApply).toBe(true);
    await store.apply();
    expect(sent).toEqual([]);
  });

  // ja: 端にある端子を外側へ移動する操作と、端子が2個のネットの移動は何もしない
  it("does not move beyond the ends or in a net of two terminals", async () => {
    const { store, asked } = await ordered();
    await store.move(0, -1);
    await store.move(2, 3);
    store.view!.terminals.splice(2);
    await store.move(0, 1);
    expect(asked).toHaveBeenCalledTimes(1);
  });

  // ja: 指定できない順は適用できない
  it("cannot apply a refused order", async () => {
    const { sent, store } = await ordered({}, { error: { kind: "capacity", terminals: ["b:1"] } });
    await store.move(2, 1);
    expect(store.canApply).toBe(false);
    await store.apply();
    expect(sent).toEqual([]);
  });

  // ja: ［図面の順に戻す］の後に適用すると、指定の削除を送る
  it("removes a stored order after returning to the drawing order", async () => {
    const { sent, store, asked } = await ordered({ custom: true, stored: true });
    await store.resetOrder();
    expect(asked.mock.calls[1][0]).toMatchObject({ reset: true });
    await store.apply();
    expect(sent).toEqual([[{ type: "remove_net_sequence", ends: [e("a"), e("b"), e("c")] }]]);
  });

  // ja: 結果を待つ間も移動した順で表示し、続けて移動すると両方の移動を合わせた順を問い合わせる
  it("adds up moves made before the answer arrives", async () => {
    const { sent, store } = await ordered();
    const first = store.move(0, 1);
    expect(store.view!.terminals.map((t) => t.text)).toEqual(["b:1", "a:1", "c:1"]);
    await Promise.all([first, store.move(1, 2)]);
    await store.apply();
    expect(sent).toEqual([[{ type: "set_net_sequence", ends: [e("b"), e("c"), e("a")] }]]);
  });

  // ja: 移動した順を問い合わせられなかったときは、元の順の表示に戻す
  it("shows the previous order again when the question fails", async () => {
    const { sent, store, asked } = await ordered();
    asked.mockRejectedValueOnce(new Error("no answer"));
    await store.move(2, 1);
    expect(store.view!.terminals.map((t) => t.text)).toEqual(["a:1", "b:1", "c:1"]);
    expect(store.custom).toBe(false);
    await store.apply();
    expect(sent).toEqual([]);
  });

  // ja: 検証結果から開いたネットは、配線も接続もなくても、図面の順に戻して適用すると指定を削除する
  it("removes a stale order opened from the check result without any wire", async () => {
    const { sent, store, asked } = await ordered({ stored: true, stale: { kind: "changed", terminals: [] }, connections: [] }, { connections: [] });
    await store.openFinding("s1", ["a", "b"]);
    expect(asked.mock.lastCall![0]).toMatchObject({ sheet_id: "s1", terminals: ["a", "b"] });
    expect(store.canApply).toBe(false);
    await store.resetOrder();
    expect(asked.mock.lastCall![0]).toMatchObject({ terminals: ["a", "b"], reset: true });
    expect(store.canApply).toBe(true);
    await store.apply();
    expect(sent).toEqual([[{ type: "remove_net_sequence", ends: [e("a"), e("b"), e("c")] }]]);
  });

  // ja: 検証の後で図面が変わり、指摘の順がなくなっていれば、画面を開かない
  it("opens nothing when the reported order is gone", async () => {
    const { store, asked } = await ordered();
    asked.mockResolvedValue(null);
    await store.openFinding("s1", ["a"]);
    expect(store.target).toBeNull();
  });

  // ja: 使えなくなった指定があるとき、順を確認して適用すると、表示している順を指定する
  it("confirms the shown order when the stored order is stale", async () => {
    const stale = { kind: "added" as const, terminals: ["c:1"] };
    const { sent, store } = await ordered({ stored: true, stale, confirmable: true });
    await store.apply();
    expect(sent).toEqual([[{ type: "set_net_sequence", ends: [e("a"), e("b"), e("c")] }]]);
  });
});
