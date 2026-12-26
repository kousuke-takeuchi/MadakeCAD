// 電線品番表ダイアログの仕様テスト (design/opendesign/screens/28-wire-part-table.html)。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Project, type WirePart } from "../ipc";
import { useDocumentStore } from "./document";
import { colorKeyOf, useWirePartTableStore } from "./wireParts";

const part = (color: string, sq: number, part_no: string, note = ""): WirePart => ({ color, sq, part_no, note });

function project(wire_parts: WirePart[], wires: { color: string; sq: number }[] = []): Project {
  const entities = Object.fromEntries(
    wires.map((w, i) => [`w${i}`, { kind: "wire", id: `w${i}`, points: [], ...w } as unknown as Entity]),
  );
  return { wire_parts, sheets: [{ id: "s1", entities }] } as unknown as Project;
}

function openWith(parts: WirePart[], wires: { color: string; sq: number }[] = []) {
  useDocumentStore().project = project(parts, wires);
  const store = useWirePartTableStore();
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

describe("wire part table dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: ダイアログはプロジェクトの電線品番表を下書きに複製して開き、下書きの編集はプロジェクトを変えない
  it("opens with a copy of the project table that can be edited on its own", () => {
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.updateRow(0, { partNo: "SAMPLE0009" });
    expect(store.draft[0]).toEqual({ color: "黒", sq: "1.25", partNo: "SAMPLE0009", note: "" });
    expect(useDocumentStore().project!.wire_parts[0].part_no).toBe("SAMPLE0001");
  });

  // ja: 変更して保存すると、表全体を置き換えるコマンドを1回だけ送って閉じる
  it("replaces the whole table with one command when saved", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.addRow();
    store.updateRow(1, { color: "白", sq: " 0.75 ", partNo: " SAMPLE0002 ", note: " 耐熱 " });
    expect(await store.save()).toBe(2);
    expect(sent).toEqual([
      {
        type: "set_wire_parts",
        wire_parts: [part("黒", 1.25, "SAMPLE0001"), part("白", 0.75, "SAMPLE0002", "耐熱")],
      },
    ]);
    expect(store.open).toBe(false);
  });

  // ja: 内容を変えずに保存すると、コマンドを送らずに閉じる
  it("sends nothing when the table is saved unchanged", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.open).toBe(false);
  });

  // ja: すべての行を削除して保存すると、空の表を送る
  it("saves an empty table after every row is removed", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.removeRow(0);
    await store.save();
    expect(sent).toEqual([{ type: "set_wire_parts", wire_parts: [] }]);
  });

  // ja: キャンセルすると変更を破棄し、コマンドを送らない
  it("discards the changes on cancel", () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.removeRow(0);
    store.cancel();
    expect(store.open).toBe(false);
    store.openDialog();
    expect(store.draft).toHaveLength(1);
    expect(sent).toEqual([]);
  });

  /** ダイアログを開いたまま、表がほかの操作で変わった状態にする。 */
  const changeOutside = (parts: WirePart[]) => (useDocumentStore().project!.wire_parts = parts);

  // ja: 開いている間に表がほかの操作で変わると、1回目の保存は送らずに警告し、2回目の保存で表示中の内容に置き換える
  it("warns on the first save when the table was changed elsewhere and replaces it on the second", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.updateRow(0, { partNo: "SAMPLE0009" });
    changeOutside([part("赤", 2, "SAMPLE0002")]);
    expect(store.outdated).toBe(false);
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.open).toBe(true);
    expect(store.outdated).toBe(true);
    expect(await store.save()).toBe(1);
    expect(sent).toEqual([{ type: "set_wire_parts", wire_parts: [part("黒", 1.25, "SAMPLE0009")] }]);
    expect(store.open).toBe(false);
  });

  // ja: 警告のあとに表がさらに変わると、次の保存も送らずにもう一度警告する
  it("warns again when the table changes once more after the warning", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    changeOutside([part("赤", 2, "SAMPLE0002")]);
    await store.save();
    changeOutside([part("赤", 2, "SAMPLE0003")]);
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.outdated).toBe(true);
    expect(await store.save()).toBe(1);
    expect(sent).toHaveLength(1);
  });

  // ja: ほかの操作で変わった表が表示中の内容と同じなら、警告もコマンドの送信もせずに閉じる
  it("closes without a warning when the outside change equals the rows on screen", async () => {
    const sent = spyCommands();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.updateRow(0, { partNo: "SAMPLE0009" });
    changeOutside([part("黒", 1.25, "SAMPLE0009")]);
    expect(await store.save()).toBeNull();
    expect(sent).toEqual([]);
    expect(store.open).toBe(false);
  });

  // ja: 保存に失敗したら開いたままにして、失敗の理由を持つ
  it("stays open and keeps the reason when saving fails", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue("boom");
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.removeRow(0);
    expect(await store.save()).toBeNull();
    expect(store.open).toBe(true);
    expect(store.saveError).toBe("boom");
  });

  // ja: 空の線色、0以下や数値でない線径、空の電線品番を行と欄ごとに誤りにする
  it("reports an error for each invalid field with its row", () => {
    const store = openWith([
      part("黒", 1.25, "SAMPLE0001"),
      part("白", 0, "SAMPLE0002"),
      part("赤", 0.75, " "),
      part(" ", 0.3, "SAMPLE0005"),
    ]);
    store.updateRow(0, { sq: "0,75" });
    expect(store.errors).toEqual([
      { row: 0, field: "sq" },
      { row: 1, field: "sq" },
      { row: 2, field: "partNo" },
      { row: 3, field: "color" },
    ]);
  });

  // ja: 誤りがあるあいだは保存もCSVの書き出しもしない
  it("neither saves nor exports while a field is invalid", async () => {
    const sent = spyCommands();
    const exported = vi.spyOn(ipc, "exportWirePartsCsv").mockResolvedValue();
    const store = openWith([]);
    store.addRow();
    expect(await store.save()).toBeNull();
    expect(await store.exportCsv("/tmp/a.csv")).toBe(false);
    expect(store.open).toBe(true);
    expect(sent).toEqual([]);
    expect(exported).not.toHaveBeenCalled();
  });

  // ja: 色名の言語、前後の空白、大文字小文字だけが違う同じ線径の行は、先の行を指す重複の警告にする
  it("warns about a later row with the same colour and gauge as an earlier one", () => {
    const store = openWith([
      part("黒", 1.25, "SAMPLE0001"),
      part("白", 1.25, "SAMPLE0002"),
      part(" Black ", 1.25, "SAMPLE0009"),
    ]);
    expect(store.duplicates).toEqual([{ row: 2, first: 0 }]);
    expect(store.errors).toEqual([]);
  });

  // ja: 「図面で使用」は、同じ線色と線径の配線が図面にある行に付き、重複する行は先の行だけに付く
  it("marks the rows whose colour and gauge are wired in the drawing", () => {
    const store = openWith(
      [part("水色", 0.3, "A"), part("白", 0.75, "B"), part("light_blue", 0.3, "C")],
      [{ color: "light_blue", sq: 0.3 }],
    );
    expect(store.used).toEqual([true, false, false]);
  });

  // ja: CSVを読み込むと表の内容が置き換わり、行数を知らせる。コマンドは保存まで送らない
  it("replaces the draft with the rows of an imported CSV without applying them", async () => {
    const sent = spyCommands();
    vi.spyOn(ipc, "parseWirePartsCsv").mockResolvedValue([
      part("black", 1.25, "SAMPLE0101"),
      part("緑/黄", 2, "SAMPLE0102"),
    ]);
    const store = openWith([part("赤", 2, "OLD")]);
    await store.importCsv("csv");
    expect(store.draft.map((r) => r.color)).toEqual(["black", "緑/黄"]);
    expect(store.imported).toBe(2);
    expect(store.importError).toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: 読めないCSVは表を変えず、接頭辞を除いた行番号つきの理由を持つ
  it("keeps the table and shows the line of a CSV that cannot be read", async () => {
    vi.spyOn(ipc, "parseWirePartsCsv").mockRejectedValue(
      new Error('Link API 400: invalid command: 3行目: 線径sqが数値ではありません: "0,75"'),
    );
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    await store.importCsv("csv");
    expect(store.draft).toHaveLength(1);
    expect(store.importError).toBe('3行目: 線径sqが数値ではありません: "0,75"');
    expect(store.imported).toBeNull();
  });

  // ja: 表を編集すると、読み込みの知らせを消す
  it("clears the import message on the next edit", async () => {
    vi.spyOn(ipc, "parseWirePartsCsv").mockResolvedValue([part("黒", 1.25, "A")]);
    const store = openWith([]);
    await store.importCsv("csv");
    store.updateRow(0, { note: "x" });
    expect(store.imported).toBeNull();
  });

  // ja: CSVの書き出しは、保存していない変更を含む表示中の行を渡す
  it("exports the rows on screen including unsaved changes", async () => {
    const exported = vi.spyOn(ipc, "exportWirePartsCsv").mockResolvedValue();
    const store = openWith([part("黒", 1.25, "SAMPLE0001")]);
    store.updateRow(0, { partNo: "SAMPLE0009" });
    expect(await store.exportCsv("/tmp/a.csv")).toBe(true);
    expect(exported).toHaveBeenCalledWith([part("黒", 1.25, "SAMPLE0009")], "/tmp/a.csv");
  });

  // ja: 線色の一覧との照合は、色名の言語、空白、大文字小文字の違いを無視し、一覧に無い色名はどれにも当たらない
  it("matches a stored colour to a listed colour whatever its language or case", () => {
    expect(colorKeyOf(" Light_Blue ")).toBe("light_blue");
    expect(colorKeyOf("水色")).toBe("light_blue");
    expect(colorKeyOf("緑/黄")).toBeNull();
    expect(colorKeyOf("")).toBeNull();
  });
});
