// 線番自動採番ダイアログの仕様テスト (docs/internal/specs/m2-drawing-parity.md §2)。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Patch, type Sheet } from "../ipc";
import { useWireNumbersStore } from "./wireNumbers";

function sheet(): Sheet {
  return {
    id: "s1",
    name: "Sheet1",
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: {},
  } as unknown as Sheet;
}

/** ダイアログが送ったコマンドを記録する。patchは採番後のワイヤをそのまま返す。 */
function spyCommands(patch: Patch = { revision: 1, ops: [] }): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return patch;
  });
  return sent;
}

/** 採番結果のpatch (線番付きワイヤのupsert)。 */
function numberedPatch(...nets: string[]): Patch {
  return {
    revision: 2,
    ops: nets.map((net, i) => ({
      op: "entity_upserted",
      sheet_id: "s1",
      entity: {
        kind: "wire",
        id: `w${i}`,
        points: [],
        color: "black",
        sq: 0.3,
        length_m: null,
        part_no: null,
        net,
      },
    })) as Patch["ops"],
  };
}

describe("wire numbering dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 既定は「プロジェクト全体・未採番のみ」で開く
  it("opens on the whole project, numbering only unnumbered wires", () => {
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(store.open).toBe(true);
    expect(store.scope).toBe("project");
    expect(store.mode).toBe("append");
  });

  // ja: 「プロジェクト全体」はシート指定を省き、「現在のシート」はそのシートだけを指定する
  it("omits the sheet id for the whole project and sends it for the current sheet", () => {
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(store.command).toEqual({ type: "renumber_wires", sheet_id: null, mode: "append" });
    store.scope = "sheet";
    expect(store.command).toEqual({ type: "renumber_wires", sheet_id: "s1", mode: "append" });
  });

  // ja: 「手動を除くすべて」と「すべて」は、それぞれの方式のコマンドになる
  it("sends the chosen mode", () => {
    const store = useWireNumbersStore();
    store.openFor(sheet());
    store.mode = "except_manual";
    expect(store.command).toMatchObject({ mode: "except_manual" });
    store.mode = "renumber";
    expect(store.command).toMatchObject({ mode: "renumber" });
  });

  // ja: 「選択した配線」は、開いたときに選んでいた配線だけを指定する。配線を選んでいなければ使えない
  it("limits the run to the wires selected when the dialog was opened", () => {
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(store.selected).toEqual([]);
    store.openFor(sheet(), ["w1", "w2"]);
    store.scope = "selection";
    expect(store.command).toEqual({ type: "renumber_wires", sheet_id: "s1", mode: "append", wires: ["w1", "w2"] });
  });

  // ja: 対象の件数を問い合わせ、方式ごとに採番するものがあるときだけ実行できる
  it("asks for the counts of the target and can run only when the mode has something to number", async () => {
    const counts = { unnumbered: 0, auto: 0, manual: 2, issued: 1, changes: false };
    const spy = vi.spyOn(ipc, "getWireNumberCounts").mockResolvedValue(counts);
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(store.canRun).toBe(false);
    store.scope = "sheet";
    await store.refreshCounts();
    expect(spy).toHaveBeenLastCalledWith("s1", []);
    expect(store.canRun).toBe(false);
    store.mode = "except_manual";
    expect(store.canRun).toBe(false);
    store.mode = "renumber";
    expect(store.canRun).toBe(true);
    store.counts = { ...counts, changes: true };
    store.mode = "append";
    expect(store.canRun).toBe(true);
  });

  // ja: 採番実行はコマンドを1回だけ送り、採番したネット数を返して閉じる
  it("runs one command, reports how many nets were numbered and closes", async () => {
    const sent = spyCommands(numberedPatch("1", "1", "2"));
    const store = useWireNumbersStore();
    store.openFor(sheet());
    const count = await store.run();
    expect(sent).toEqual([{ type: "renumber_wires", sheet_id: null, mode: "append" }]);
    expect(count).toBe(2);
    expect(store.open).toBe(false);
  });

  // ja: 採番で変わった既存の線番は前後の番号で、続きのシートへ書いたことはシート名で控え、次の採番で変わらなければ空に戻る
  it("keeps the changed numbers and the other sheets of the last run for the result message", async () => {
    const renumbered = { changed: [{ old: "10", new: "9" }], other_sheets: ["S2"] };
    spyCommands({ ...numberedPatch("9"), renumbered });
    const store = useWireNumbersStore();
    store.openFor(sheet());
    await store.run();
    expect(store.changed).toEqual(["10→9"]);
    expect(store.otherSheets).toEqual(["S2"]);
    spyCommands(numberedPatch("3"));
    await store.run();
    expect(store.changed).toEqual([]);
    expect(store.otherSheets).toEqual([]);
  });

  // ja: 振り直した番号が前と同じで、状態だけが「自動」に変わったネットも、採番した数に含める
  it("counts a net whose number stays the same but becomes automatic", async () => {
    const number = { id: "n1", text: "1", state: "auto", seq: 1 };
    spyCommands({ ...numberedPatch("2"), ops: [...numberedPatch("2").ops, { op: "wire_number_upserted", number }] } as never);
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(await store.run()).toBe(2);
  });

  // ja: 対象のシートが無いままでは採番せず、何も送らない
  it("does not run without a sheet", async () => {
    const sent = spyCommands();
    const store = useWireNumbersStore();
    store.open = true;
    expect(await store.run()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.open).toBe(true);
  });

  // ja: キャンセルするとコマンドは送られずに閉じる
  it("sends nothing when the dialog is cancelled", () => {
    const sent = spyCommands();
    const store = useWireNumbersStore();
    store.openFor(sheet());
    store.cancel();
    expect(sent).toEqual([]);
    expect(store.open).toBe(false);
  });

  // ja: 採番に失敗したらダイアログは開いたままエラーを表示する
  it("keeps the dialog open and reports the error when numbering fails", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("boom"));
    const store = useWireNumbersStore();
    store.openFor(sheet());
    expect(await store.run()).toBeNull();
    expect(store.open).toBe(true);
    expect(store.error).toContain("boom");
  });
});

describe("線番の書式のダイアログ", () => {
  // ja: 書式のダイアログを開くと、自動採番のダイアログは閉じる
  it("closes the numbering dialog when the format dialog opens", () => {
    setActivePinia(createPinia());
    const store = useWireNumbersStore();
    store.openFor(sheet());
    store.openFormat();
    expect([store.open, store.formatOpen]).toEqual([false, true]);
  });
});
