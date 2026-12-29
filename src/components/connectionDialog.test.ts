// 接続順の編集のダイアログと、接続がなくなったデータの削除の確認 (画面35) の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { type Component, createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import { ipc, type ConnectionInfo, type NetOrderView, type OrphanInfo, type Project } from "../ipc";
import { useConnectionsStore } from "../stores/connections";
import { useDocumentStore } from "../stores/document";
import ConnectionDialog from "./ConnectionDialog.vue";
import ConnectionOrphanDialog from "./ConnectionOrphanDialog.vue";
import { closeTopModal, resetModals } from "./modalRegistry";

let pinia: Pinia;
const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});
beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  vi.restoreAllMocks();
  resetModals();
});

const render = async (component: Component) =>
  (await renderToString(createSSRApp(component).use(pinia).use(i18n))).replace(/ data-v-[0-9a-f]+/g, "");

const end = (entity: string) => ({ entity, pin: "1" });
const connection = (n: number, over: Partial<ConnectionInfo> = {}) =>
  ({
    key: { a: end(`a${n}`), b: end(`b${n}`) },
    from: `TB1:${n}`,
    to: `TB2:${n}`,
    swapped: false,
    net: 0,
    net_name: "P24",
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

/** 線番109の配線w1から、接続順の編集を開く。 */
async function open(connections: ConnectionInfo[], orphans: OrphanInfo[] = [], order: Partial<NetOrderView> = {}) {
  const w1 = { kind: "wire", id: "w1", points: [], color: "red", sq: 0.75, net: "109" };
  const document = useDocumentStore();
  document.project = { name: "t", sheets: [{ id: "s1", name: "1", entities: { w1 } }] } as unknown as Project;
  document.activeSheetId = "s1";
  vi.spyOn(ipc, "getConnections").mockResolvedValue({ connections, orphans, printed_lengths: [] });
  const first = connections[0];
  vi.spyOn(ipc, "getNetOrder").mockResolvedValue(
    first
      ? { net_name: first.net_name, numbers: first.numbers, terminals: [], custom: false, stored: false, stale: null, confirmable: false, error: null, connections, changed: 0, lost: 0, ...order }
      : null,
  );
  const store = useConnectionsStore();
  await store.open("s1", "w1");
  return store;
}

const terminals = (n: number) =>
  Array.from({ length: n }, (_, i) => ({ end: end(`k${i + 1}`), text: `K${i + 1}:13`, part: "Relay", part_ja: "リレー (a接点)", sheet: 2, zone: "B3", added: false }));

/** 移動ボタンが押せるか (上、下の順)。 */
const moveButtons = (html: string) =>
  [...html.matchAll(/<button class="ibtn"([^>]*)>/g)].map((m) => !m[1].includes("disabled"));

const applyButton = (html: string) => html.match(/<button class="btn primary"[^>]*>/)![0];

describe("connection dialog", () => {
  // ja: 接続順の編集は、ネット名と線番、接続ごとの両端・電線・端末処理・長さと、選択した接続の入力欄を表示する
  it("shows the net, one row per connection and the fields of the selected connection", async () => {
    const ferrule = { treatment: { kind: "ferrule" as const, part_no: "SAMPLE-F075", strip_mm: 8 }, source: "stored" as const };
    await open([connection(1, { length_m: 0.42, from_end: ferrule }), connection(2)]);
    const html = await render(ConnectionDialog);
    for (const text of ["接続順の編集", "P24 (線番 101)", "TB1:1", "TB2:2", "From の端末処理:", "ストリップ長:", "棒端子", "0.42"]) {
      expect(html).toContain(text);
    }
    expect(html.match(/tabindex="0"/g)).toHaveLength(2);
    expect(html).toContain('value="SAMPLE-F075"');
    expect(applyButton(html)).not.toContain("disabled");
  });

  // ja: 端子が3個のネットは、順序の名前と端子の一覧を表示し、両端の移動ボタンを押せない
  it("lists the terminals in order with the move buttons", async () => {
    await open([connection(1), connection(2)], [], { terminals: terminals(3) });
    const html = await render(ConnectionDialog);
    for (const text of ["順序: <b>図面の順</b>", "K1:13", "リレー (a接点)", "2 · B3", "図面の順に戻す"]) expect(html).toContain(text);
    expect(moveButtons(html)).toEqual([false, true, true, true, true, false]);
  });

  // ja: 端子が2個のネットは移動ボタンを押せず、順序を変更できない理由を表示する
  it("says why a net of two terminals cannot be reordered", async () => {
    await open([connection(1)], [], { terminals: terminals(2) });
    const html = await render(ConnectionDialog);
    expect(html).toContain("端子が 2 個のネットは、接続が 1 本です。順序は変更できません。端末処理は変更できます。");
    expect(moveButtons(html)).toEqual([false, false, false, false]);
  });

  // ja: 端子が増えて指定した順を使えないときは、理由と追加の印を表示する
  it("warns about a stale order and marks the added terminal", async () => {
    const list = terminals(3);
    list[2].added = true;
    await open([connection(1), connection(2)], [], { terminals: list, stored: true, confirmable: true, stale: { kind: "added", terminals: ["K3:13"] } });
    const html = await render(ConnectionDialog);
    expect(html).toContain("端子 K3:13 が追加されたため、指定した順を使用していません。順序を確認して「適用」をクリックしてください。");
    expect(html).toContain('<span class="badge info">追加</span>');
  });

  // ja: 配線がなくなったネットの使えない順も、理由と端子を表示し、図面の順に戻せる
  it("lets a stale order be removed when the net has no connection left", async () => {
    const store = await open([connection(1)]);
    store.view = { ...store.view!, terminals: terminals(1), connections: [], stored: true, stale: { kind: "changed", terminals: [] } };
    store.base = store.view;
    store.rows = [];
    store.drafts = [];
    const html = await render(ConnectionDialog);
    expect(html).toContain("ネットの端子が変わったため、指定した順を使用していません。");
    expect(html).toContain("このネットには、接続できる端子が 1 個以下です。");
    expect(html.match(/<button class="btn small"[^>]*>/)![0]).not.toContain("disabled");
    expect(applyButton(html)).toContain("disabled");
  });

  // ja: 指定できない順は理由を表示し、［適用］を押せない
  it("explains a refused order and does not let it be applied", async () => {
    const store = await open([connection(1), connection(2)], [], { terminals: terminals(3), error: { kind: "capacity", terminals: ["K1:13"] } });
    store.asked = [];
    const html = await render(ConnectionDialog);
    expect(html).toContain("K1:13 に接続できる電線は 1 本です。K1:13 を最初か最後に移動してください。");
    expect(applyButton(html)).toContain("disabled");
  });

  // ja: 順を変えると、変わる接続の本数と、データが残る接続の本数を知らせる
  it("tells how many connections change and lose their data", async () => {
    const store = await open([connection(1), connection(2)], [], { terminals: terminals(3) });
    store.base = { ...store.base!, connections: [connection(3)] };
    store.view = { ...store.view!, changed: 2, lost: 1 };
    store.asked = [];
    expect(await render(ConnectionDialog)).toContain(
      "接続が 2 本変わります。変わった接続には、長さがありません。接続でなくなる 1 本の長さと端末処理は、接続がないデータになります。",
    );
  });

  // ja: 名前も線番もないネットでは、ネットの欄に［なし］と表示する
  it("says none for a net without a name and a wire number", async () => {
    await open([connection(1, { net_name: "", numbers: [] })]);
    expect(await render(ConnectionDialog)).toContain("ネット: <b>なし</b>");
  });

  // ja: どの入力欄にも、項目名を結び付ける
  it("ties a label to every field", async () => {
    await open([connection(1)]);
    const html = await render(ConnectionDialog);
    const ids = [...html.matchAll(/<(?:input|select)[^>]* id="([^"]+)"/g)].map((m) => m[1]);
    expect(ids).toHaveLength(7);
    expect([...html.matchAll(/<label[^>]* for="([^"]+)"/g)].map((m) => m[1]).sort()).toEqual([...ids].sort());
  });

  // ja: 0以下や数値でない長さを入力すると、理由を表示し、［適用］を押せない
  it("explains a wrong number and does not let it be applied", async () => {
    const store = await open([connection(1)]);
    store.drafts[0].length = "-1";
    const html = await render(ConnectionDialog);
    expect(html).toContain("0 より大きい数値を入力してください。");
    expect(applyButton(html)).toContain("disabled");
  });

  // ja: 接続がない配線では、配線の線番と、配線の端を端子に接続する案内を表示し、［適用］を押せない
  it("names the wire number and tells what to do when the wire has no connection", async () => {
    await open([]);
    const html = await render(ConnectionDialog);
    expect(html).toContain("ネット: <b>線番 109</b>");
    expect(html).toContain("このネットには、接続できる端子が 1 個以下です。");
    expect(html).toContain("配線の端を部品の端子に接続してください。");
    expect(applyButton(html)).toContain("disabled");
  });

  // ja: Escキーを押すと、変更を記録せずに閉じる
  it("closes without recording when Escape closes the front dialog", async () => {
    const store = await open([connection(1)]);
    const run = vi.spyOn(ipc, "executeCommand");
    await render(ConnectionDialog);
    store.drafts[0].length = "3";
    expect(closeTopModal()).toBe(true);
    expect(store.target).toBeNull();
    expect(run).not.toHaveBeenCalled();
  });

  // ja: 接続がなくなったデータの削除では、件数と、元の両端と記録した内容を表示してから確認する
  it("lists the ends and the recorded data before deleting data without a connection", async () => {
    const orphan = { key: connection(1).key, from: "K3:13", to: "X1:5", data: { length_m: 0.55, a_end: { kind: "ring" as const } } };
    const store = await open([], [orphan as OrphanInfo]);
    await store.openOrphans();
    const html = await render(ConnectionOrphanDialog);
    for (const text of ["接続がなくなったデータ 1 件を削除しますか？", "K3:13", "X1:5", "長さ 0.55 m、丸形端子", "図面は変わりません。"]) {
      expect(html).toContain(text);
    }
  });
});

describe("the notice above the terminal table", () => {
  // ja: 順を変更できるネットでは、知らせが無くても場所を空けておき、知らせはその中に表示する (表の行がずれない)
  it("keeps room for the notice before it appears, so the rows do not move under the pointer", async () => {
    const store = await open([connection(1)], [], { terminals: terminals(3) });
    const slot = /<div class="reserved notice">([\s\S]*?)<table/;
    expect((await render(ConnectionDialog)).match(slot)?.[1]).not.toContain("msgbox");
    store.asked = [end("k2"), end("k1"), end("k3")];
    store.view = { ...store.view!, changed: 2 };
    expect((await render(ConnectionDialog)).match(slot)?.[1]).toContain("msgbox info");
  });
});
