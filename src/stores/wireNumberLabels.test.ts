// 画面に描く線番のまとまりを、バックエンドに問い合わせるストアの仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { nextTick } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Project, type WireNumberGroup } from "../ipc";
import { useDocumentStore } from "./document";
import { useWireNumberLabelsStore } from "./wireNumberLabels";

/** 番号ごとに配線1本のシート (`null`は番号なし)。 */
function sheet(id: string, numbers: (string | null)[]) {
  const wires = numbers.map((net, i) => {
    const y = i * 10;
    return { kind: "wire", id: `${id}-w${i}`, points: [{ x: 0, y }, { x: 10, y }], color: "black", sq: 0.75, net };
  });
  return { id, name: id, entities: Object.fromEntries(wires.map((w) => [w.id, w])) };
}

function group(number: string): WireNumberGroup {
  return { number, wire_ids: ["s1-w0"], borrowing_wire_ids: ["s1-w1"] };
}

/** 届くのを試験が決める問い合わせ。 */
function heldRequests() {
  const waiting: { sheetId: string; answer: (groups: WireNumberGroup[]) => void; fail: () => void }[] = [];
  const spy = vi.spyOn(ipc, "getWireNumberLabels").mockImplementation(
    (sheetId) =>
      new Promise((resolve, reject) => {
        waiting.push({ sheetId, answer: resolve, fail: () => reject(new Error("404")) });
      }),
  );
  return { waiting, spy };
}

async function settle() {
  await nextTick();
  await Promise.resolve();
  await Promise.resolve();
  await nextTick();
}

function open(...sheets: ReturnType<typeof sheet>[]) {
  const document = useDocumentStore();
  document.project = { name: "t", sheets } as unknown as Project;
  document.activeSheetId = sheets[0].id;
  return { document, store: useWireNumberLabelsStore() };
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
});

describe("線番のまとまりの問い合わせ", () => {
  // ja: 図面を開くとすぐ問い合わせ、答えが届くまではまとまりなしで描く
  it("asks as soon as the drawing is open and draws without groups until the answer arrives", async () => {
    const { waiting } = heldRequests();
    const { store } = open(sheet("s1", ["5", null]));
    expect(waiting.map((r) => r.sheetId)).toEqual(["s1"]);
    expect(store.groups).toEqual([]);
    waiting[0].answer([group("5")]);
    await settle();
    expect(store.groups).toEqual([group("5")]);
  });

  // ja: 編集が続いても問い合わせは同時に1件だけで、途中の答えも画面に使い、最後にもう1回だけ問い合わせる
  it("keeps one request in flight during fast edits, uses its answer, and asks once more at the end", async () => {
    const { waiting } = heldRequests();
    const { document, store } = open(sheet("s1", ["5", null]));
    for (let i = 0; i < 20; i++) {
      document.revision += 1;
      await settle();
    }
    expect(waiting).toHaveLength(1);
    waiting[0].answer([group("5")]);
    await settle();
    expect(store.groups).toEqual([group("5")]);
    expect(waiting).toHaveLength(2);
    waiting[1].answer([group("6")]);
    await settle();
    expect(store.groups).toEqual([group("6")]);
    expect(waiting).toHaveLength(2);
  });

  // ja: シートを切り替えたあとに届いた前のシートの答えは使わず、表示中のシートを問い合わせる
  it("drops the answer of the sheet that was left and asks for the sheet on the screen", async () => {
    const { waiting } = heldRequests();
    const { document, store } = open(sheet("s1", ["5", null]), sheet("s2", ["7", null]));
    document.activeSheetId = "s2";
    await settle();
    waiting[0].answer([group("5")]);
    await settle();
    expect(store.groups).toEqual([]);
    expect(waiting.map((r) => r.sheetId)).toEqual(["s1", "s2"]);
    waiting[1].answer([group("7")]);
    await settle();
    expect(store.groups).toEqual([group("7")]);
  });

  // ja: 問い合わせに失敗したときはまとまりなしで描き、次の編集でまた問い合わせる
  it("draws without groups when the request fails and asks again after the next edit", async () => {
    const { waiting } = heldRequests();
    const { document, store } = open(sheet("s1", ["5", null]));
    waiting[0].fail();
    await settle();
    expect(store.groups).toEqual([]);
    document.revision += 1;
    await settle();
    waiting[1].answer([group("5")]);
    await settle();
    expect(store.groups).toEqual([group("5")]);
  });

  // ja: 線番が無いシートと、番号がすべて違うシートでは問い合わせない
  it("does not ask when the sheet has no numbers or every wire has its own number", async () => {
    const { spy } = heldRequests();
    const { document, store } = open(sheet("s1", [null, null]), sheet("s2", ["1", "2"]));
    document.activeSheetId = "s2";
    await settle();
    expect(spy).not.toHaveBeenCalled();
    expect(store.groups).toEqual([]);
  });

  // ja: 最後の番号を消したあとに届いた答えは使わない
  it("ignores an answer that arrives after the last number was removed", async () => {
    const { waiting } = heldRequests();
    const { document, store } = open(sheet("s1", ["5", null]));
    document.project!.sheets = [sheet("s1", [null, null])] as unknown as Project["sheets"];
    document.revision += 1;
    await settle();
    waiting[0].answer([group("5")]);
    await settle();
    expect(store.groups).toEqual([]);
    expect(waiting).toHaveLength(1);
  });

  // ja: 番号の無い配線だけのシートでも、ほかのシートがある番号付きの図面では問い合わせる
  it("asks for a blank sheet when another sheet of a numbered drawing may lend a number", async () => {
    const { waiting } = heldRequests();
    const document = useDocumentStore();
    document.project = {
      name: "t",
      sheets: [sheet("s1", [null]), sheet("s2", ["5"])],
      wire_numbers: { n: { id: "n", text: "5", state: "auto", seq: 1 } },
    } as unknown as Project;
    document.activeSheetId = "s1";
    useWireNumberLabelsStore();
    expect(waiting.map((r) => r.sheetId)).toEqual(["s1"]);
  });
});

describe("電源・接地の名前の問い合わせ", () => {
  // ja: 線番がある図面では、ラベルのある1枚のシートでも番号の無い配線のまとまりを問い合わせる (電源の名前を描くため)
  it("asks for a single labelled sheet of a numbered drawing so that supply names can be drawn", async () => {
    const { waiting } = heldRequests();
    const one = sheet("s1", [null]);
    (one.entities as Record<string, unknown>).l = { kind: "net_label", id: "l", name: "P24", at: { x: 0, y: 0 } };
    const document = useDocumentStore();
    document.project = { name: "t", sheets: [one], wire_numbers: { n: {} } } as unknown as Project;
    document.activeSheetId = "s1";
    useWireNumberLabelsStore();
    expect(waiting.map((r) => r.sheetId)).toEqual(["s1"]);
  });

  // ja: 接続ごとの線番があれば、書式の単位をネットに戻したあとも問い合わせる
  it("asks for the numbers of connections, also after the rule is set back to one number per net", async () => {
    const { waiting } = heldRequests();
    const { document } = open(sheet("s1", [null]));
    expect(waiting).toHaveLength(0);
    const key = { a: { entity: "x", pin: "1" }, b: { entity: "y", pin: "1" } };
    document.project = { ...document.project, wire_numbers: { n: {} }, connection_data: [{ key, data: { number: "n" } }] } as unknown as Project;
    document.revision++;
    await settle();
    expect(waiting).toHaveLength(1);
  });
});
