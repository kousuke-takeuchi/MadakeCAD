// 電位の読み込みと「電位の一覧」の状態の仕様。
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type PotentialList, type PotentialRow } from "../ipc";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";
import { isUnset, rowKey, rowOfEntity, sortRows, usePotentialsStore } from "./potentials";

const row = (name: string, over: Partial<PotentialRow> = {}): PotentialRow => ({
  name,
  sheets: ["1"],
  kind: "dc",
  pole: null,
  nominal_v: 24,
  system: null,
  supplies: [],
  origin: "entered",
  labels: [],
  sheet_ids: ["s1"],
  wires: [],
  targets: [{ sheet_id: "s1", entity_id: `e-${name}` }],
  unnamed: false,
  first_pin: null,
  facts: [],
  ...over,
});
const unset = (name: string, over: Partial<PotentialRow> = {}) => row(name, { kind: "unknown", origin: "unknown", nominal_v: null, ...over });
const answer = (...nets: PotentialRow[]): PotentialList => ({ nets });

beforeEach(() => {
  vi.restoreAllMocks();
  setActivePinia(createPinia());
});

describe("loading the potentials", () => {
  // ja: 図面が変わらないあいだは、何度呼んでも1回だけ読み込む
  it("asks once while the drawing does not change", async () => {
    const spy = vi.spyOn(ipc, "potentialList").mockResolvedValue(answer(row("P24")));
    const store = usePotentialsStore();
    await Promise.all([store.ensure(), store.ensure()]);
    await store.ensure();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(store.rows.map((r) => r.name)).toEqual(["P24"]);
  });

  // ja: 編集や元に戻すで図面の版が変わると、読み込み直す
  it("asks again after an edit or an undo", async () => {
    const spy = vi.spyOn(ipc, "potentialList").mockResolvedValue(answer());
    const store = usePotentialsStore();
    await store.ensure();
    useDocumentStore().revision += 1;
    await store.ensure();
    expect(spy).toHaveBeenCalledTimes(2);
  });

  // ja: 読み込み中に何度編集しても、読み終えたあとに1回だけ読み直す
  it("reads once more, not once per edit, when the drawing changes during a load", async () => {
    const doc = useDocumentStore();
    const store = usePotentialsStore();
    let calls = 0;
    vi.spyOn(ipc, "potentialList").mockImplementation(async () => {
      if (++calls === 1) doc.revision += 3;
      return answer(row(`n${calls}`));
    });
    await store.ensure();
    expect(calls).toBe(2);
    expect(store.rows[0].name).toBe("n2");
  });

  // ja: 読み込みに失敗したら前の内容を残し、繰り返し要求しない
  it("keeps what it had and does not retry in a loop when the load fails", async () => {
    const store = usePotentialsStore();
    const spy = vi.spyOn(ipc, "potentialList").mockResolvedValue(answer(row("P24")));
    await store.ensure();
    spy.mockRejectedValue(new Error("x"));
    useDocumentStore().revision += 1;
    await store.ensure();
    expect(spy).toHaveBeenCalledTimes(2);
    expect(store.rows).toHaveLength(1);
  });

  // ja: 最初の読み込みに失敗したときは「ネットがない」とは扱わず、出力に理由を表示する。一覧を開き直すと読み直す
  it("does not take a failed first load for an empty drawing, reports it, and tries again when the list is reopened", async () => {
    const store = usePotentialsStore();
    const spy = vi.spyOn(ipc, "potentialList").mockRejectedValueOnce(new Error("broken")).mockResolvedValue(answer(row("P24")));
    const log = vi.spyOn(useUiStore(), "log");
    await store.ensure();
    await store.ensure();
    expect(store.revision).toBeNull();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(log).toHaveBeenCalledWith(expect.stringContaining("broken"), "error");
    store.open();
    await store.ensure();
    expect(store.rows).toHaveLength(1);
  });
});

describe("the potential list", () => {
  // ja: 不一致を先頭に、次に決定した電位、未設定、名前のないネットの順に並べる
  it("sorts mismatches first, then known potentials, unset nets and unnamed nets", () => {
    const rows = [unset("N001", { unnamed: true }), unset("SIG1"), row("P24"), row("P2"), row("X", { conflicted: true })];
    expect(sortRows(rows).map((r) => r.name)).toEqual(["X", "P2", "P24", "SIG1", "N001"]);
  });

  // ja: 不一致のネットは未設定に数えず、種類を「不明」と入力したネットも未設定にしない
  it("counts neither a mismatch nor an entered unknown kind as unset", () => {
    expect(isUnset(row("a", { conflicted: true, kind: "unknown" }))).toBe(false);
    expect(isUnset(row("b", { kind: "unknown" }))).toBe(false);
    expect(isUnset(unset("c"))).toBe(true);
    expect(isUnset(row("d", { kind: "unknown", origin: "supply" }))).toBe(true);
  });

  // ja: バッジの絞り込みは、もう一度押すと解除する。シートの絞り込みと合わせて使える
  it("filters by badge and by sheet, and a second press removes the badge filter", () => {
    const store = usePotentialsStore();
    store.rows = [row("P24"), unset("SIG1", { sheet_ids: ["s2"] })];
    useDocumentStore().project = { sheets: [{ id: "s1" }, { id: "s2" }] } as never;
    store.toggleFilter("unset");
    expect(store.visible.map((r) => r.name)).toEqual(["SIG1"]);
    store.toggleFilter("unset");
    expect(store.visible).toHaveLength(2);
    store.filterSheet("s2");
    expect(store.onSheet.map((r) => r.name)).toEqual(["SIG1"]);
    store.filterSheet("deleted");
    expect(store.onSheet).toHaveLength(2);
  });

  // ja: 最初の不一致の内訳は、開いた状態で表示する
  it("opens the first mismatch by default", () => {
    const store = usePotentialsStore();
    store.rows = [row("P24"), row("B", { conflicted: true }), row("A", { conflicted: true })];
    expect(store.openRow).toBe(rowKey(store.rows[2]));
    store.openKey = null;
    expect(store.openRow).toBeNull();
  });

  // ja: 開いていた不一致が解消すると、残りの最初の不一致を開く
  it("opens the next mismatch when the open one is solved", () => {
    const store = usePotentialsStore();
    const [a, b] = [row("A", { conflicted: true }), row("B", { conflicted: true })];
    store.rows = [a, b];
    store.openKey = rowKey(a);
    store.rows = [{ ...a, conflicted: false }, b];
    expect(store.openRow).toBe(rowKey(b));
  });

  // ja: 選択した行は、電位を指定して行の選択先が変わっても選択したままになる
  it("keeps the row selected when an entered potential changes its target", () => {
    const labels = [{ sheet_id: "s1", entity_id: "l1" }, { sheet_id: "s1", entity_id: "l2" }];
    expect(rowKey(row("P24", { labels, targets: [labels[0]] }))).toBe(rowKey(row("P24", { labels, targets: [labels[1]] })));
  });

  // ja: 「電位の一覧で確認」は、絞り込みを解いて一覧を開き、そのネットの行を開く
  it("opens the panel at the net and removes the filters", () => {
    const store = usePotentialsStore();
    store.only = "unset";
    store.sheetFilter = "s2";
    const target = row("P24", { conflicted: true });
    store.reveal(target);
    expect([store.panelOpen, store.only, store.sheetFilter]).toEqual([true, null, null]);
    expect([store.openKey, store.selectedKey]).toEqual([rowKey(target), rowKey(target)]);
  });

  // ja: ラベル、印、配線から、それが載っているネットを引く
  it("finds the net of a label or a wire, and nothing for other entities", () => {
    const rows = [row("P24", { labels: [{ sheet_id: "s1", entity_id: "l1" }], wires: [{ sheet_id: "s1", entity_id: "w1" }] })];
    expect(rowOfEntity(rows, "s1", "l1")?.name).toBe("P24");
    expect(rowOfEntity(rows, "s1", "w1")?.name).toBe("P24");
    expect(rowOfEntity(rows, "s2", "w1")).toBeNull();
    expect(rowOfEntity(rows, "s1", "zz")).toBeNull();
  });
});
