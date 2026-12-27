// シートの操作 (名前の変更、並べ替え、複製、削除) の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createPinia, setActivePinia } from "pinia";
import { i18n } from "../i18n";
import { ipc, type Command, type Patch, type Sheet } from "../ipc";
import { useDocumentStore } from "./document";
import { useMessagesStore } from "./messages";
import { gapAt, gapToIndex, renameKey, sheetCounts, useSheetOpsStore } from "./sheetOps";
import { useToastsStore } from "./toasts";
import { useWireNumbersStore } from "./wireNumbers";

const symbol = (id: string, reference: string) => ({ kind: "symbol", id, reference });
const sheet = (id: string, name: string, entities: object = {}) =>
  ({ id, name, size: "A3", orientation: "Landscape", zone_cols: 8, zone_rows: 6, entities }) as unknown as Sheet;

const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

/** 送られたコマンド。 */
let sent: any[] = [];
let added: Sheet | null = null;

beforeEach(() => {
  setActivePinia(createPinia());
  sent = [];
  added = null;
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command: Command) => {
    sent.push(command);
    const ops = added ? [{ op: "sheet_added", index: 1, sheet: added }] : [];
    return { revision: sent.length + 1, ops } as Patch;
  });
  const doc = useDocumentStore();
  doc.project = {
    sheets: [
      sheet("s1", "電源回路", { a: symbol("a", "K1"), j: symbol("j", "J1"), w: { kind: "wire", id: "w" } }),
      sheet("s2", "制御回路"),
      sheet("s3", "PLC 入力"),
    ],
  } as never;
  doc.activeSheetId = "s1";
  doc.revision = 1;
});

describe("renaming a sheet", () => {
  // ja: 前後の空白を取り除いた名前で変更する
  it("renames with the spaces around the name removed", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s2", "tree");
    ops.renaming!.draft = "  操作回路 ";
    expect(await ops.commitRename()).toBe(true);
    expect(sent).toEqual([{ type: "rename_sheet", sheet_id: "s2", name: "操作回路" }]);
    expect(ops.renaming).toBeNull();
  });

  // ja: 空の名前と重複した名前は確定できず、入力欄を開いたままにする
  it("keeps the field open for an empty name and a name in use", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s2", "tree");
    ops.renaming!.draft = "   ";
    expect(ops.renameError).toBe("シート名を入力してください。");
    expect(await ops.commitRename()).toBe(false);
    ops.renaming!.draft = "電源回路";
    expect(ops.renameError).toBe("同じ名前のシートがあります。");
    expect(await ops.commitRename()).toBe(false);
    expect(ops.renaming).not.toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: エラーの状態で欄の外へ移ると、元の名前に戻す
  it("goes back to the old name when the field is left with an error", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s2", "tab");
    ops.renaming!.draft = "";
    await ops.blurRename();
    expect(ops.renaming).toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: 名前を変えずに確定しても、編集は行わない
  it("does nothing when the name is unchanged", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s2", "tree");
    await ops.commitRename();
    expect(sent).toEqual([]);
  });

  // ja: 入力中にほかの利用側が名前を変更しても、入力欄を触らずに閉じれば、その変更を元に戻さない
  it("does not undo a rename made by another client when the field is left untouched", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s2", "tree");
    useDocumentStore().project!.sheets[1].name = "操作回路";
    useDocumentStore().project!.sheets[2].name = "制御回路";
    expect(ops.renameError).toBe("");
    await ops.blurRename();
    expect(sent).toEqual([]);
  });

  // ja: 名前の変更を始めても表示中のシートは変わらない (盤レイアウトのシートでも入力欄が隠れない)
  it("does not switch the sheet in view when renaming starts", () => {
    useSheetOpsStore().startRename("s3", "tree");
    expect(useDocumentStore().activeSheetId).toBe("s1");
  });

  // ja: Enterで確定、Escで取り消し。日本語入力の変換中のEnterとEscでは、どちらも行わない
  it("commits with Enter and cancels with Esc, but not while Japanese text is being composed", () => {
    const key = (key: string, over = {}) => ({ key, isComposing: false, keyCode: 0, ...over });
    expect([renameKey(key("Enter")), renameKey(key("Escape")), renameKey(key("a"))]).toEqual(["commit", "cancel", null]);
    for (const name of ["Enter", "Escape"]) {
      expect(renameKey(key(name, { isComposing: true }))).toBeNull();
      expect(renameKey(key(name, { keyCode: 229 }))).toBeNull();
    }
  });
});

describe("sheets changed by another client", () => {
  // ja: 操作中のシートをほかの利用側が削除すると、名前の変更、メニュー、削除の確認を閉じる。元に戻しても再び開かない
  it("closes the rename field, the menu and the delete dialog of a sheet that is gone", () => {
    const ops = useSheetOpsStore();
    const doc = useDocumentStore();
    ops.openMenu("s2", "tree", 0, 0);
    ops.requestDelete("s2");
    ops.openMenu("s2", "tree", 0, 0);
    ops.renaming = { id: "s2", where: "tree", draft: "x", original: "制御回路" };
    const before = doc.project!.sheets;
    doc.project!.sheets = before.filter((s) => s.id !== "s2");
    ops.sheetsChanged();
    doc.project!.sheets = before;
    expect([ops.renaming, ops.menu, ops.deleting]).toEqual([null, null, null]);
  });

  // ja: ドラッグ中にシートの並びが変わると、古い位置へは移動しない。残っているシートの名前の入力は続けられる
  it("drops the outdated drag position but keeps the rename of a sheet that is still there", async () => {
    const ops = useSheetOpsStore();
    ops.startRename("s1", "tree");
    ops.drag = { id: "s3", where: "tree", gap: 0 };
    ops.sheetsChanged();
    await ops.drop();
    expect(sent).toEqual([]);
    expect(ops.renaming?.id).toBe("s1");
  });
});

describe("moving a sheet", () => {
  // ja: 上へ移動と下へ移動は1枚ずつ移動し、端より先へは移動しない
  it("moves by one and stops at both ends", async () => {
    const ops = useSheetOpsStore();
    await ops.move("s1", -1);
    await ops.move("s3", 1);
    expect(sent).toEqual([]);
    await ops.move("s2", 1);
    expect(sent).toEqual([{ type: "move_sheet", sheet_id: "s2", index: 2 }]);
  });

  // ja: ドラッグした位置は行の中央で決め、挿入位置を移動後の順番に直す
  it("turns a drop position into the order after the move", () => {
    const middles = [10, 30, 50];
    expect([gapAt(middles, 0), gapAt(middles, 29), gapAt(middles, 31), gapAt(middles, 90)]).toEqual([0, 1, 2, 3]);
    expect(gapToIndex(2, 0)).toBe(0);
    expect(gapToIndex(0, 3)).toBe(2);
    expect(gapToIndex(1, 1)).toBeNull();
    expect(gapToIndex(1, 2)).toBeNull();
  });
});

describe("duplicating a sheet", () => {
  const copy = () =>
    sheet("s4", "電源回路 (2)", { b: symbol("b", "K2"), c: symbol("c", "J1"), d: symbol("d", "K2"), x: { kind: "wire", id: "x" } });

  // ja: 複製したシートを開き、新しい参照記号の数 (同じ記号のままの部品は数えず、コイルと接点は1個と数える) と線番が未採番であることを通知する
  it("opens the copy and reports the new references (a coil and its contact count once, parts that keep theirs do not count) and the unnumbered wires", async () => {
    added = copy();
    await useSheetOpsStore().duplicate("s1");
    expect(sent).toEqual([{ type: "duplicate_sheet", sheet_id: "s1" }]);
    expect(useDocumentStore().activeSheetId).toBe("s4");
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("ok");
    expect(toast.title).toBe("「電源回路 (2)」を追加しました。");
    expect(toast.body).toBe("部品 1 個に新しい参照記号を付けました。線番は未採番です。");
    expect(toast.actions.map((a) => a.label)).toEqual(["線番を採番..."]);
    toast.actions[0].run();
    expect(useWireNumbersStore().open).toBe(true);
    expect(useWireNumbersStore().sheetId).toBe("s4");
  });

  // ja: 部品も配線もないシートの通知には、本文も採番の操作も付けない
  it("says only that the sheet was added for an empty sheet", async () => {
    added = sheet("s4", "制御回路 (2)");
    await useSheetOpsStore().duplicate("s2");
    const [toast] = useToastsStore().items;
    expect(toast.body).toBeUndefined();
    expect(toast.actions).toEqual([]);
  });
});

describe("deleting a sheet", () => {
  // ja: 確認に表示する部品の数は、同じ参照記号のコイルと接点を1個と数え、参照記号のない部品も数える
  it("counts a coil and its contact as one part in the confirmation", () => {
    const entities = { a: symbol("a", "K1"), b: symbol("b", "K1"), c: symbol("c", ""), w: { kind: "wire", id: "w" } };
    expect(sheetCounts(sheet("s1", "電源回路", entities))).toEqual({ parts: 2, wires: 1 });
  });

  // ja: 削除の前に確認し、確定すると削除する
  it("asks before deleting and deletes when confirmed", async () => {
    const ops = useSheetOpsStore();
    ops.requestDelete("s1");
    expect(ops.deleting?.id).toBe("s1");
    expect(sent).toEqual([]);
    await ops.confirmDelete();
    expect(sent).toEqual([{ type: "remove_sheet", sheet_id: "s1" }]);
    expect(ops.deleting).toBeNull();
  });

  // ja: 最後の1枚は削除せず、確認も表示しない
  it("refuses to delete the last sheet", () => {
    useDocumentStore().project!.sheets = [sheet("s1", "電源回路")];
    const ops = useSheetOpsStore();
    ops.requestDelete("s1");
    expect(ops.deleting).toBeNull();
    expect(useMessagesStore().items.map((m) => m.text)).toEqual(["最後のシートは削除できません。"]);
  });
});
