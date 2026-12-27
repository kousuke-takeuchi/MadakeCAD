// 図面に書く配線の長さを、バックエンドに問い合わせるストアの仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type ConnectionListing, type Entity, type PrintedLength, type Project, type Wire } from "../ipc";
import { useDocumentStore } from "./document";
import { usePrintedLengthsStore } from "./printedLengths";

const wire = (id: string, length_m: number | null) => ({ kind: "wire", id, points: [{ x: 0, y: 0 }, { x: 10, y: 0 }], color: "red", sq: 0.75, length_m });

function open(lengths: (number | null)[]) {
  const document = useDocumentStore();
  const entities = Object.fromEntries([wire("w1", 9), wire("w2", null)].map((w) => [w.id, w]));
  const connection_data = lengths.map((length_m) => ({ key: {}, data: { length_m } }));
  document.project = { name: "t", sheets: [{ id: "s1", name: "s1", entities }], connection_data } as unknown as Project;
  document.activeSheetId = "s1";
  return { document, store: usePrintedLengthsStore() };
}

const printed = (rows: [string, string, number | null][]): PrintedLength[] =>
  rows.map(([sheet_id, wire_id, length_m]) => ({ sheet_id, wire_id, length_m }));

function answers(...lists: PrintedLength[][]) {
  const spy = vi.spyOn(ipc, "getConnections");
  for (const printed_lengths of lists) {
    spy.mockResolvedValueOnce({ connections: [], orphans: [], printed_lengths } as ConnectionListing);
  }
  return spy;
}

async function settle() {
  for (let i = 0; i < 3; i++) {
    await nextTick();
    await Promise.resolve();
  }
}

const drawn = (store: ReturnType<typeof usePrintedLengthsStore>) =>
  Object.values(store.sheet!.entities).map((e) => (e as Wire).length_m);

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
});

describe("図面に書く配線の長さ", () => {
  // ja: 接続に長さを記録した図面では、画面の配線にも電線リストと同じ長さを書き、図面のデータは変えない
  it("draws the recorded length of the connection without changing the drawing itself", async () => {
    answers(printed([["s1", "w1", null], ["s1", "w2", 0.42], ["s2", "w1", 7]]));
    const { document, store } = open([0.42]);
    await settle();
    expect(drawn(store)).toEqual([null, 0.42]);
    expect((document.activeSheet!.entities.w1 as Wire).length_m).toBe(9);
  });

  // ja: 接続に長さの記録がない図面では問い合わせず、配線に入力した長さを書く
  it("does not ask and draws the lengths of the wires when no connection has a recorded length", async () => {
    const spy = answers();
    const { document, store } = open([null]);
    await settle();
    expect(spy).not.toHaveBeenCalled();
    expect(store.sheet).toBe(document.activeSheet);
  });

  // ja: 配線を編集すると新しい形で描き、書く長さをもう一度問い合わせる
  it("draws the edited wire at once and asks for the lengths again after an edit", async () => {
    const spy = answers(printed([["s1", "w2", 0.42]]), printed([["s1", "w2", 2]]));
    const { document, store } = open([0.42]);
    await settle();
    document.activeSheet!.entities.w2 = { ...wire("w2", null), color: "blue" } as unknown as Entity;
    expect((store.sheet!.entities.w2 as Wire).color).toBe("blue");
    expect(drawn(store)).toEqual([9, 0.42]);
    document.revision += 1;
    await settle();
    expect(spy).toHaveBeenCalledTimes(2);
    expect(drawn(store)).toEqual([9, 2]);
  });

  // ja: 問い合わせに失敗したときと、最後の記録を削除したときは、配線に入力した長さを書く
  it("draws the lengths of the wires when the request fails or the last record is deleted", async () => {
    vi.spyOn(ipc, "getConnections").mockRejectedValueOnce(new Error("404"));
    const { document, store } = open([0.42]);
    await settle();
    expect(drawn(store)).toEqual([9, null]);
    answers(printed([["s1", "w2", 0.42]]));
    document.revision += 1;
    await settle();
    expect(drawn(store)).toEqual([9, 0.42]);
    document.project!.connection_data = [];
    document.revision += 1;
    await settle();
    expect(drawn(store)).toEqual([9, null]);
  });
});
