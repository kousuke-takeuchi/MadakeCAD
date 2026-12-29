// 選択と編集の決まり: 非表示の要素は選べない、図形・ハーネス・ケーブル・盤の要素も回転と反転ができる、
// マクロは反転して置ける、ツールを抜けると案内が消える、失敗はトーストで伝える。
import { createPinia, setActivePinia } from "pinia";
import { reactive } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { setLocale } from "../i18n";
import { ipc, type Command, type Entity, type Macro, type Patch, type Project, type Sheet, type SymbolDef } from "../ipc";
import en from "../locales/en.json";
import { useDocumentStore } from "../stores/document";
import { useToastsStore } from "../stores/toasts";
import { useUiStore } from "../stores/ui";
import { useMessagesStore } from "../stores/messages";
import { EditorController } from "./controller";

const emptyPatch: Patch = { revision: 1, ops: [] };

const resistor: SymbolDef = {
  id: "res",
  name: "Resistor",
  name_ja: "抵抗",
  category: "passive",
  ref_prefix: "R",
  primitives: [],
  pins: [
    { number: "1", name: "1", at: { x: -5, y: 0 }, dir: "left" },
    { number: "2", name: "2", at: { x: 5, y: 0 }, dir: "right" },
  ],
};

const as = (e: object) => e as unknown as Entity;
const part = (id: string, x: number, y: number) =>
  as({ kind: "symbol", id, symbol_id: "res", at: { x, y }, rotation: 0, mirror: false, reference: id, value: "", attrs: {} });
const wire = (id: string, ...points: [number, number][]) =>
  as({ kind: "wire", id, points: points.map(([x, y]) => ({ x, y })), color: "red", sq: 0.75, length_m: null, part_no: null, net: null });
const rectShape = (id: string, x0: number, y0: number, x1: number, y1: number) =>
  as({ kind: "shape", id, shape: "rect", points: [{ x: x0, y: y0 }, { x: x1, y: y1 }], stroke: "default", stroke_width_mm: 0.25, dashed: false });
const harness = (id: string) =>
  as({ kind: "harness", id, name: "W1", note: "", points: [{ x: 0, y: 0 }, { x: 20, y: 0 }, { x: 20, y: 10 }, { x: 0, y: 10 }] });
const cable = (id: string) =>
  as({ kind: "cable", id, reference: "W1", part_no: "", core_count: 1, sq: 0, points: [{ x: 0, y: 0 }, { x: 10, y: 20 }], cores: [], shield: null, length_m: null });
const footprint = (id: string, x: number, y: number) =>
  as({ kind: "footprint", id, at: { x, y }, w: 20, h: 40, rotation: 0, reference: "K1", part_no: "" });
const rail = (id: string) => as({ kind: "din_rail", id, y: 100, x1: 0, x2: 100 });

function setup(entities: Entity[], kind: "schematic" | "panel" = "schematic") {
  const doc = useDocumentStore();
  const sheet: Sheet = {
    id: "sheet-1",
    name: "sheet-1",
    kind,
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
  doc.symbols = [resistor];
  doc.project = { sheets: [sheet] } as unknown as Project;
  doc.activeSheetId = sheet.id;
  const controller = reactive(new EditorController(doc)) as EditorController;
  controller.attach();
  // 1mm = 1px にして、画面座標をそのまま用紙座標として書けるようにする
  controller.vp.scale = 1;
  controller.viewSize = { w: 400, h: 300 };
  return { doc, controller, ui: useUiStore() };
}

/** 送られた編集を、1回の編集ごとに1要素 (コマンドの配列) として記録する。 */
function spyEdits() {
  const edits: Command[][] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    edits.push([command]);
    return emptyPatch;
  });
  vi.spyOn(ipc, "executeBatch").mockImplementation(async (commands) => {
    edits.push(commands);
    return emptyPatch;
  });
  return edits;
}

function key(k: string, mods: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return { key: k, code: k, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, ...mods } as KeyboardEvent;
}

const down = () => ({ button: 0, shiftKey: false, altKey: false }) as PointerEvent;

function updatedEntity(commands: Command[], id: string): Entity {
  for (const c of commands) if (c.type === "update_entity" && c.entity.id === id) return c.entity;
  throw new Error(`${id} の更新が無い`);
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
  setLocale("en");
});

describe("elements hidden by a display class", () => {
  // ja: 表示クラスで非表示にした部品は、クリックしても選択されない
  it("cannot be picked with a click", () => {
    const { controller, ui } = setup([part("p1", 100, 100)]);
    expect(controller.hitTest({ x: 100, y: 100 })).toBe("p1");
    ui.toggleViewClass("symbols");
    expect(controller.hitTest({ x: 100, y: 100 })).toBeNull();
  });

  // ja: 非表示の部品の下にある、表示中の配線はクリックで選択できる
  it("lets a visible wire under a hidden part be picked", () => {
    const { controller, ui } = setup([part("p1", 100, 100), wire("w1", [90, 100], [110, 100])]);
    ui.toggleViewClass("symbols");
    expect(controller.hitTest({ x: 100, y: 100 })).toBe("w1");
  });

  // ja: どの種類の要素も、属する表示クラスを非表示にするとクリックで選択できなくなる
  it("applies to every kind of element", () => {
    const cases: [Entity, { x: number; y: number }, Parameters<ReturnType<typeof useUiStore>["toggleViewClass"]>[0]][] = [
      [wire("e", [0, 50], [40, 50]), { x: 20, y: 50 }, "wires"],
      [as({ kind: "junction", id: "e", at: { x: 20, y: 50 } }), { x: 20, y: 50 }, "wires"],
      [as({ kind: "net_label", id: "e", at: { x: 20, y: 50 }, name: "P24", rotation: 0 }), { x: 20, y: 50 }, "net_labels"],
      [rectShape("e", 0, 0, 40, 30), { x: 20, y: 0 }, "shapes"],
      [harness("e"), { x: 10, y: 0 }, "harness"],
      [cable("e"), { x: 5, y: 10 }, "harness"],
    ];
    for (const [entity, at, viewClass] of cases) {
      setActivePinia(createPinia());
      const { controller, ui } = setup([entity]);
      expect(controller.hitTest(at)).toBe("e");
      ui.toggleViewClass(viewClass);
      expect(controller.hitTest(at)).toBeNull();
    }
  });

  // ja: 非表示にした盤の要素は、盤レイアウトシートでもクリックで選択できない
  it("applies to panel elements on a panel sheet", () => {
    const { controller, ui } = setup([footprint("f1", 100, 100)], "panel");
    expect(controller.hitTest({ x: 110, y: 120 })).toBe("f1");
    ui.toggleViewClass("panel");
    expect(controller.hitTest({ x: 110, y: 120 })).toBeNull();
  });

  // ja: 範囲選択は、非表示の要素を選択に含めない
  it("are left out of a box selection", async () => {
    const { doc, controller, ui } = setup([part("p1", 100, 100), wire("w1", [90, 120], [110, 120])]);
    ui.toggleViewClass("symbols");
    controller.onPointerDown({ x: 50, y: 50 }, down());
    controller.onPointerMove({ x: 150, y: 150 });
    await controller.onPointerUp();
    expect([...doc.selection]).toEqual(["w1"]);
  });

  // ja: すべて選択 (Cmd+A / Ctrl+A) は、非表示の要素を選択に含めない
  it("are left out of select all", async () => {
    const { doc, controller, ui } = setup([part("p1", 100, 100), wire("w1", [90, 120], [110, 120])]);
    ui.toggleViewClass("wires");
    await controller.onKeyDown(key("a", { metaKey: true }));
    expect([...doc.selection]).toEqual(["p1"]);
  });

  // ja: 選択中の要素の表示クラスを非表示にすると、その要素は選択から外れる
  it("drop out of the selection when their class is hidden", () => {
    const { doc, controller, ui } = setup([part("p1", 100, 100), wire("w1", [90, 120], [110, 120])]);
    controller.selectAll();
    expect(doc.selection.size).toBe(2);
    ui.toggleViewClass("symbols");
    expect([...doc.selection]).toEqual(["w1"]);
  });

  // ja: 選択中の要素を非表示にしてから Delete を押しても、非表示の要素は削除されない
  it("are not deleted by Delete after being hidden while selected", async () => {
    const { controller, ui } = setup([part("p1", 100, 100), wire("w1", [90, 120], [110, 120])]);
    const edits = spyEdits();
    controller.selectAll();
    ui.toggleViewClass("symbols");
    await controller.onKeyDown(key("Delete"));
    expect(edits).toEqual([[{ type: "delete_entities", sheet_id: "sheet-1", ids: ["w1"] }]]);
  });

  // ja: 非表示の要素だけを選んでいた場合、非表示にしたあとの Delete は何も削除しない
  it("leave nothing to delete when everything selected was hidden", async () => {
    const { controller, ui } = setup([part("p1", 100, 100)]);
    const edits = spyEdits();
    controller.selectAll();
    ui.toggleViewClass("symbols");
    await controller.onKeyDown(key("Delete"));
    expect(edits).toEqual([]);
  });

  // ja: 表示クラスを表示へ戻すと、また選択できる
  it("can be picked again once the class is shown", () => {
    const { controller, ui } = setup([part("p1", 100, 100)]);
    ui.toggleViewClass("symbols");
    ui.toggleViewClass("symbols");
    expect(controller.hitTest({ x: 100, y: 100 })).toBe("p1");
  });

  // ja: 検索結果などからのジャンプ先が非表示の表示クラスなら、その表示クラスを表示へ戻して選択する
  it("are shown again when a jump selects them", () => {
    const { doc, controller, ui } = setup([part("p1", 100, 100)]);
    ui.toggleViewClass("symbols");
    controller.reveal(["p1"]);
    expect(ui.isClassVisible("symbols")).toBe(true);
    expect([...doc.selection]).toEqual(["p1"]);
  });

  // ja: 寸法ツールで非表示の盤の部品の位置をクリックしても、その部品には結び付かない (クリックした点から測る)
  it("are not bound by the dimension tool", () => {
    const { controller, ui } = setup([footprint("f1", 40, 40)], "panel");
    controller.setTool("dimension");
    controller.onPointerDown({ x: 45, y: 45 }, down());
    expect(controller.dimFirst).toEqual({ kind: "footprint", id: "f1" });
    controller.setTool("select");
    ui.toggleViewClass("panel");
    controller.setTool("dimension");
    controller.onPointerDown({ x: 45, y: 45 }, down());
    expect(controller.dimFirst).toEqual({ kind: "point", at: { x: 45, y: 45 } });
  });

  // ja: 参照記号や線番のように要素を持たない表示クラスを非表示にしても、選択は変わらない
  it("keep the selection when a class without elements is hidden", () => {
    const { doc, controller, ui } = setup([part("p1", 100, 100)]);
    controller.selectAll();
    ui.toggleViewClass("refs");
    ui.toggleViewClass("grid");
    expect([...doc.selection]).toEqual(["p1"]);
  });
});

describe("rotating and mirroring shapes, harnesses, cables and panel elements", () => {
  // ja: 図形を選んで R を押すと、図形が中心のまわりに90度回る (1回の編集)
  it("R turns a selected shape a quarter turn about its centre", async () => {
    const { doc, controller } = setup([rectShape("s1", 0, 0, 20, 10)]);
    const edits = spyEdits();
    doc.selection = new Set(["s1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toHaveLength(1);
    const turned = updatedEntity(edits[0], "s1") as Entity & { points: { x: number; y: number }[] };
    // 中心 (10,5) のまわりに回るので、幅10・高さ20の矩形になる
    const xs = turned.points.map((p) => p.x);
    const ys = turned.points.map((p) => p.y);
    expect([Math.min(...xs), Math.max(...xs)]).toEqual([5, 15]);
    expect([Math.min(...ys), Math.max(...ys)]).toEqual([-5, 15]);
  });

  // ja: 図形を選んで X を押すと左右に、Y を押すと上下に反転する
  it("X and Y mirror a selected shape", async () => {
    const line = as({ kind: "shape", id: "s1", shape: "line", points: [{ x: 0, y: 0 }, { x: 20, y: 10 }], stroke: "default", stroke_width_mm: 0.25, dashed: false });
    const { doc, controller } = setup([line]);
    const edits = spyEdits();
    doc.selection = new Set(["s1"]);
    await controller.onKeyDown(key("x"));
    expect(updatedEntity(edits[0], "s1")).toMatchObject({ points: [{ x: 20, y: 0 }, { x: 0, y: 10 }] });
    await controller.onKeyDown(key("y"));
    expect(updatedEntity(edits[1], "s1")).toMatchObject({ points: [{ x: 0, y: 10 }, { x: 20, y: 0 }] });
  });

  // ja: ハーネス境界とケーブルも、選んで R を押すと回る
  it("R turns a selected harness boundary and a cable", async () => {
    const { doc, controller } = setup([harness("h1"), cable("c1")]);
    const edits = spyEdits();
    doc.selection = new Set(["h1", "c1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toHaveLength(1);
    expect(edits[0].map((c) => c.type)).toEqual(["update_entity", "update_entity"]);
    expect(updatedEntity(edits[0], "h1")).not.toEqual(doc.activeSheet!.entities.h1);
    expect(updatedEntity(edits[0], "c1")).toMatchObject({ kind: "cable", cores: [] });
  });

  // ja: 部品と図形を一緒に選んで回すと、両方が同じ中心のまわりに回り、元に戻す1回で戻る
  it("turns parts and shapes together as one edit", async () => {
    const { doc, controller } = setup([part("p1", 10, 10), rectShape("s1", 0, 0, 20, 20)]);
    const edits = spyEdits();
    doc.selection = new Set(["p1", "s1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toHaveLength(1);
    expect(updatedEntity(edits[0], "p1")).toMatchObject({ rotation: 90, at: { x: 10, y: 10 } });
    expect(updatedEntity(edits[0], "s1")).toBeTruthy();
  });

  // ja: フットプリントを選んで R を押すと、その場で0度と90度が入れ替わる
  it("R toggles a selected footprint between 0 and 90 degrees in place", async () => {
    const { doc, controller } = setup([footprint("f1", 100, 100)], "panel");
    const edits = spyEdits();
    doc.selection = new Set(["f1"]);
    await controller.onKeyDown(key("r"));
    // 幅20・高さ40の矩形の中心 (110,120) はそのままで、幅40・高さ20になる
    expect(updatedEntity(edits[0], "f1")).toMatchObject({ rotation: 90, at: { x: 90, y: 110 }, w: 20, h: 40 });
  });

  // ja: 盤の要素を複数選んで X を押すと、全体の中心で左右に反転する
  it("X mirrors several panel elements about their common centre", async () => {
    const { doc, controller } = setup([footprint("f1", 0, 0), footprint("f2", 80, 0)], "panel");
    const edits = spyEdits();
    doc.selection = new Set(["f1", "f2"]);
    await controller.onKeyDown(key("x"));
    expect(updatedEntity(edits[0], "f1")).toMatchObject({ at: { x: 80, y: 0 } });
    expect(updatedEntity(edits[0], "f2")).toMatchObject({ at: { x: 0, y: 0 } });
  });

  // ja: DINレールは回転できないので、R を押しても変更されず、変更しなかった数をステータスバーに表示する
  it("leaves a DIN rail alone on R and says how many items were left", async () => {
    const { doc, controller, ui } = setup([rail("r1"), footprint("f1", 0, 0)], "panel");
    const edits = spyEdits();
    doc.selection = new Set(["r1", "f1"]);
    await controller.onKeyDown(key("r"));
    expect(edits[0].map((c) => (c.type === "update_entity" ? c.entity.id : c.type))).toEqual(["f1"]);
    expect(ui.lastMessage).toBe(en.ui.transformSkippedLog.split(" | ")[0].replace("{count}", "1"));
  });

  // ja: 回転できない要素だけを選んで R を押したときは、図面を変更しない
  it("sends no edit when nothing selected can be rotated", async () => {
    const { doc, controller } = setup([rail("r1")], "panel");
    const edits = spyEdits();
    doc.selection = new Set(["r1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toEqual([]);
  });

  // ja: すべての要素を変換できたときは、変更しなかった数のメッセージを表示しない
  it("shows no left-alone message when everything was transformed", async () => {
    const { doc, controller, ui } = setup([rectShape("s1", 0, 0, 20, 10)]);
    spyEdits();
    doc.selection = new Set(["s1"]);
    await controller.onKeyDown(key("r"));
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });
});

function addSymbol(id: string, x: number, y: number, rotation = 0): Command {
  return { type: "add_entity", sheet_id: "nil", entity: { ...(part(id, x, y) as Entity & { kind: "symbol" }), rotation } };
}

function macro(): Macro {
  return {
    id: "motor_dol",
    name: "Motor",
    name_ja: "モータ",
    description: "",
    description_ja: "",
    category: "",
    base_point: { x: 0, y: 0 },
    commands: [addSymbol("s1", 10, 5)],
    variants: [{ key: "B", name: "B", name_ja: "B", commands: [addSymbol("s2", 20, 0, 90)] }],
    placeholders: [],
    value_sets: [],
  };
}

describe("mirroring a macro while placing it", () => {
  // ja: マクロの配置中に X を押すと、左右に反転したマクロを置く
  it("X places the macro mirrored left to right", async () => {
    const inline = vi.spyOn(ipc, "applyMacroInline").mockResolvedValue(emptyPatch);
    const library = vi.spyOn(ipc, "applyMacro").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    expect(await controller.onKeyDown(key("x"))).toBe(true);
    await controller.commitMacro({ x: 100, y: 100 });
    expect(library).not.toHaveBeenCalled();
    const [sent, variant, , , at, rotation] = inline.mock.calls[0];
    expect(variant).toBe("A");
    expect(at).toEqual({ x: 100, y: 100 });
    expect(rotation).toBe(0);
    const first = sent.commands[0];
    expect(first.type === "add_entity" && first.entity).toMatchObject({ at: { x: -10, y: 5 }, mirror: true });
  });

  // ja: マクロの配置中に Y を押すと、上下に反転したマクロを置く (左右反転して180度回したもの)
  it("Y places the macro mirrored top to bottom", async () => {
    const inline = vi.spyOn(ipc, "applyMacroInline").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.onKeyDown(key("y"));
    await controller.commitMacro({ x: 100, y: 100 });
    expect(inline.mock.calls[0][5]).toBe(180);
    const first = inline.mock.calls[0][0].commands[0];
    expect(first.type === "add_entity" && first.entity).toMatchObject({ at: { x: -10, y: 5 }, mirror: true });
  });

  // ja: X を2回押すと反転が解け、ライブラリのマクロとして置く
  it("pressing X twice puts the macro back as it was", async () => {
    const library = vi.spyOn(ipc, "applyMacro").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.onKeyDown(key("x"));
    await controller.onKeyDown(key("x"));
    await controller.commitMacro({ x: 100, y: 100 });
    expect(library).toHaveBeenCalledWith("motor_dol", "A", null, "sheet-1", { x: 100, y: 100 }, 0);
  });

  // ja: 反転したマクロでも、Tab で選んだバリアントと、選んだ値セットで置く
  it("keeps the chosen variant and value set when mirrored", async () => {
    const inline = vi.spyOn(ipc, "applyMacroInline").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro(), { valueSet: "1_5_kw" });
    await controller.onKeyDown(key("Tab"));
    await controller.onKeyDown(key("x"));
    await controller.commitMacro({ x: 0, y: 0 });
    const [sent, variant, valueSet] = inline.mock.calls[0];
    expect(variant).toBe("B");
    expect(valueSet).toBe("1_5_kw");
    const second = sent.variants[0].commands[0];
    expect(second.type === "add_entity" && second.entity).toMatchObject({ at: { x: -20, y: 0 }, rotation: 270, mirror: true });
  });

  // ja: 貼り付け (Cmd+V / Ctrl+V) で置く要素も、X で反転できる
  it("mirrors pasted items too", async () => {
    const inline = vi.spyOn(ipc, "applyMacroInline").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro(), { fromLibrary: false });
    await controller.onKeyDown(key("x"));
    await controller.commitMacro({ x: 0, y: 0 });
    const first = inline.mock.calls[0][0].commands[0];
    expect(first.type === "add_entity" && first.entity).toMatchObject({ mirror: true });
  });

  // ja: 別のマクロを配置し始めると、前の配置の反転は引き継がない
  it("starts the next placement unmirrored", async () => {
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.onKeyDown(key("x"));
    controller.startMacroPlacement(macro());
    expect(controller.placeMirror).toBe(false);
    expect(controller.macroApplyArgs({ x: 0, y: 0 })).toMatchObject({ kind: "library" });
  });
});

describe("a macro that cannot be inserted", () => {
  // ja: マクロを挿入できなかったときは、トーストで失敗を伝え、配置を続けられる
  it("shows a toast and stays in macro placement", async () => {
    vi.spyOn(ipc, "applyMacro").mockRejectedValue("invalid command: unknown symbol_id: \"x\"");
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.commitMacro({ x: 0, y: 0 });
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("err");
    expect(toast.title).toBe(en.toast.macroInsertFailed);
    expect(toast.body).toContain("unknown symbol_id");
    expect(controller.tool).toBe("macro");
    // 元の理由は記録にも残す
    expect(useMessagesStore().items.slice(-1)[0]?.text).toContain("unknown symbol_id");
  });

  // ja: 理由が内部のエラーのときは、トーストには一般的な説明だけを表示する
  it("hides an internal reason behind a plain sentence", async () => {
    vi.spyOn(ipc, "applyMacro").mockRejectedValue(new Error("sheet not found: 3f1c"));
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.commitMacro({ x: 0, y: 0 });
    expect(useToastsStore().items[0].body).toBe(en.failure.generic);
  });

  // ja: マクロを挿入できたときは、トーストを表示しない
  it("shows no toast when the macro is inserted", async () => {
    vi.spyOn(ipc, "applyMacro").mockResolvedValue(emptyPatch);
    const { controller } = setup([]);
    controller.startMacroPlacement(macro());
    await controller.commitMacro({ x: 0, y: 0 });
    expect(useToastsStore().items).toEqual([]);
  });
});

describe("the status bar hint of a tool", () => {
  // ja: 配線ツールに入ると配線の案内を表示し、Esc で選択ツールへ戻ると基本の案内へ戻る
  it("goes back to the basic hint when Esc leaves the wire tool", async () => {
    const { controller, ui } = setup([]);
    controller.setTool("wire");
    expect(ui.lastMessage).toBe(en.ui.wireHint);
    await controller.onKeyDown(key("Escape"));
    expect(controller.tool).toBe("select");
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });

  // ja: 配線ツールから別のツールへ直接切り替えたときも、配線の案内は残らない
  it("does not keep the wire hint when switching straight to another tool", () => {
    const { controller, ui } = setup([]);
    controller.setTool("wire");
    controller.setTool("harness");
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });

  // ja: ツールに入ったあとに画面が出した案内も、選択ツールへ戻ると消える
  it("clears a hint logged by the screen after entering a tool", async () => {
    const { controller, ui } = setup([]);
    controller.setTool("place", "res");
    ui.log("Placing a symbol: click a position");
    await controller.onKeyDown(key("Escape"));
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });

  // ja: マクロの配置を Esc でやめたときも、配置の案内は消える
  it("clears the macro placement hint on Esc", async () => {
    const { controller, ui } = setup([]);
    controller.startMacroPlacement(macro());
    ui.log("Placing macro");
    await controller.onKeyDown(key("Escape"));
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });

  // ja: シートを切り替えてツールが選択ツールへ戻ったときも、案内は消える
  it("clears the hint when a sheet switch ends the tool", () => {
    const { doc, controller, ui } = setup([]);
    doc.project!.sheets.push({ ...doc.project!.sheets[0], id: "sheet-2", entities: {} });
    controller.setTool("wire");
    doc.activeSheetId = "sheet-2";
    expect(controller.tool).toBe("select");
    expect(ui.lastMessage).toBe(en.ui.welcome);
  });

  // ja: 選択ツールのまま出たメッセージは、選択ツールを選び直しても消えない
  it("keeps a message when the select tool is chosen again", () => {
    const { controller, ui } = setup([]);
    ui.log("Saved");
    controller.setTool("select");
    expect(ui.lastMessage).toBe("Saved");
  });

  // ja: 予約接点を置いて選択ツールへ戻ったときは、置いた結果のメッセージを表示する
  it("shows the result message after a reserved contact is placed and the tool ends", async () => {
    const { controller, ui } = setup([]);
    spyEdits();
    controller.startContactPlacement("K1", "res", "K1 13-14 NO");
    controller.onPointerMove({ x: 50, y: 50 });
    await controller.dropPlacement({ x: 50, y: 50 });
    expect(controller.tool).toBe("select");
    expect(ui.lastMessage).toBe(en.devices.placedLog.replace("{label}", "K1 13-14 NO"));
  });

  // ja: 起動時の案内に挙げるキー (W、Delete、Cmd+Z / Ctrl+Z、F) は、どれも実際に動作する
  it("the startup hint names only keys that work", () => {
    const { doc, controller } = setup([part("p1", 100, 100)]);
    doc.selection = new Set(["p1"]);
    for (const k of [key("w"), key("Delete"), key("z", { metaKey: true }), key("z", { ctrlKey: true }), key("f")]) {
      expect(controller.keyAction(k)).not.toBeNull();
    }
    for (const word of ["W", "Delete", "Z", "F"]) expect(en.ui.welcome).toContain(word);
  });
});

describe("pinch zoom from WebKit gesture events", () => {
  // ja: トラックパッドのピンチ (ジェスチャイベント) は、指の位置を中心に拡大する
  it("zooms about the pinch position", () => {
    const { controller } = setup([]);
    controller.onPinch({ x: 100, y: 100 }, { phase: "start", scale: 1, timeStamp: 0 });
    controller.onPinch({ x: 100, y: 100 }, { phase: "change", scale: 1.5, timeStamp: 16 });
    expect(controller.vp.scale).toBeCloseTo(1.5);
    expect(controller.vp.toWorld({ x: 100, y: 100 })).toEqual({ x: 100, y: 100 });
  });

  // ja: ジェスチャイベントが位置を持たないときは、カーソルの位置を中心に拡大する
  it("zooms about the cursor when the event carries no position", () => {
    const { controller } = setup([]);
    controller.onPointerMove({ x: 40, y: 30 });
    controller.onPinch(null, { phase: "start", scale: 1, timeStamp: 0 });
    controller.onPinch(null, { phase: "change", scale: 2, timeStamp: 16 });
    expect(controller.vp.toWorld({ x: 40, y: 30 })).toEqual({ x: 40, y: 30 });
    expect(controller.vp.scale).toBeCloseTo(2);
  });
});
