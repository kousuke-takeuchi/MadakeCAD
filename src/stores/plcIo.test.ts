// PLC I/O割付表エディタの仕様テスト (docs/internal/specs/m4-industrial-core.md §3)。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import {
  ipc,
  type Command,
  type Part,
  type PlcAssignment,
  type PlcModuleInfo,
  type PlcModuleSpec,
  type PlcPoint,
  type Project,
} from "../ipc";
import { i18n } from "../i18n";
import { useDocumentStore } from "./document";
import { autoAddress, autoAddresses, parseAddressIndex, usePlcIoStore } from "./plcIo";
import { useUnsavedConfirmStore, type UnsavedChoice } from "./unsavedConfirm";

/** 三菱の16点入力ユニット (X0から8進で数える)。 */
const di16: PlcModuleSpec = {
  points: 16,
  kind: "DI",
  address_prefix: "X",
  address_style: "mitsubishi",
};

/** 部品DBのPLCモジュール1件 (図面のvalue=型番で引き当てる)。 */
const di16Part: Part = {
  part_no: "MDK-PLC-DI16-MITSUBISHI",
  maker: "",
  name: "PLC入力ユニット 16点",
  category: "plc",
  symbol_id: "plc_di_16p",
  rated_voltage: "DC24V",
  currency: "JPY",
  note: "",
  plc_module: JSON.stringify(di16),
} as unknown as Part;

/** 図面に置かれたPLC1 (16点DI)。 */
const module1: PlcModuleInfo = {
  entity_id: "e1",
  sheet_id: "s1",
  sheet_name: "Sheet1",
  reference: "PLC1",
  value: "MDK-PLC-DI16-MITSUBISHI",
  points: 16,
  kind: "DI",
};

function assignment(
  module_ref: string,
  address: string,
  signal_name = "",
  comment = "",
  id = `${module_ref}-${address}`,
): PlcAssignment {
  return { id, module_ref, address, signal_name, comment };
}

/** PLC1が1つ置かれたプロジェクト。割付表は`assignments`。 */
function project(assignments: PlcAssignment[] = []): Project {
  return {
    format_version: 2,
    name: "P",
    wire_parts: [],
    plc_assignments: assignments,
    sheets: [
      {
        id: "s1",
        name: "Sheet1",
        size: "A3",
        orientation: "Landscape",
        zone_cols: 4,
        zone_rows: 6,
        title_block: {},
        revisions: [],
        entities: {
          e1: {
            kind: "symbol",
            id: "e1",
            symbol_id: "plc_di_16p",
            at: { x: 100, y: 100 },
            rotation: 0,
            mirror: false,
            reference: "PLC1",
            value: "MDK-PLC-DI16-MITSUBISHI",
            attrs: {},
          },
        },
      },
    ],
  } as unknown as Project;
}

function point(n: number, extra: Partial<PlcPoint> = {}): PlcPoint {
  return { point: n, address: "", signal_name: "", comment: "", target: "", wire_no: "", ...extra };
}

/** バックエンドの応答を差し替える。 */
function mockBackend(
  options: { modules?: PlcModuleInfo[]; parts?: Part[]; points?: PlcPoint[] } = {},
) {
  vi.spyOn(ipc, "listPlcModules").mockResolvedValue(options.modules ?? [module1]);
  vi.spyOn(ipc, "listPlcModuleParts").mockResolvedValue(options.parts ?? [di16Part]);
  vi.spyOn(ipc, "getPlcAssignments").mockResolvedValue(options.points ?? []);
}

/** ストアが送ったコマンドを記録する。 */
function spyCommands(): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 2, ops: [] };
  });
  return sent;
}

/** PLC1を開いた状態のストア。 */
async function opened(assignments: PlcAssignment[] = []) {
  useDocumentStore().project = project(assignments);
  const store = usePlcIoStore();
  await store.openEditor();
  return store;
}

describe("PLC address numbering", () => {
  // ja: 三菱のアドレスは8進で数えるので X7 の次は X10 になる
  it("counts Mitsubishi addresses in octal so X7 is followed by X10", () => {
    expect(autoAddresses(di16, 0).slice(0, 10)).toEqual([
      "X0", "X1", "X2", "X3", "X4", "X5", "X6", "X7", "X10", "X11",
    ]);
  });

  // ja: Siemensのアドレスは「バイト.ビット」(1バイト8点) で数える
  it("writes Siemens addresses as a byte and a bit", () => {
    const spec: PlcModuleSpec = {
      points: 8,
      kind: "DI",
      address_prefix: "%I",
      address_style: "siemens",
    };
    expect(autoAddress(spec, 0)).toBe("%I0.0");
    expect(autoAddress(spec, 9)).toBe("%I1.1");
  });

  // ja: Allen-Bradleyのアドレスは「ワード/ビット」(1ワード16点) で数える
  it("writes Allen-Bradley addresses as a word and a bit", () => {
    const spec: PlcModuleSpec = {
      points: 16,
      kind: "DI",
      address_prefix: "I:",
      address_style: "ab",
    };
    expect(autoAddress(spec, 0)).toBe("I:0/0");
    expect(autoAddress(spec, 17)).toBe("I:1/1");
  });

  // ja: 自動採番の開始アドレスは何点目から始めるかを表す (2枚目のユニットは続き番号から振れる)
  it("starts the automatic numbering from the point the start address names", () => {
    expect(autoAddresses(di16, 16).slice(0, 3)).toEqual(["X20", "X21", "X22"]);
    expect(parseAddressIndex(di16, "X20")).toBe(16);
    expect(parseAddressIndex(di16, "x0")).toBe(0);
  });

  // ja: アドレス体系に合わない開始アドレスは受け付けない (採番できないため)
  it("refuses a start address that does not match the address style of the module", () => {
    expect(parseAddressIndex(di16, "X8")).toBeNull();
    expect(parseAddressIndex(di16, "Y0")).toBeNull();
    expect(parseAddressIndex(di16, "")).toBeNull();
  });
});

describe("PLC I/O assignment editor", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 開くと図面に置かれているPLCモジュールを読み込み、先頭のモジュールを表示する
  it("loads the PLC modules placed in the drawing and shows the first one", async () => {
    mockBackend();
    const store = await opened();
    expect(store.open).toBe(true);
    expect(store.modules).toHaveLength(1);
    expect(store.moduleRef).toBe("PLC1");
    expect(store.spec).toEqual(di16);
  });

  // ja: グリッドはモジュールの点数ぶんの行になり、未割付の行にも自動採番の候補アドレスが出る
  it("shows one grid row per I/O point with the address it would get from the numbering", async () => {
    mockBackend();
    const store = await opened();
    expect(store.rows).toHaveLength(16);
    expect(store.rows[0]).toMatchObject({ point: 1, address: "", autoAddress: "X0", signalName: "" });
    expect(store.rows[8].autoAddress).toBe("X10");
  });

  // ja: 割付表に保存済みの行はアドレス・信号名・コメントがそのまま表示される
  it("shows the address, the signal name and the comment of the rows already saved", async () => {
    mockBackend({
      points: [point(1, { address: "X0", signal_name: "非常停止入力", comment: "NC接点" })],
    });
    const store = await opened([assignment("PLC1", "X0", "非常停止入力", "NC接点")]);
    expect(store.rows[0]).toMatchObject({
      address: "X0",
      signalName: "非常停止入力",
      comment: "NC接点",
    });
  });

  // ja: 接続先と線番は図面から読んだ値で、編集はできない (読み取り専用の列)
  it("takes the target and the wire number of each point from the drawing", async () => {
    mockBackend({
      points: [point(1, { address: "X0", target: "PB1:3", wire_no: "15" })],
    });
    const store = await opened([assignment("PLC1", "X0")]);
    expect(store.rows[0]).toMatchObject({ target: "PB1:3", wireNo: "15" });
  });

  // ja: 「自動採番で埋める」は開始アドレスから全行のアドレスを埋め、信号名とコメントは触らない
  it("fills every address from the start address without touching signal names", async () => {
    mockBackend({ points: [point(1, { address: "X0", signal_name: "非常停止入力" })] });
    const store = await opened([assignment("PLC1", "X0", "非常停止入力")]);
    store.fillAddresses();
    expect(store.rows.map((r) => r.address).slice(0, 3)).toEqual(["X0", "X1", "X2"]);
    expect(store.rows[0].signalName).toBe("非常停止入力");
  });

  // ja: 開始アドレスを変えて自動採番すると、その番号から続けて振られる
  it("renumbers from the start address the user typed", async () => {
    mockBackend();
    const store = await opened();
    store.startAddress = "X20";
    store.fillAddresses();
    expect(store.rows.map((r) => r.address).slice(0, 3)).toEqual(["X20", "X21", "X22"]);
  });

  // ja: アドレス体系に合わない開始アドレスで自動採番するとエラーになり、表は変わらない
  it("reports an error and changes no address when the start address does not match the style", async () => {
    mockBackend();
    const store = await opened();
    store.startAddress = "X8";
    expect(store.fillAddresses()).toBe(false);
    expect(store.error).toMatch(/invalid command: .*X8.*X0/);
    expect(store.rows.every((r) => r.address === "")).toBe(true);
  });

  // ja: 開始アドレスが空欄なら先頭のアドレスから採番し、前のエラーは消える
  it("numbers from the first address when the start address is left empty", async () => {
    mockBackend();
    const store = await opened();
    store.startAddress = "Y0";
    store.fillAddresses();
    store.startAddress = "  ";
    expect(store.fillAddresses()).toBe(true);
    expect(store.error).toBeNull();
    expect(store.rows[0].address).toBe("X0");
  });

  // ja: 8進の最後の桁の7は開始アドレスにでき、その次はX10になる
  it("accepts the last octal digit as a start address and continues with X10", async () => {
    mockBackend();
    const store = await opened();
    store.startAddress = "X7";
    expect(store.fillAddresses()).toBe(true);
    expect(store.rows.map((r) => r.address).slice(0, 2)).toEqual(["X7", "X10"]);
  });

  // ja: 保存はset_plc_assignmentsコマンド1回で、編集した表がまとめてプロジェクトへ入る
  it("saves the whole table with a single set_plc_assignments command", async () => {
    mockBackend();
    const sent = spyCommands();
    const store = await opened();
    store.fillAddresses();
    store.updateRow(0, { signalName: "非常停止入力" });
    expect(store.dirty).toBe(true);
    await store.save();
    expect(sent).toHaveLength(1);
    const command = sent[0] as { type: string; assignments: PlcAssignment[] };
    expect(command.type).toBe("set_plc_assignments");
    expect(command.assignments).toHaveLength(16);
    expect(command.assignments[0]).toMatchObject({
      module_ref: "PLC1",
      address: "X0",
      signal_name: "非常停止入力",
    });
  });

  // ja: 保存しても他のモジュールの行は順番も中身もそのまま残る
  it("keeps the rows of the other modules untouched when saving", async () => {
    mockBackend();
    const sent = spyCommands();
    const store = await opened([
      assignment("PLC2", "Y0", "運転表示"),
      assignment("PLC1", "X0", "非常停止入力"),
    ]);
    store.updateRow(0, { comment: "NC接点" });
    await store.save();
    const command = sent[0] as { assignments: PlcAssignment[] };
    expect(command.assignments[0]).toMatchObject({ module_ref: "PLC2", signal_name: "運転表示" });
    expect(command.assignments[1]).toMatchObject({ module_ref: "PLC1", comment: "NC接点" });
  });

  // ja: すでにある行はidを引き継ぐので、保存し直しても表の同一性が保たれる
  it("keeps the id of the rows that already exist in the table", async () => {
    mockBackend({ points: [point(1, { address: "X0" })] });
    const sent = spyCommands();
    const store = await opened([assignment("PLC1", "X0", "", "", "row-1")]);
    store.updateRow(0, { signalName: "非常停止入力" });
    await store.save();
    const command = sent[0] as { assignments: PlcAssignment[] };
    expect(command.assignments[0].id).toBe("row-1");
  });

  // ja: 何も編集していなければ保存してもコマンドは送らない
  it("sends no command when nothing was edited", async () => {
    mockBackend();
    const sent = spyCommands();
    const store = await opened();
    expect(store.dirty).toBe(false);
    await store.save();
    expect(sent).toEqual([]);
  });

  // ja: 末尾の空行は保存しない (途中の空行は点番号がずれないよう残す)
  it("drops the empty rows at the end while keeping a blank row in the middle", async () => {
    mockBackend();
    const sent = spyCommands();
    const store = await opened();
    store.updateRow(0, { address: "X0", signalName: "非常停止入力" });
    store.updateRow(2, { address: "X2", signalName: "リミットSW" });
    await store.save();
    const command = sent[0] as { assignments: PlcAssignment[] };
    expect(command.assignments).toHaveLength(3);
    expect(command.assignments[1]).toMatchObject({ address: "", signal_name: "" });
  });

  // ja: CSVを読み込むと、そのモジュールの行だけがCSVの中身で置き換わる (undo一発で戻る)
  it("imports a CSV file into the table of the selected module", async () => {
    mockBackend();
    const importCsv = vi
      .spyOn(ipc, "importPlcAssignmentsCsv")
      .mockResolvedValue({ revision: 2, ops: [] });
    const store = await opened();
    const csv = "アドレス,信号名,コメント\nX0,非常停止入力,NC接点\n";
    expect(await store.importCsv(csv)).toBe(true);
    expect(importCsv).toHaveBeenCalledWith("PLC1", csv);
  });

  // ja: 列数の合わないCSVはエラーになり、表は一切変わらない
  it("reports the error of a malformed CSV and leaves the table alone", async () => {
    mockBackend();
    vi.spyOn(ipc, "importPlcAssignmentsCsv").mockRejectedValue(new Error("2行目: 列数が2です"));
    const store = await opened();
    expect(await store.importCsv("X0,非常停止入力\n")).toBe(false);
    expect(store.error).toContain("列数");
    expect(store.rows[0].address).toBe("");
  });

  // ja: 図面が外から変わったら (結線の追加やundo) 接続先・線番の列を取り直す
  it("refreshes the wiring columns when the drawing changes from outside the editor", async () => {
    mockBackend({ points: [point(1, { address: "X0" })] });
    const store = await opened([assignment("PLC1", "X0")]);
    expect(store.rows[0].target).toBe("");

    vi.spyOn(ipc, "getPlcAssignments").mockResolvedValue([
      point(1, { address: "X0", target: "PB1:3", wire_no: "15" }),
    ]);
    await store.refresh();
    expect(store.rows[0]).toMatchObject({ target: "PB1:3", wireNo: "15" });
  });

  // ja: 編集の途中で図面が変わっても、まだ保存していない信号名は消えない
  it("keeps the unsaved signal names while refreshing after an outside change", async () => {
    mockBackend();
    const store = await opened();
    store.updateRow(0, { signalName: "非常停止入力" });
    vi.spyOn(ipc, "getPlcAssignments").mockResolvedValue([
      point(1, { address: "X0", target: "PB1:3", wire_no: "15" }),
    ]);
    await store.refresh();
    expect(store.rows[0].signalName).toBe("非常停止入力");
    expect(store.rows[0].target).toBe("PB1:3");
  });

  // ja: 編集していないときの外からの変更は、表そのものを読み直す
  it("reloads the table itself after an outside change when nothing is being edited", async () => {
    mockBackend();
    const store = await opened();
    vi.spyOn(ipc, "getPlcAssignments").mockResolvedValue([
      point(1, { address: "X0", signal_name: "非常停止入力" }),
    ]);
    await store.refresh();
    expect(store.rows[0].signalName).toBe("非常停止入力");
    expect(store.dirty).toBe(false);
  });

  // ja: エディタを閉じている間は図面が変わっても読み込みに行かない
  it("does not fetch anything while the editor is closed", async () => {
    mockBackend();
    const store = usePlcIoStore();
    await store.refresh();
    expect(ipc.listPlcModules).not.toHaveBeenCalled();
  });

  // ja: PLCモジュールが1つも置かれていなければ表は空になり、保存も生成もできない
  it("shows an empty table when no PLC module is placed", async () => {
    mockBackend({ modules: [] });
    const store = await opened();
    expect(store.rows).toEqual([]);
    expect(store.moduleRef).toBeNull();
    expect(store.canGenerate).toBe(false);
  });

  // ja: 閉じると下書きと選択を捨てる
  it("throws away the draft when the editor is closed", async () => {
    mockBackend();
    const store = await opened();
    store.updateRow(0, { signalName: "非常停止入力" });
    store.close();
    expect(store.open).toBe(false);
    expect(store.rows).toEqual([]);
    expect(store.dirty).toBe(false);
  });
});

describe("PLC I/O sheet generation settings", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 生成設定の既定はJIS慣行の縦バス+横ラング・ラング間隔10mm・先頭スキップ0・新しいページ・分割の単位8点
  it("defaults to a vertical bus ladder with a 10mm rung spacing", async () => {
    mockBackend();
    const store = await opened();
    store.openGenerate();
    expect(store.generateOpen).toBe(true);
    expect(store.options).toEqual({
      rung_spacing_mm: 10,
      start_skip: 0,
      ladder_style: "vertical-bus",
      placement: "new-ladder",
      split_unit: 8,
    });
    expect(store.saveOptions).toBe(true);
  });

  // ja: 生成は選んだ設定と、部品DBから引いたモジュール定義でI/O図面を作る。設定はその前にプロジェクトへ保存する
  it("saves the settings to the project and generates the I/O sheet from them and the module spec", async () => {
    mockBackend();
    const sent = spyCommands();
    const generate = vi.spyOn(ipc, "generatePlcSheet").mockResolvedValue({ revision: 3, ops: [] });
    const store = await opened([assignment("PLC1", "X0", "非常停止入力")]);
    store.openGenerate();
    store.options.rung_spacing_mm = 12.5;
    store.options.start_skip = 2;
    expect(await store.generate()).toBe(true);
    const expected = {
      rung_spacing_mm: 12.5,
      start_skip: 2,
      ladder_style: "vertical-bus",
      placement: "new-ladder",
      split_unit: 8,
    };
    expect(sent).toEqual([{ type: "set_plc_sheet_options", options: expected }]);
    expect(generate).toHaveBeenCalledWith("PLC1", di16, expected);
    expect(store.generateOpen).toBe(false);
  });

  // ja: 横バス+縦ラングと「同居し必要なら分割」(分割の単位つき) でも生成できる
  it("generates with the horizontal bus style and the share-or-split placement", async () => {
    mockBackend();
    spyCommands();
    const generate = vi.spyOn(ipc, "generatePlcSheet").mockResolvedValue({ revision: 3, ops: [] });
    const store = await opened();
    store.openGenerate();
    store.options.ladder_style = "horizontal-bus";
    store.options.placement = "share-or-split";
    store.options.split_unit = 4;
    expect(store.canGenerate).toBe(true);
    expect(await store.generate()).toBe(true);
    expect(generate.mock.calls[0][2]).toMatchObject({ ladder_style: "horizontal-bus", placement: "share-or-split", split_unit: 4 });
  });

  // ja: プロジェクトに保存した設定は、次に生成ダイアログを開いたときの初期値になり、変えずに生成すれば保存し直さない
  it("starts from the settings saved with the project and does not save them again when unchanged", async () => {
    mockBackend();
    const sent = spyCommands();
    vi.spyOn(ipc, "generatePlcSheet").mockResolvedValue({ revision: 3, ops: [] });
    const store = await opened();
    const saved = { rung_spacing_mm: 15, start_skip: 1, ladder_style: "horizontal-bus" as const, placement: "share-if-fits" as const, split_unit: 16 };
    useDocumentStore().project!.plc_generate = saved;
    store.openGenerate();
    expect(store.options).toEqual(saved);
    expect(await store.generate()).toBe(true);
    expect(sent).toEqual([]);
  });

  // ja: 「プロジェクトに保存」を外して生成すると、設定は保存しない
  it("does not save the settings when saving with the project is unchecked", async () => {
    mockBackend();
    const sent = spyCommands();
    vi.spyOn(ipc, "generatePlcSheet").mockResolvedValue({ revision: 3, ops: [] });
    const store = await opened();
    store.openGenerate();
    store.saveOptions = false;
    store.options.rung_spacing_mm = 15;
    expect(await store.generate()).toBe(true);
    expect(sent).toEqual([]);
  });

  // ja: 未保存の編集があれば、生成の前に割付表を保存する (図面のラベルが下書きと一致する)
  it("saves the pending edits before generating the sheet", async () => {
    mockBackend();
    const sent = spyCommands();
    vi.spyOn(ipc, "generatePlcSheet").mockResolvedValue({ revision: 3, ops: [] });
    const store = await opened();
    store.updateRow(0, { address: "X0", signalName: "非常停止入力" });
    store.openGenerate();
    expect(await store.generate()).toBe(true);
    expect(sent[0]).toMatchObject({ type: "set_plc_assignments" });
    expect(sent[1]).toMatchObject({ type: "set_plc_sheet_options" });
  });

  // ja: 部品DBに無い型番のモジュールは、種別どおりの既定のアドレス体系 (三菱) で扱う
  it("falls back to the default address style when the module is not in the parts library", async () => {
    mockBackend({ parts: [] });
    const store = await opened();
    expect(store.spec).toEqual({
      points: 16,
      kind: "DI",
      address_prefix: "X",
      address_style: "mitsubishi",
    });
    expect(store.rows[0].autoAddress).toBe("X0");
  });
});

/** 図面に置かれた2枚目のモジュールPLC2。 */
const module2: PlcModuleInfo = { ...module1, entity_id: "e2", reference: "PLC2" };

/** PLC1の表を開き、1行目の信号名を未保存のまま編集した状態。 */
async function edited() {
  mockBackend({ modules: [module1, module2] });
  const store = await opened();
  store.updateRow(0, { signalName: "非常停止入力" });
  return store;
}

/** 確認ダイアログに答えて、操作が終わるまで待つ。 */
async function answer(choice: UnsavedChoice, pending: Promise<void>) {
  useUnsavedConfirmStore().answer(choice);
  await pending;
}

describe("PLC I/O editor with unsaved changes", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 保存していない編集があるまま閉じると、表の名前を示して保存するかを確認する
  it("asks whether to save, naming the table, before closing with unsaved edits", async () => {
    const store = await edited();
    const pending = store.requestClose();
    expect(useUnsavedConfirmStore().name).toBe(i18n.global.t("plcIo.titleWith", { reference: "PLC1" }));
    expect(store.open).toBe(true);
    await answer("cancel", pending);
  });

  // ja: 確認で「保存」を選ぶと、割付表を保存してから閉じる
  it("saves the table and then closes when the user chooses to save", async () => {
    const sent = spyCommands();
    const store = await edited();
    await answer("save", store.requestClose());
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ type: "set_plc_assignments" });
    expect(store.open).toBe(false);
  });

  // ja: 保存に失敗したら閉じずに、入力した内容とエラーを残す
  it("stays open with the edits when saving fails on close", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("書き込めません"));
    const store = await edited();
    await answer("save", store.requestClose());
    expect(store.open).toBe(true);
    expect(store.rows[0].signalName).toBe("非常停止入力");
    expect(store.dirty).toBe(true);
    expect(store.error).toContain("書き込めません");
  });

  // ja: 確認で「保存しない」を選ぶと、何も保存せずに閉じる
  it("closes without saving when the user chooses not to save", async () => {
    const sent = spyCommands();
    const store = await edited();
    await answer("discard", store.requestClose());
    expect(sent).toEqual([]);
    expect(store.open).toBe(false);
  });

  // ja: 確認で「キャンセル」を選ぶと、表は開いたままで入力した内容も残る
  it("keeps the table open with its edits when the user cancels closing", async () => {
    const sent = spyCommands();
    const store = await edited();
    await answer("cancel", store.requestClose());
    expect(sent).toEqual([]);
    expect(store.open).toBe(true);
    expect(store.rows[0].signalName).toBe("非常停止入力");
  });

  // ja: 編集していなければ、確認せずにそのまま閉じる
  it("closes without asking when nothing was edited", async () => {
    mockBackend();
    const store = await opened();
    await store.requestClose();
    expect(useUnsavedConfirmStore().name).toBeNull();
    expect(store.open).toBe(false);
  });

  // ja: 保存していない編集があるまま別のモジュールを選ぶと、切り替える前に保存するかを確認する
  it("asks whether to save before switching to another module with unsaved edits", async () => {
    const store = await edited();
    const pending = store.requestSelectModule("PLC2");
    expect(useUnsavedConfirmStore().name).toBe(i18n.global.t("plcIo.titleWith", { reference: "PLC1" }));
    expect(store.moduleRef).toBe("PLC1");
    await answer("cancel", pending);
  });

  // ja: モジュールの切り替えで「保存」を選ぶと、元のモジュールの表を保存してから切り替える
  it("saves the current module and then switches when the user chooses to save", async () => {
    const sent = spyCommands();
    const store = await edited();
    await answer("save", store.requestSelectModule("PLC2"));
    const command = sent[0] as { assignments: PlcAssignment[] };
    expect(command.assignments[0]).toMatchObject({ module_ref: "PLC1", signal_name: "非常停止入力" });
    expect(store.moduleRef).toBe("PLC2");
  });

  // ja: モジュールの切り替えで保存に失敗したら、切り替えずに入力した内容を残す
  it("stays on the current module with the edits when saving fails on switching", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("書き込めません"));
    const store = await edited();
    await answer("save", store.requestSelectModule("PLC2"));
    expect(store.moduleRef).toBe("PLC1");
    expect(store.rows[0].signalName).toBe("非常停止入力");
  });

  // ja: モジュールの切り替えで「保存しない」を選ぶと、何も保存せずに切り替える
  it("switches without saving when the user chooses not to save", async () => {
    const sent = spyCommands();
    const store = await edited();
    await answer("discard", store.requestSelectModule("PLC2"));
    expect(sent).toEqual([]);
    expect(store.moduleRef).toBe("PLC2");
    expect(store.dirty).toBe(false);
  });

  // ja: モジュールの切り替えで「キャンセル」を選ぶと、元のモジュールと入力した内容が残る
  it("stays on the current module with its edits when the user cancels switching", async () => {
    const store = await edited();
    await answer("cancel", store.requestSelectModule("PLC2"));
    expect(store.moduleRef).toBe("PLC1");
    expect(store.rows[0].signalName).toBe("非常停止入力");
  });

  // ja: 編集していなければ、確認せずにそのままモジュールを切り替える
  it("switches modules without asking when nothing was edited", async () => {
    mockBackend({ modules: [module1, module2] });
    const store = await opened();
    await store.requestSelectModule("PLC2");
    expect(useUnsavedConfirmStore().name).toBeNull();
    expect(store.moduleRef).toBe("PLC2");
  });
});

describe("PLC I/O CSV import with unsaved changes", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  const csv = "X0,手動送り,\n";
  const spyImport = () => vi.spyOn(ipc, "importPlcAssignmentsCsv").mockResolvedValue({ revision: 2, ops: [] });

  // ja: 保存していない入力があるときは、CSVを読み込む前に保存するかを確認する
  it("asks whether to save before importing a CSV over unsaved input", async () => {
    const importCsv = spyImport();
    const store = await edited();
    const pending = store.requestImportCsv(csv);
    expect(useUnsavedConfirmStore().name).toBe(i18n.global.t("plcIo.titleWith", { reference: "PLC1" }));
    expect(importCsv).not.toHaveBeenCalled();
    useUnsavedConfirmStore().answer("discard");
    expect(await pending).toBe(true);
    expect(importCsv).toHaveBeenCalledWith("PLC1", csv);
  });

  // ja: CSVの読み込みの確認で「保存」を選ぶと、入力を保存してから読み込む
  it("saves the input and then imports when the user chooses to save", async () => {
    const sent = spyCommands();
    const importCsv = spyImport();
    const store = await edited();
    const pending = store.requestImportCsv(csv);
    useUnsavedConfirmStore().answer("save");
    expect(await pending).toBe(true);
    expect(sent[0]).toMatchObject({ type: "set_plc_assignments" });
    expect(importCsv).toHaveBeenCalledTimes(1);
  });

  // ja: CSVの読み込みの確認でキャンセルすると、読み込まず、入力した内容が残る
  it("does not import and keeps the input when the user cancels", async () => {
    const importCsv = spyImport();
    const store = await edited();
    const pending = store.requestImportCsv(csv);
    useUnsavedConfirmStore().answer("cancel");
    expect(await pending).toBeNull();
    expect(importCsv).not.toHaveBeenCalled();
    expect(store.rows[0].signalName).toBe("非常停止入力");
  });

  // ja: 保存していない入力がなければ、確認せずにCSVを読み込む
  it("imports without asking when nothing was edited", async () => {
    mockBackend();
    spyImport();
    const store = await opened();
    expect(await store.requestImportCsv(csv)).toBe(true);
    expect(useUnsavedConfirmStore().name).toBeNull();
  });
});

/** 呼んだ順に、後から好きな順で応答か失敗を返せる読み取り。 */
function deferred<T>() {
  const pending: { resolve: (value: T) => void; reject: (reason: unknown) => void }[] = [];
  return {
    call: () => new Promise<T>((resolve, reject) => pending.push({ resolve, reject })),
    pending,
  };
}

describe("PLC I/O editor with answers that arrive out of order", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: モジュールを続けて切り替えたとき、前のモジュールの表が遅れて届いても、選んだモジュールの表と入力中の内容を残す
  it("keeps the chosen module's table and edits when another module's answer arrives later", async () => {
    mockBackend({ modules: [module1, { ...module1, reference: "PLC2" }] });
    const store = await opened();
    const answers = deferred<PlcPoint[]>();
    vi.spyOn(ipc, "getPlcAssignments").mockImplementation(answers.call);
    const first = store.selectModule("PLC1");
    const second = store.selectModule("PLC2");
    answers.pending[1].resolve([point(1, { comment: "PLC2" })]);
    await second;
    store.draft[0].comment = "入力中";
    answers.pending[0].resolve([point(1, { comment: "PLC1" })]);
    await first;
    expect(store.points[0].comment).toBe("PLC2");
    expect(store.draft[0].comment).toBe("入力中");
  });

  // ja: 読み込みの途中で閉じた場合、あとから届いた表は残らない
  it("keeps nothing when the editor was closed before the table arrived", async () => {
    mockBackend();
    const store = await opened();
    const answers = deferred<PlcPoint[]>();
    vi.spyOn(ipc, "getPlcAssignments").mockImplementation(answers.call);
    const loading = store.reload();
    await vi.waitFor(() => expect(answers.pending).toHaveLength(1));
    store.close();
    answers.pending[0].resolve([point(1)]);
    await loading;
    expect(store.points).toEqual([]);
    expect(store.draft).toEqual([]);
  });
});
