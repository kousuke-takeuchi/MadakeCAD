// 作図操作 (配線ツール、移動・回転・反転、採番、選択とキー操作、シートと表示) の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { reactive, watchEffect } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import {
  ipc,
  type Command,
  type Entity,
  type Patch,
  type Point,
  type Project,
  type Sheet,
  type SymbolDef,
} from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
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

function part(id: string, x: number, y: number, reference = "R1"): Entity {
  return {
    kind: "symbol",
    id,
    symbol_id: "res",
    at: { x, y },
    rotation: 0,
    mirror: false,
    reference,
    value: "",
    attrs: {},
  };
}

function wire(id: string, ...points: [number, number][]): Entity {
  return {
    kind: "wire",
    id,
    points: points.map(([x, y]) => ({ x, y })),
    color: "red",
    sq: 0.75,
    length_m: null,
    part_no: null,
    net: null,
  };
}

function sheetOf(id: string, entities: Entity[], extra: Partial<Sheet> = {}): Sheet {
  return {
    id,
    name: id,
    kind: "schematic",
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
    ...extra,
  };
}

function seedSheets(...sheets: Sheet[]) {
  const doc = useDocumentStore();
  doc.symbols = [resistor];
  doc.project = { sheets } as unknown as Project;
  doc.activeSheetId = sheets[0].id;
  return doc;
}

/** 1mm = 1px にして、画面座標をそのまま用紙座標として書けるようにする。 */
function controllerAt(doc: ReturnType<typeof useDocumentStore>): EditorController {
  const controller = reactive(new EditorController(doc)) as EditorController;
  controller.attach();
  controller.vp.scale = 1;
  return controller;
}

function setup(...entities: Entity[]) {
  const doc = seedSheets(sheetOf("sheet-1", entities));
  return { doc, controller: controllerAt(doc) };
}

/** 送られた編集を、1回の編集ごとに1要素 (コマンドの配列) として記録する。 */
function spyEdits() {
  const edits: Command[][] = [];
  const single = vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    edits.push([command]);
    return emptyPatch;
  });
  const batch = vi.spyOn(ipc, "executeBatch").mockImplementation(async (commands) => {
    edits.push(commands);
    return emptyPatch;
  });
  return { edits, single, batch };
}

/** 待たずに発行された編集が終わるのを待つ。 */
const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

function down(): PointerEvent {
  return { button: 0, shiftKey: false, altKey: false } as PointerEvent;
}

function key(k: string, mods: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return {
    key: k,
    code: k === " " ? "Space" : k,
    metaKey: false,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    ...mods,
  } as KeyboardEvent;
}

function click(controller: EditorController, x: number, y: number) {
  controller.onPointerDown({ x, y }, down());
}

async function drag(
  controller: EditorController,
  from: Point,
  to: Point,
  ev?: { altKey: boolean },
) {
  controller.onPointerDown(from, down());
  controller.onPointerMove(to, ev);
  await controller.onPointerUp();
}

function addedWirePoints(commands: Command[] | undefined): Point[] {
  const c = commands?.[0];
  if (c?.type !== "add_entity" || c.entity.kind !== "wire") throw new Error("配線の追加ではない");
  return c.entity.points;
}

function updated(commands: Command[], id: string): Entity {
  for (const c of commands) {
    if (c.type === "update_entity" && c.entity.id === id) return c.entity;
  }
  throw new Error(`${id} の更新が無い`);
}

function wireEnds(e: Entity): Point[] {
  if (e.kind !== "wire") throw new Error("配線ではない");
  return [e.points[0], e.points[e.points.length - 1]];
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
});

describe("wire tool", () => {
  // ja: 縦横にずれた2点をクリックしてEnterを押すと、横から先のL字の配線ができ、配線ツールのままになる
  it("draws an L-shaped wire, horizontal first, from two clicks finished with Enter", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(edits).toHaveLength(1);
    expect(addedWirePoints(edits[0])).toEqual([
      { x: 50, y: 50 },
      { x: 100, y: 50 },
      { x: 100, y: 80 },
    ]);
    expect(controller.tool).toBe("wire");
  });

  // ja: 2点目の前に / を押すと折れ曲がりの向きが入れ替わり、縦から先になる
  it("flips the corner to vertical first when / is pressed before the second click", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    await controller.onKeyDown(key("/"));
    click(controller, 100, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(addedWirePoints(edits[0])[1]).toEqual({ x: 50, y: 80 });
  });

  // ja: 配線を描いている間にVを押すと、次の区間は縦から先になる
  it("draws the next segment vertical first after V is pressed", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    await controller.onKeyDown(key("v"));
    click(controller, 100, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(addedWirePoints(edits[0])[1]).toEqual({ x: 50, y: 80 });
  });

  // ja: 配線を描いている間にHを押すと、次の区間は横から先になる
  it("draws the next segment horizontal first after H is pressed", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    await controller.onKeyDown(key("/"));
    await controller.onKeyDown(key("h"));
    click(controller, 100, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(addedWirePoints(edits[0])[1]).toEqual({ x: 100, y: 50 });
  });

  // ja: 描いている途中でEscを押すと配線は捨てられ、配線ツールのままになる
  it("discards the half-drawn wire on Esc and stays in the wire tool", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 80);
    await controller.onKeyDown(key("Escape"));
    expect(controller.tool).toBe("wire");
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(edits).toHaveLength(0);
  });

  // ja: 配線を捨てたあとにもう一度Escを押すと選択ツールへ戻る
  it("returns to the select tool on a second Esc", async () => {
    const { controller } = setup();
    controller.setTool("wire");
    click(controller, 50, 50);
    await controller.onKeyDown(key("Escape"));
    await controller.onKeyDown(key("Escape"));
    expect(controller.tool).toBe("select");
  });

  // ja: 配線ツールで右クリックすると配線が確定し、配線ツールのままになる
  it("finishes the wire on a right click and stays in the wire tool", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 50);
    expect(controller.onRightClick()).toBe(true);
    await flush();
    expect(addedWirePoints(edits[0])).toEqual([
      { x: 50, y: 50 },
      { x: 100, y: 50 },
    ]);
    expect(controller.tool).toBe("wire");
  });

  // ja: 選択ツールでの右クリックはツールでは使わない (メニューを出せる)
  it("does not take the right click in the select tool", () => {
    const { controller } = setup();
    expect(controller.onRightClick()).toBe(false);
  });

  // ja: 2点目で部品のピンをクリックすると、Enterなしで配線が確定する
  it("finishes the wire as soon as the second click lands on a part's pin", async () => {
    const { controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 100);
    click(controller, 95, 100);
    await flush();
    expect(edits).toHaveLength(1);
    expect(addedWirePoints(edits[0])).toEqual([
      { x: 50, y: 100 },
      { x: 95, y: 100 },
    ]);
  });

  // ja: 描いている途中のBackspaceは、最後に打った点を取り消す
  it("removes the last clicked point on Backspace", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 80);
    await controller.onKeyDown(key("Backspace"));
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(edits).toHaveLength(0);
  });

  // ja: 配線ツールのBackspaceは、選択中の部品があっても削除しない
  it("never deletes a selected part on Backspace while drawing", async () => {
    const { doc, controller } = setup(part("p1", 200, 200));
    const { edits } = spyEdits();
    controller.setTool("wire");
    doc.selection = new Set(["p1"]);
    click(controller, 50, 50);
    await controller.onKeyDown(key("Backspace"));
    await flush();
    expect(edits.flat().filter((c) => c.type === "delete_entities")).toHaveLength(0);
  });

  // ja: ダブルクリックで確定しても、同じ点が二重に入ることはない
  it("adds no duplicate point when the wire is finished with a double click", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 50);
    click(controller, 100, 50);
    controller.onDoubleClick();
    await flush();
    expect(edits).toHaveLength(1);
    expect(addedWirePoints(edits[0])).toEqual([
      { x: 50, y: 50 },
      { x: 100, y: 50 },
    ]);
  });

  // ja: 配線の端がほかの配線の途中に乗ると、配線と接続点が1回の編集で追加される
  it("adds the wire and a junction in one edit when its end lands on another wire", async () => {
    const { controller } = setup(wire("w1", [20, 50], [120, 50]));
    const { single, batch } = spyEdits();
    controller.setTool("wire");
    click(controller, 70, 100);
    click(controller, 70, 50);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(single).not.toHaveBeenCalled();
    expect(batch).toHaveBeenCalledTimes(1);
    expect(batch.mock.calls[0][0]).toMatchObject([
      { type: "add_entity", entity: { kind: "wire" } },
      { type: "add_entity", entity: { kind: "junction", at: { x: 70, y: 50 } } },
    ]);
  });

  // ja: ほかの配線の途中を横切るだけなら、接続点は付かない
  it("adds no junction when the new wire only crosses another wire", async () => {
    const { controller } = setup(wire("w1", [20, 50], [120, 50]));
    const { single, batch } = spyEdits();
    controller.setTool("wire");
    click(controller, 70, 20);
    click(controller, 70, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(batch).not.toHaveBeenCalled();
    expect(single).toHaveBeenCalledTimes(1);
    expect(single.mock.calls[0][0]).toMatchObject({ type: "add_entity", entity: { kind: "wire" } });
  });

  // ja: 新しい配線がほかの配線の端の上を通ると、その端に接続点が付く
  it("adds a junction where the new wire passes over the end of another wire", async () => {
    const { controller } = setup(wire("w1", [20, 50], [70, 50]));
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 70, 20);
    click(controller, 70, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(edits[0]).toMatchObject([
      { type: "add_entity", entity: { kind: "wire" } },
      { type: "add_entity", entity: { kind: "junction", at: { x: 70, y: 50 } } },
    ]);
  });

  // ja: 直交モードを切ると、配線は2点を結ぶ斜めの直線になる
  it("draws a straight two-point wire when ortho is off", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.orthoEnabled = false;
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 80);
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(addedWirePoints(edits[0])).toEqual([
      { x: 50, y: 50 },
      { x: 100, y: 80 },
    ]);
  });
});

describe("moving, rotating and mirroring", () => {
  const attached = () => [part("p1", 100, 100), wire("w1", [105, 100], [150, 100])];

  // ja: 部品をドラッグすると、ピンにつないだ配線の端が追従し、全体が1回の編集になる
  it("keeps the wire on the pin when a part is dragged, as one edit", async () => {
    const { controller } = setup(...attached());
    const { single, batch, edits } = spyEdits();
    await drag(controller, { x: 100, y: 100 }, { x: 100, y: 110 });
    expect(single).not.toHaveBeenCalled();
    expect(batch).toHaveBeenCalledTimes(1);
    expect(edits[0][0]).toEqual({
      type: "move_entities",
      sheet_id: "sheet-1",
      ids: ["p1"],
      dx: 0,
      dy: 10,
    });
    expect(wireEnds(updated(edits[0], "w1"))).toEqual([
      { x: 105, y: 110 },
      { x: 150, y: 100 },
    ]);
  });

  // ja: Altを押しながらドラッグすると、配線は残して部品だけが動く
  it("moves the part alone when Alt is held during the drag", async () => {
    const { controller } = setup(...attached());
    const { edits } = spyEdits();
    await drag(controller, { x: 100, y: 100 }, { x: 100, y: 110 }, { altKey: true });
    expect(edits).toEqual([
      [{ type: "move_entities", sheet_id: "sheet-1", ids: ["p1"], dx: 0, dy: 10 }],
    ]);
  });

  // ja: 配線のない部品のドラッグは、移動のコマンド1つだけになる
  it("sends a single move command for a part with no wires", async () => {
    const { controller } = setup(part("p1", 100, 100));
    const { single, batch } = spyEdits();
    await drag(controller, { x: 100, y: 100 }, { x: 110, y: 105 });
    expect(batch).not.toHaveBeenCalled();
    expect(single.mock.calls).toEqual([
      [{ type: "move_entities", sheet_id: "sheet-1", ids: ["p1"], dx: 10, dy: 5 }],
    ]);
  });

  // ja: Rキーは選択中の部品をその場で90度回転する
  it("rotates the selected part by 90 degrees in place with R", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toHaveLength(1);
    expect(updated(edits[0], "p1")).toMatchObject({
      at: { x: 100, y: 100 },
      rotation: 90,
      mirror: false,
    });
  });

  // ja: Xキーは選択中の部品を左右に反転する
  it("mirrors the selected part left to right with X", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("x"));
    expect(updated(edits[0], "p1")).toMatchObject({
      at: { x: 100, y: 100 },
      rotation: 0,
      mirror: true,
    });
  });

  // ja: Yキーは選択中の部品を上下に反転する
  it("mirrors the selected part upside down with Y", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("y"));
    expect(updated(edits[0], "p1")).toMatchObject({
      at: { x: 100, y: 100 },
      rotation: 180,
      mirror: true,
    });
  });

  // ja: 配線のついた部品を回転すると、配線の端は回転後のピンの位置につながったままになる
  it("keeps the wire end on the rotated pin when a part is rotated", async () => {
    const { doc, controller } = setup(...attached());
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("r"));
    expect(edits).toHaveLength(1);
    expect(wireEnds(updated(edits[0], "w1"))).toEqual([
      { x: 100, y: 105 },
      { x: 150, y: 100 },
    ]);
  });

  // ja: 何も選んでいないときのRキーは使われない
  it("does not handle R when nothing is selected", async () => {
    const { controller } = setup(part("p1", 100, 100));
    expect(await controller.onKeyDown(key("r"))).toBe(false);
  });

  // ja: 部品の配置中にXを押すと、カーソルの仮表示が左右反転する
  it("mirrors the placement preview with X while placing a part", async () => {
    const { controller } = setup();
    controller.setTool("place", "res");
    await controller.onKeyDown(key("x"));
    expect(controller.placeMirror).toBe(true);
    expect(controller.ghostInstance()?.mirror).toBe(true);
  });

  // ja: 反転した状態で配置した部品は、反転して置かれる
  it("places a mirrored part after X was pressed", async () => {
    const { controller } = setup();
    const { edits } = spyEdits();
    controller.setTool("place", "res");
    await controller.onKeyDown(key("x"));
    controller.onPointerMove({ x: 100, y: 100 });
    click(controller, 100, 100);
    await flush();
    expect(edits[0]).toMatchObject([
      { type: "add_entity", entity: { kind: "symbol", mirror: true, at: { x: 100, y: 100 } } },
    ]);
  });

  // ja: 前の部品の追加が終わる前に続けてクリックしても、番号の異なる部品が順に置かれる
  it("places every part with its own reference when clicks arrive before the previous edit finishes", async () => {
    const { doc, controller } = setup();
    const placed: Entity[] = [];
    vi.spyOn(doc, "execute").mockImplementation(async (command: Command) => {
      await new Promise((resolve) => setTimeout(resolve, 0));
      if (command.type !== "add_entity") throw new Error("unexpected command");
      placed.push(command.entity);
      doc.project!.sheets[0].entities[command.entity.id] = command.entity;
      return emptyPatch;
    });
    controller.setTool("place", "res");
    for (const x of [100, 130, 160]) click(controller, x, 100);
    await vi.waitFor(() => expect(placed).toHaveLength(3));
    expect(placed.map((e) => e.kind === "symbol" && [e.reference, e.at.x])).toEqual([
      ["R1", 100],
      ["R2", 130],
      ["R3", 160],
    ]);
  });

  // ja: 前の配線の追加が終わる前に分岐を描いても、分岐の位置に接続点が付く
  it("adds the junction when a branch is drawn before the previous wire is stored", async () => {
    const { doc, controller } = setup();
    const store = async (commands: Command[]) => {
      await new Promise((resolve) => setTimeout(resolve, 0));
      for (const c of commands) {
        if (c.type === "add_entity") doc.project!.sheets[0].entities[c.entity.id] = c.entity;
      }
      return emptyPatch;
    };
    vi.spyOn(doc, "execute").mockImplementation((command: Command) => store([command]));
    vi.spyOn(doc, "executeBatch").mockImplementation(store);
    controller.setTool("wire");
    for (const [from, to] of [[[50, 20], [50, 100]], [[50, 60], [90, 60]]] as const) {
      for (const [x, y] of [from, to]) {
        controller.onPointerMove({ x, y });
        click(controller, x, y);
      }
      void controller.onKeyDown(key("Enter"));
    }
    const entities = () => Object.values(doc.project!.sheets[0].entities);
    await vi.waitFor(() => expect(entities().filter((e) => e.kind === "wire")).toHaveLength(2));
    expect(entities().filter((e) => e.kind === "junction")).toMatchObject([{ at: { x: 50, y: 60 } }]);
  });

  // ja: 部品の追加が断られたら理由を表示し、続きのクリックは受け付ける
  it("reports a refused placement and still handles the next click", async () => {
    const { doc, controller } = setup();
    const execute = vi
      .spyOn(doc, "execute")
      .mockRejectedValueOnce(new Error("invalid command: refused"))
      .mockResolvedValue(emptyPatch);
    const log = vi.spyOn(useUiStore(), "log");
    controller.setTool("place", "res");
    click(controller, 100, 100);
    click(controller, 130, 100);
    await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(2));
    expect(log).toHaveBeenCalledWith(expect.stringContaining("refused"), "error");
  });

  // ja: 矢印キーは選択中のものをグリッド1つ分 (2.5mm) 動かす
  it("moves the selection by one grid step with an arrow key", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("ArrowRight"));
    expect(edits).toEqual([
      [{ type: "move_entities", sheet_id: "sheet-1", ids: ["p1"], dx: 2.5, dy: 0 }],
    ]);
  });

  // ja: 何も選んでいないときの矢印キーは使われない
  it("does not handle arrow keys without a selection", async () => {
    const { controller } = setup(part("p1", 100, 100));
    expect(await controller.onKeyDown(key("ArrowRight"))).toBe(false);
  });
});

describe("moving connected things again and again", () => {
  /** 送られた編集を少し遅れて図面へ反映する、本物に近い相手。 */
  function liveBackend(doc: ReturnType<typeof useDocumentStore>) {
    const edits: Command[][] = [];
    const apply = (commands: Command[]) => {
      const sheet = doc.project!.sheets[0];
      for (const c of commands) {
        if (c.type === "move_entities") {
          for (const id of c.ids) {
            const e = sheet.entities[id] as Entity & { at?: Point; points?: Point[] };
            if (e.at) e.at = { x: e.at.x + c.dx, y: e.at.y + c.dy };
            if (e.points) e.points = e.points.map((p) => ({ x: p.x + c.dx, y: p.y + c.dy }));
          }
        } else if (c.type === "update_entity" || c.type === "add_entity") {
          sheet.entities[c.entity.id] = c.entity;
        } else if (c.type === "delete_entities") {
          for (const id of c.ids) delete sheet.entities[id];
        }
      }
    };
    const later = async (commands: Command[]) => {
      await new Promise((resolve) => setTimeout(resolve, 5));
      edits.push(commands);
      apply(commands);
      return emptyPatch;
    };
    vi.spyOn(ipc, "executeCommand").mockImplementation((command) => later([command]));
    vi.spyOn(ipc, "executeBatch").mockImplementation((commands) => later(commands));
    return edits;
  }
  const pointsOf = (doc: ReturnType<typeof useDocumentStore>, id: string) =>
    (doc.project!.sheets[0].entities[id] as Entity & { points: Point[] }).points;

  // ja: 矢印キーを続けて2回押しても、2回目は1回目が反映された図面から計算されるので、配線の端はピンに付いたままになる
  it("keeps the wire on the pin when an arrow key is pressed twice in quick succession", async () => {
    const { doc, controller } = setup(part("r", 40, 20), wire("w", [0, 20], [35, 20]));
    liveBackend(doc);
    doc.selection = new Set(["r"]);
    await Promise.all([controller.onKeyDown(key("ArrowRight")), controller.onKeyDown(key("ArrowRight"))]);
    expect((doc.project!.sheets[0].entities.r as Entity & { at: Point }).at).toEqual({ x: 45, y: 20 });
    expect(pointsOf(doc, "w")).toEqual([
      { x: 0, y: 20 },
      { x: 40, y: 20 },
    ]);
  });

  // ja: R を続けて2回押すと、部品は2回分 (180度) 回る
  it("turns the part twice when R is pressed twice in quick succession", async () => {
    const { doc, controller } = setup(part("r", 40, 20));
    liveBackend(doc);
    doc.selection = new Set(["r"]);
    await Promise.all([controller.onKeyDown(key("r")), controller.onKeyDown(key("r"))]);
    expect((doc.project!.sheets[0].entities.r as Entity & { rotation: number }).rotation).toBe(180);
  });

  // ja: T字につながった2本の配線と接続点をまとめて動かしても、接続点は増えない
  it("adds no second junction when two joined wires are moved together with their junction", async () => {
    const junction: Entity = { kind: "junction", id: "j", at: { x: 20, y: 20 } };
    const { doc, controller } = setup(wire("h", [0, 20], [40, 20]), wire("v", [20, 20], [20, 40]), junction);
    const edits = liveBackend(doc);
    doc.selection = new Set(["h", "v", "j"]);
    await controller.onKeyDown(key("ArrowRight"));
    await controller.onKeyDown(key("ArrowRight"));
    expect(edits.flat().filter((c) => c.type === "add_entity")).toEqual([]);
    const junctions = Object.values(doc.project!.sheets[0].entities).filter((e) => e.kind === "junction");
    expect(junctions).toHaveLength(1);
  });

  // ja: 配線でつないだ2つの部品を、ピンが重なる位置まで寄せても配線は消えない (長さの無い配線として残り、ピン同士はつながったまま)。離すと元の配線に戻る
  it("keeps the wire between two parts when one is moved until their pins touch, and stretches it again when moved away", async () => {
    const { doc, controller } = setup(part("q", 20, 20), part("p", 40, 20, "R2"), wire("w", [25, 20], [35, 20]));
    const edits = liveBackend(doc);
    doc.selection = new Set(["p"]);
    for (let i = 0; i < 4; i++) await controller.onKeyDown(key("ArrowLeft"));
    expect(edits.flat().some((c) => c.type === "delete_entities")).toBe(false);
    expect(pointsOf(doc, "w").every((p) => p.x === 25 && p.y === 20)).toBe(true);
    await controller.onKeyDown(key("ArrowRight"));
    expect(pointsOf(doc, "w")).toEqual([
      { x: 25, y: 20 },
      { x: 27.5, y: 20 },
    ]);
  });

  // ja: 配線の端のネットラベルまでピンを寄せても、配線は消えない (ラベルのネット名が残る)。続けて動かすとラベルも一緒に動く
  it("keeps the wire between a pin and a net label when the pin reaches the label", async () => {
    const label = { kind: "net_label", id: "n", at: { x: 27.5, y: 20 }, name: "P24", rotation: 0, attrs: {} } as Entity;
    const { doc, controller } = setup(part("q", 20, 20), wire("w", [25, 20], [27.5, 20]), label);
    const edits = liveBackend(doc);
    doc.selection = new Set(["q"]);
    await controller.onKeyDown(key("ArrowRight"));
    await controller.onKeyDown(key("ArrowRight"));
    expect(edits.flat().some((c) => c.type === "delete_entities")).toBe(false);
    expect(pointsOf(doc, "w").every((p) => p.x === 30 && p.y === 20)).toBe(true);
    expect(doc.project!.sheets[0].entities.n).toMatchObject({ at: { x: 30, y: 20 } });
  });
});

describe("what the screen sees after a sheet switch", () => {
  // ja: 配線ツールのままシートを切り替えると選択ツールへ戻り、その変化は画面 (リボンのボタンの強調など) にも伝わる
  it("tells the screen that the tool went back to select when the sheet changes", () => {
    const doc = seedSheets(sheetOf("sheet-1", []), sheetOf("sheet-2", []));
    const controller = controllerAt(doc);
    controller.setTool("wire");
    const seen: string[] = [];
    const stop = watchEffect(() => seen.push(controller.tool), { flush: "sync" });
    doc.activeSheetId = "sheet-2";
    stop();
    expect(seen).toEqual(["wire", "select"]);
  });

  // ja: マウスを動かさずに拡大してからクリックしても、配線の点は拡大後にカーソルが指している位置に置かれる
  it("places a wire point where the cursor points after zooming without moving the mouse", () => {
    const { controller } = setup();
    controller.viewSize = { w: 400, h: 300 };
    controller.setTool("wire");
    controller.onPointerMove({ x: 100, y: 100 });
    controller.onWheel({ x: 0, y: 0 }, { deltaX: 0, deltaY: -100, deltaMode: 0, ctrlKey: false, wheelDeltaY: 120, timeStamp: 1 });
    const expected = controller.vp.snap(controller.vp.toWorld({ x: 100, y: 100 }));
    expect(controller.cursorWorld).toEqual(expected);
  });
});

describe("reference numbering", () => {
  // ja: 配置案の複製シートに部品を置くときは、そのシートにある番号も数える (同じシートで番号が重ならない)
  it("counts the variant sheet itself when placing on it", () => {
    const doc = seedSheets(
      sheetOf("variant", [part("a", 10, 10, "R1"), part("b", 30, 10, "R2")], { variant_of: "main" } as Partial<Sheet>),
      sheetOf("main", [part("c", 10, 10, "R1")]),
    );
    const controller = controllerAt(doc);
    expect(controller.nextReference("R")).toBe("R3");
  });

  // ja: 参照記号はプロジェクトの全シートを通して採番する
  it("numbers a new part after the parts on every sheet of the project", () => {
    const doc = seedSheets(sheetOf("sheet-1", [part("p1", 100, 100)]), sheetOf("sheet-2", []));
    const controller = controllerAt(doc);
    doc.activeSheetId = "sheet-2";
    expect(controller.nextReference("R")).toBe("R2");
  });

  // ja: 比較用の配置案シートの部品は採番に数えない
  it("ignores parts on a layout variant sheet when numbering", () => {
    const doc = seedSheets(
      sheetOf("sheet-1", [part("p1", 100, 100)]),
      sheetOf("sheet-2", [part("p2", 100, 100, "R9")], { variant_of: "sheet-1" }),
    );
    expect(controllerAt(doc).nextReference("R")).toBe("R2");
  });
});

describe("tools, selection and keys", () => {
  // ja: ツールを切り替えると選択が外れる
  it("clears the selection when the tool changes", () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    doc.selection = new Set(["p1"]);
    controller.setTool("wire");
    expect(doc.selection.size).toBe(0);
  });

  // ja: 選択ツールでEscを押すと選択が外れる
  it("clears the selection on Esc in the select tool", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("Escape"));
    expect(doc.selection.size).toBe(0);
  });

  // ja: 選択ツールでDeleteを押すと選択中のものが削除される
  it("deletes the selection with Delete in the select tool", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("Delete"));
    expect(edits).toEqual([[{ type: "delete_entities", sheet_id: "sheet-1", ids: ["p1"] }]]);
  });

  // ja: 配線ツールの使用中はDeleteを押しても何も削除されない
  it("deletes nothing with Delete while the wire tool is active", async () => {
    const { doc, controller } = setup(part("p1", 100, 100));
    const { edits } = spyEdits();
    controller.setTool("wire");
    doc.selection = new Set(["p1"]);
    expect(await controller.onKeyDown(key("Delete"))).toBe(false);
    expect(edits).toHaveLength(0);
  });

  // ja: Cmd+Aで、シート上のすべてが選択される
  it("selects everything on the sheet with Cmd+A", async () => {
    const { doc, controller } = setup(part("p1", 100, 100), wire("w1", [20, 50], [70, 50]));
    await controller.onKeyDown(key("a", { metaKey: true }));
    expect([...doc.selection].sort()).toEqual(["p1", "w1"]);
  });

  // ja: Ctrl+Aで、シート上のすべてが選択される
  it("selects everything on the sheet with Ctrl+A", async () => {
    const { doc, controller } = setup(part("p1", 100, 100), wire("w1", [20, 50], [70, 50]));
    await controller.onKeyDown(key("a", { ctrlKey: true }));
    expect([...doc.selection].sort()).toEqual(["p1", "w1"]);
  });

  // ja: CmdやCtrlとWの組み合わせは使わず、配線ツールにも切り替わらない
  it("leaves Cmd+W and Ctrl+W alone and does not start the wire tool", async () => {
    const { controller } = setup();
    expect(await controller.onKeyDown(key("w", { metaKey: true }))).toBe(false);
    expect(await controller.onKeyDown(key("w", { ctrlKey: true }))).toBe(false);
    expect(controller.tool).toBe("select");
  });

  // ja: Wキーだけを押すと配線ツールになる
  it("starts the wire tool with a plain W", async () => {
    const { controller } = setup();
    await controller.onKeyDown(key("w"));
    expect(controller.tool).toBe("wire");
  });

  // ja: Ctrl+Yでやり直しができる
  it("redoes with Ctrl+Y", async () => {
    const { controller } = setup();
    const redo = vi.spyOn(ipc, "redo").mockResolvedValue(null);
    vi.spyOn(ipc, "historyState").mockResolvedValue({
      revision: 1,
      can_undo: true,
      can_redo: false,
    });
    await controller.onKeyDown(key("y", { ctrlKey: true }));
    expect(redo).toHaveBeenCalledTimes(1);
  });

  // ja: 使うキーには、ブラウザ既定の動作を止められるように動作がすぐ返る
  it("answers at once with an action for a key it uses", () => {
    const { controller } = setup();
    expect(controller.keyAction(key("Backspace"))).toBeTypeOf("function");
  });

  // ja: 使わないキーには何も返さない
  it("answers with nothing for a key it does not use", () => {
    const { controller } = setup();
    expect(controller.keyAction(key("q"))).toBeNull();
  });

  const boxSheet = () => [wire("inside", [40, 60], [80, 60]), wire("partly", [50, 50], [150, 50])];

  // ja: 左から右へ囲むと、枠に全部入ったものだけが選択される
  it("selects only what is completely inside a box dragged left to right", async () => {
    const { doc, controller } = setup(...boxSheet());
    await drag(controller, { x: 30, y: 30 }, { x: 100, y: 80 });
    expect([...doc.selection]).toEqual(["inside"]);
  });

  // ja: 右から左へ囲むと、枠に触れただけのものも選択される
  it("also selects what a box dragged right to left merely touches", async () => {
    const { doc, controller } = setup(...boxSheet());
    await drag(controller, { x: 100, y: 80 }, { x: 30, y: 30 });
    expect([...doc.selection].sort()).toEqual(["inside", "partly"]);
  });

  // ja: 拡大表示では、画面上で10px離れた配線はつかめない
  it("does not pick a wire 10 screen pixels away when zoomed in", () => {
    const { controller } = setup(wire("w1", [50, 50], [150, 50]));
    controller.vp.scale = 10;
    expect(controller.hitTest({ x: 100, y: 51 })).toBeNull();
  });

  // ja: 画面上で3pxしか離れていない配線はつかめる
  it("picks a wire that is 3 screen pixels away", () => {
    const { controller } = setup(wire("w1", [50, 50], [150, 50]));
    expect(controller.hitTest({ x: 100, y: 53 })).toBe("w1");
  });
});

describe("sheets and view", () => {
  function twoSheets() {
    const doc = seedSheets(
      sheetOf("sheet-1", [part("p1", 100, 100)]),
      sheetOf("sheet-2", []),
    );
    const controller = controllerAt(doc);
    return { doc, controller };
  }

  // ja: 配線を描いている途中でシートを切り替えると、描きかけは捨てられて選択ツールに戻る
  it("discards a half-drawn wire and returns to select when the sheet is switched", async () => {
    const { doc, controller } = twoSheets();
    const { edits } = spyEdits();
    controller.setTool("wire");
    click(controller, 50, 50);
    click(controller, 100, 80);
    doc.activeSheetId = "sheet-2";
    await controller.onKeyDown(key("Enter"));
    await flush();
    expect(edits).toHaveLength(0);
    expect(controller.tool).toBe("select");
  });

  // ja: シートを切り替えると選択が外れる
  it("clears the selection when the sheet is switched", () => {
    const { doc } = twoSheets();
    doc.selection = new Set(["p1"]);
    doc.activeSheetId = "sheet-2";
    expect(doc.selection.size).toBe(0);
  });

  // ja: 表示の拡大率と位置はシートごとに覚えている
  it("restores each sheet's zoom and position when you come back to it", () => {
    const { doc, controller } = twoSheets();
    controller.viewSize = { w: 800, h: 600 };
    controller.fitSheet();
    controller.vp.zoomAt({ x: 0, y: 0 }, 2);
    const before = controller.vp.getView();
    doc.activeSheetId = "sheet-2";
    doc.activeSheetId = "sheet-1";
    expect(controller.vp.getView()).toEqual(before);
  });

  // ja: 初めて開くシートは、用紙全体がキャンバスに収まるように表示される
  it("fits the paper to the canvas when a sheet is opened for the first time", () => {
    const { doc, controller } = twoSheets();
    controller.viewSize = { w: 800, h: 600 };
    doc.activeSheetId = "sheet-2";
    expect(controller.vp.scale).toBeCloseTo(Math.min((800 - 80) / 420, (600 - 80) / 297));
  });

  // ja: ジャンプ先の表示では、対象がすべて選択されて画面内に収まる
  it("selects the targets and brings all of them into view", () => {
    const { doc, controller } = setup(part("p1", -200, -100), part("p2", 1000, 800, "R2"));
    controller.viewSize = { w: 800, h: 600 };
    controller.reveal(["p1", "p2"]);
    expect([...doc.selection].sort()).toEqual(["p1", "p2"]);
    for (const at of [
      { x: -200, y: -100 },
      { x: 1000, y: 800 },
    ]) {
      const s = controller.vp.toScreen(at);
      expect(s.x).toBeGreaterThanOrEqual(0);
      expect(s.x).toBeLessThanOrEqual(800);
      expect(s.y).toBeGreaterThanOrEqual(0);
      expect(s.y).toBeLessThanOrEqual(600);
    }
  });

  // ja: Fキーで用紙全体を表示する
  it("fits the whole sheet with F", async () => {
    const { controller } = setup();
    controller.viewSize = { w: 800, h: 600 };
    await controller.onKeyDown(key("f"));
    expect(controller.vp.scale).toBeCloseTo(Math.min((800 - 80) / 420, (600 - 80) / 297));
  });

  // ja: Shift+Fで、選択中のものが画面の中央に表示される
  it("centres the selection with Shift+F", async () => {
    const { doc, controller } = setup(part("p1", 300, 200), part("p2", 20, 20, "R2"));
    controller.viewSize = { w: 800, h: 600 };
    doc.selection = new Set(["p1"]);
    await controller.onKeyDown(key("F", { shiftKey: true }));
    const s = controller.vp.toScreen({ x: 300, y: 200 });
    expect(s.x).toBeCloseTo(400);
    expect(s.y).toBeCloseTo(300);
  });

  const wheel = { deltaMode: 0, ctrlKey: false, timeStamp: 0 };

  // ja: マウスのホイールを1段回すと1.15倍に拡大する
  it("zooms in by 1.15 with one notch of the mouse wheel", () => {
    const { controller } = setup();
    controller.onWheel(
      { x: 400, y: 300 },
      { ...wheel, deltaX: 0, deltaY: -100, wheelDeltaY: 120 },
    );
    expect(controller.vp.scale).toBeCloseTo(1.15);
  });

  // ja: トラックパッドのスクロールは表示位置を動かし、拡大率は変えない
  it("pans without zooming on a trackpad scroll", () => {
    const { controller } = setup();
    controller.onWheel({ x: 400, y: 300 }, { ...wheel, deltaX: 3, deltaY: 7, wheelDeltaY: -21 });
    expect(controller.vp.getView()).toEqual({ scale: 1, originX: -3, originY: -7 });
  });

  // ja: トラックパッドのピンチ操作で拡大する
  it("zooms with a pinch gesture", () => {
    const { controller } = setup();
    controller.onWheel({ x: 400, y: 300 }, { ...wheel, ctrlKey: true, deltaX: 0, deltaY: -10 });
    expect(controller.vp.scale).toBeGreaterThan(1);
  });
});
