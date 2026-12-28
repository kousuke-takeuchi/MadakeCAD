// 端末処理のルールのダイアログの仕様テスト (画面38)。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Project, type TerminationRule } from "../ipc";
import { useDocumentStore } from "./document";
import { useTerminationRulesStore } from "./terminationRules";

const rule = (part_no: string, more: Partial<TerminationRule> = {}): TerminationRule => ({
  ...more,
  treatment: { kind: "ferrule", part_no, strip_mm: 8 },
});

function openWith(termination_rules: TerminationRule[] = []) {
  useDocumentStore().project = { termination_rules, sheets: [] } as unknown as Project;
  const store = useTerminationRulesStore();
  store.openDialog();
  return store;
}

function spyCommands(): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  return sent;
}

describe("termination rule dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: ダイアログはプロジェクトのルールを下書きに複製して開き、変更がないあいだ保存できない
  it("opens with a copy of the rules and cannot save without a change", () => {
    const store = openWith([rule("SAMPLE-F05", { sq_max: 0.5 })]);
    expect(store.draft).toEqual([{ sqMin: "", sqMax: "0.5", terminalKind: "", treatment: "ferrule", partNo: "SAMPLE-F05", strip: "8" }]);
    expect(store.canSave).toBe(false);
  });

  // ja: 保存すると表全体を置き換えるコマンドを1回だけ送って閉じる
  it("replaces the whole table with one command", async () => {
    const sent = spyCommands();
    const store = openWith([rule("SAMPLE-F05", { sq_max: 0.5 })]);
    store.addRow();
    store.updateRow(1, { sqMin: " 1.25 ", sqMax: "2", terminalKind: "fuse", treatment: "ring", partNo: " SAMPLE-R2 ", strip: "" });
    expect(await store.save()).toBe(2);
    expect(sent).toEqual([
      {
        type: "set_termination_rules",
        rules: [
          rule("SAMPLE-F05", { sq_max: 0.5 }),
          { sq_min: 1.25, sq_max: 2, terminal_kind: "fuse", treatment: { kind: "ring", part_no: "SAMPLE-R2" } },
        ],
      },
    ]);
    expect(store.open).toBe(false);
  });

  // ja: 行を上下に移動でき、先頭より上と末尾より下には移動しない
  it("moves a row up and down within the table", () => {
    const store = openWith([rule("A"), rule("B")]);
    store.moveRow(0, -1);
    store.moveRow(1, 1);
    expect(store.draft.map((r) => r.partNo)).toEqual(["A", "B"]);
    store.moveRow(1, -1);
    expect(store.draft.map((r) => r.partNo)).toEqual(["B", "A"]);
    expect(store.selected).toBe(0);
  });

  // ja: すべての行を削除して保存すると、空の表を送る
  it("saves an empty table after every row is deleted", async () => {
    const sent = spyCommands();
    const store = openWith([rule("A")]);
    store.removeRow(0);
    await store.save();
    expect(sent).toEqual([{ type: "set_termination_rules", rules: [] }]);
  });

  // ja: 下限が上限を超える行、負の線径、0以下のストリップ長は誤りになり、保存できない
  it("reports wrong sizes and strip lengths and refuses to save", async () => {
    const sent = spyCommands();
    const store = openWith();
    store.addRow();
    store.updateRow(0, { sqMin: "2", sqMax: "0.75" });
    store.addRow();
    store.updateRow(1, { strip: "0" });
    store.addRow();
    store.updateRow(2, { sqMin: "-1", sqMax: "abc" });
    expect(store.errors).toEqual([
      { row: 0, kind: "range", fields: ["sqMin", "sqMax"] },
      { row: 1, kind: "strip", fields: ["strip"] },
      { row: 2, kind: "sq", fields: ["sqMin", "sqMax"] },
    ]);
    expect(store.canSave).toBe(false);
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: 下限と上限が同じ値の行と、下限が0の行は誤りにならない
  it("accepts equal bounds and a lower bound of zero", () => {
    const store = openWith();
    store.addRow();
    store.updateRow(0, { sqMin: "0", sqMax: "0" });
    expect(store.errors).toEqual([]);
  });

  // ja: 先の行が後の行の条件をすべて含むと、後の行は使用されないと知らせる。警告があっても保存できる
  it("warns about a row that an earlier row covers", () => {
    const store = openWith([rule("ALL"), rule("BIG", { sq_min: 3.5 })]);
    expect(store.unused).toEqual([{ row: 1, first: 0, all: true }]);
    store.moveRow(1, -1);
    expect(store.unused).toEqual([]);
    expect(store.canSave).toBe(true);
  });

  // ja: 線径の条件がある行は、線径の条件がない行を含まない。端子の種類が違う行も含まない
  it("does not treat a narrower row as covering a wider one", () => {
    const store = openWith([
      rule("RANGE", { sq_min: 0.5, sq_max: 2 }),
      rule("FUSE", { terminal_kind: "fuse", sq_min: 0.75, sq_max: 1.25 }),
      rule("ANY"),
    ]);
    expect(store.unused).toEqual([{ row: 1, first: 0, all: false }]);
    store.updateRow(0, { terminalKind: "disconnect" });
    expect(store.unused).toEqual([]);
  });

  // ja: 開いている間にほかの操作でルールが変わると知らせ、保存するとこの表で置き換える
  it("notices a change made elsewhere and replaces it on save", async () => {
    const sent = spyCommands();
    const store = openWith([rule("A")]);
    useDocumentStore().project!.termination_rules = [rule("B")];
    expect(store.outdated).toBe(true);
    expect(store.canSave).toBe(true);
    await store.save();
    expect(sent).toEqual([{ type: "set_termination_rules", rules: [rule("A")] }]);
  });

  // ja: 保存に失敗したら、ダイアログを開いたまま理由を表示する
  it("stays open with the reason when saving fails", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("invalid command: 線径の下限が上限を超えています"));
    const store = openWith([rule("A")]);
    store.removeRow(0);
    expect(await store.save()).toBeNull();
    expect(store.open).toBe(true);
    expect(store.saveError).toBeTruthy();
  });

  // ja: 保存中はキャンセルできず、保存できたら画面が閉じる
  it("cannot be cancelled while the rules are being saved", async () => {
    let finish = () => {};
    vi.spyOn(ipc, "executeCommand").mockImplementation(
      () => new Promise((resolve) => (finish = () => resolve({ revision: 1, ops: [] }))),
    );
    const store = openWith([rule("A")]);
    store.removeRow(0);
    const saving = store.save();
    store.cancel();
    expect(store.open).toBe(true);
    finish();
    expect(await saving).toBe(0);
    expect(store.open).toBe(false);
  });
});
