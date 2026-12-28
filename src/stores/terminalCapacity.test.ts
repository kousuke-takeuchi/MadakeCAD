// プロパティの「端子の容量」とダイアログの仕様テスト (画面38)。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { capacityText } from "../components/capacityText";
import { placedParts } from "../components/terminalCapacity";
import { ipc, type Command, type Entity, type Part, type Project } from "../ipc";
import { useDocumentStore } from "./document";
import { useTerminalCapacityStore } from "./terminalCapacity";

const symbol = (id: string, value: string, more: Record<string, unknown> = {}) =>
  ({ kind: "symbol", id, symbol_id: "terminal", value, attrs: {}, ...more }) as unknown as Entity;

function project(sheets: Entity[][], devices: Record<string, unknown> = {}, variant?: number): Project {
  return {
    devices,
    sheets: sheets.map((list, i) => ({
      id: `s${i}`,
      ...(i === variant ? { variant_of: "s0" } : {}),
      entities: Object.fromEntries(list.map((e) => [e.id, e])),
    })),
  } as unknown as Project;
}

function fakeDb(part: Partial<Part> | null = {}) {
  vi.spyOn(ipc, "getPart").mockResolvedValue(part === null ? null : ({ part_no: "SAMPLE-TB25", ...part } as Part));
  return vi.spyOn(ipc, "setPartTerminalCapacity").mockResolvedValue();
}

function spyBatch(): Command[][] {
  const sent: Command[][] = [];
  vi.spyOn(ipc, "executeBatch").mockImplementation(async (commands) => {
    sent.push(commands);
    return { revision: 1, ops: [] };
  });
  return sent;
}

const attrsSent = (batch: Command[]) =>
  batch.map((c) => (c.type === "update_entity" && c.entity.kind === "symbol" ? [c.entity.id, c.entity.attrs] : c.type));

describe("terminal capacity of a part", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
    useDocumentStore().project = project([[symbol("a", "SAMPLE-TB25"), symbol("b", "SAMPLE-TB25 ")], [symbol("c", "SAMPLE-TB25"), symbol("x", "SAMPLE-TB99")]]);
  });

  // ja: 型番が部品DBにあるかを行に持ち、型番が空なら行はない
  it("knows whether the part number is registered", async () => {
    fakeDb(null);
    const store = useTerminalCapacityStore();
    await store.loadRow("SAMPLE-TB25");
    expect(store.row).toEqual({ partNo: "SAMPLE-TB25", registered: false });
    await store.loadRow("");
    expect(store.row).toBeNull();
  });

  // ja: 同じ型番の部品はすべてのシートから数え、比較用の複製シートは数えない
  it("counts the placed parts across sheets without comparison copies", () => {
    const list = [[symbol("a", "P")], [symbol("b", "P")], [symbol("a2", "P")]];
    const placed = placedParts(project(list, {}, 2), "P");
    expect(placed.count).toBe(2);
    expect(placed.symbols).toHaveLength(3);
  });

  // ja: リレーのコイルと接点は1個に数え、型番が空の接点にも値を書く
  it("counts a relay with its contacts as one part", () => {
    const relay = { d1: { id: "d1", kind: "relay" } };
    const list = [[symbol("coil", "P", { device: "d1" }), symbol("no", "", { device: "d1" })]];
    const placed = placedParts(project(list, relay), "P");
    expect(placed.count).toBe(1);
    expect(placed.symbols.map((s) => s.entity.id)).toEqual(["coil", "no"]);
  });

  // ja: 型番は部品DBと同じく大文字と小文字を区別し、違う型番の部品には値を書かない
  it("matches the part number exactly like the parts database", () => {
    const placed = placedParts(project([[symbol("a", "SAMPLE-A1"), symbol("b", "sample-a1"), symbol("c", " SAMPLE-A1 ")]]), "SAMPLE-A1");
    expect(placed.symbols.map((s) => s.entity.id)).toEqual(["a", "c"]);
  });

  // ja: 1台の機器に型番が2種類あるときは、型番が空の接点にどちらの値も書かない
  it("leaves a contact without a part number alone when its device has two part numbers", () => {
    const contactor = { d1: { id: "d1", kind: "contactor" } };
    const list = [[symbol("coil", "P", { device: "d1" }), symbol("aux", "Q", { device: "d1" }), symbol("no", "", { device: "d1" })]];
    for (const [partNo, id] of [["P", "coil"], ["Q", "aux"]]) {
      expect(placedParts(project(list, contactor), partNo).symbols.map((s) => s.entity.id)).toEqual([id]);
    }
  });

  // ja: 部分表示のブロックは1個に数え、端子ごとに描いた端子台は端子の数だけ数える
  it("counts the partial views of a block as one part and terminals one by one", () => {
    const count = (kind: string) =>
      placedParts(project([[symbol("a", "P", { device: "d1" })], [symbol("b", "P", { device: "d1" })]], { d1: { id: "d1", kind } }), "P").count;
    expect(count("block")).toBe(1);
    expect(count("terminal_strip")).toBe(2);
  });

  // ja: 行の表記は図面の部品が持つ本数と線径で、どちらもなければ空になる
  it("writes the row from the values the placed part has", () => {
    const t = (key: string, values: Record<string, unknown>) => `${key.split(".")[1]}${Object.values(values).join("")}`;
    const of = (attrs: Record<string, string>) => capacityText(symbol("a", "P", { attrs }) as never, t);
    expect(of({ terminal_max_wires: "2", terminal_max_sq: "2.5" })).toBe("wiresValue2separatorsqValue2.5");
    expect(of({ terminal_max_sq: "2.5" })).toBe("sqValue2.5");
    expect(of({})).toBe("");
  });

  // ja: 保存すると部品DBに書き、同じ型番の部品を1回の編集で書き換える
  it("saves to the database and then updates the drawing in one edit", async () => {
    const set = fakeDb();
    const sent = spyBatch();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    expect(store.count).toBe(3);
    expect(store.canSave).toBe(false);
    store.edit({ wires: "2", sq: "2.5" });
    expect(await store.save()).toBe(3);
    expect(set).toHaveBeenCalledWith("SAMPLE-TB25", 2, 2.5);
    const attrs = { terminal_max_wires: "2", terminal_max_sq: "2.5" };
    expect(sent).toHaveLength(1);
    expect(attrsSent(sent[0])).toEqual([["a", attrs], ["b", attrs], ["c", attrs]]);
    expect(store.open).toBe(false);
  });

  // ja: 空欄にして保存すると、部品DBの登録と部品の値を削除する
  it("removes the values when the fields are emptied", async () => {
    useDocumentStore().project = project([[symbol("a", "SAMPLE-TB25", { attrs: { terminal_max_wires: "2", note: "n" } })]]);
    const set = fakeDb({ terminal_max_wires: 2 });
    const sent = spyBatch();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "" });
    await store.save();
    expect(set).toHaveBeenCalledWith("SAMPLE-TB25", null, null);
    expect(attrsSent(sent[0])).toEqual([["a", { note: "n" }]]);
  });

  // ja: 反映を選ばないと、部品DBだけに保存して図面は変えない
  it("leaves the drawing alone when the box is not checked", async () => {
    fakeDb();
    const sent = spyBatch();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "2", reflect: false });
    expect(await store.save()).toBe(0);
    expect(sent).toEqual([]);
  });

  // ja: 部品DBの値が同じでも、図面の部品の値が違えば保存して反映できる
  it("can save unchanged values when the drawing differs", async () => {
    fakeDb({ terminal_max_wires: 2 });
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    expect(store.canSave).toBe(true);
    store.edit({ reflect: false });
    expect(store.canSave).toBe(false);
  });

  // ja: 部品DBに保存できないときは図面を変えず、失敗を表示する
  it("does not change the drawing when the database save fails", async () => {
    fakeDb().mockRejectedValue(new Error("disk full"));
    const sent = spyBatch();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "2" });
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.saveFailed).toBe(true);
    expect(store.open).toBe(true);
  });

  // ja: 部品DBに保存できて図面に反映できないときは、そのことを表示し、もう一度保存できる
  it("says so when only the drawing update fails", async () => {
    fakeDb();
    vi.spyOn(ipc, "executeBatch").mockRejectedValue(new Error("locked"));
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "2" });
    expect(await store.save()).toBeNull();
    expect(store.applyFailed).toBe(true);
    expect(store.canSave).toBe(true);
  });

  // ja: 本数は1以上の整数、線径は0より大きい数値でなければ保存できない
  it("rejects impossible values", async () => {
    fakeDb();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    for (const wires of ["0", "1.5", "abc"]) {
      store.edit({ wires });
      expect([store.wiresBad, store.canSave]).toEqual([true, false]);
    }
    store.edit({ wires: "1", sq: "-1" });
    expect([store.wiresBad, store.sqBad, store.canSave]).toEqual([false, true, false]);
  });

  // ja: 部品DBへの保存中はキャンセルできず、反映する部品と値は保存を始めたときのまま変わらない
  it("keeps the part and the values of the save that is running", async () => {
    const set = fakeDb();
    let finish = () => {};
    set.mockImplementation(() => new Promise<void>((resolve) => (finish = resolve)));
    const sent = spyBatch();
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "2" });
    const saving = store.save();
    store.cancel();
    expect(store.open).toBe(true);
    store.edit({ wires: "9", reflect: false });
    store.partNo = "SAMPLE-TB99";
    finish();
    expect(await saving).toBe(3);
    expect(attrsSent(sent[0])).toEqual(["a", "b", "c"].map((id) => [id, { terminal_max_wires: "2" }]));
  });

  // ja: ［設定...］を押したときに部品DBの登録がなくなっていたら、画面を開かず、行に登録がないと表示する
  it("updates the row instead of opening when the part is gone", async () => {
    fakeDb();
    const store = useTerminalCapacityStore();
    await store.loadRow("SAMPLE-TB25");
    fakeDb(null);
    await store.openFor("SAMPLE-TB25");
    expect(store.open).toBe(false);
    expect(store.row).toEqual({ partNo: "SAMPLE-TB25", registered: false });
  });
});
