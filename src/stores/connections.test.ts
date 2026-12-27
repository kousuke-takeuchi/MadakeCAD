// 接続の編集ダイアログと、接続がなくなったデータの削除の仕様。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type ConnectionInfo, type ConnectionListing } from "../ipc";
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
function backend(listing: ConnectionListing): Command[] {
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
