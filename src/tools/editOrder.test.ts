// 編集を操作した順に1つずつ流す列: 前の編集が図面に反映される前に次の操作をしても、動かすもの、シート、配線の形が狂わない。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Patch, type Project, type Sheet, type SymbolDef } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { transformEntity } from "./connectedTransform";
import { EditorController } from "./controller";

const resistor: SymbolDef = {
  id: "res", name: "Resistor", name_ja: "抵抗", category: "passive", ref_prefix: "R", primitives: [],
  pins: [
    { number: "1", name: "1", at: { x: -5, y: 0 }, dir: "left" },
    { number: "2", name: "2", at: { x: 5, y: 0 }, dir: "right" },
  ],
};
const part = (id: string, x: number, y: number): Entity => ({
  kind: "symbol", id, symbol_id: "res", at: { x, y }, rotation: 0, mirror: false, reference: id, value: "", attrs: {},
});
const wire = (id: string, ...points: [number, number][]): Entity => ({
  kind: "wire", id, points: points.map(([x, y]) => ({ x, y })), color: "red", sq: 0.75, length_m: null, part_no: null, net: null,
});
const sheetOf = (id: string, entities: Entity[]): Sheet => ({
  id, name: id, kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
  title_block: {}, revisions: [], entities: Object.fromEntries(entities.map((e) => [e.id, e])),
});

describe("edits made before the previous one has arrived", () => {
  let sent: Command[][];
  /** 送った編集を、図面に反映されるまで止めておく。呼ぶと1つ反映する。 */
  let waiting: (() => void)[];
  let undone: number;

  /** 中核の代わり: コマンドを、呼ばれるまで待ってから図面に反映する。 */
  function setup(...sheets: Sheet[]) {
    const doc = useDocumentStore();
    doc.symbols = [resistor];
    doc.project = { format_version: 1, name: "p", title_block: {}, sheets } as unknown as Project;
    doc.activeSheetId = sheets[0].id;
    let revision = doc.revision;
    const reply = (commands: Command[]) =>
      new Promise<Patch>((done) => {
        sent.push(commands);
        waiting.push(() => {
          for (const c of commands) {
            const sheet = "sheet_id" in c ? doc.project!.sheets.find((s) => s.id === c.sheet_id) : undefined;
            if (!sheet) continue;
            if (c.type === "move_entities") {
              for (const id of c.ids) sheet.entities[id] = transformEntity(sheet.entities[id], { kind: "translate", dx: c.dx, dy: c.dy })!;
            } else if (c.type === "delete_entities") for (const id of c.ids) delete sheet.entities[id];
            else if (c.type === "add_entity" || c.type === "update_entity") sheet.entities[c.entity.id] = c.entity;
          }
          done({ revision: ++revision, ops: [] });
        });
      });
    vi.spyOn(ipc, "executeCommand").mockImplementation((c) => reply([c]));
    vi.spyOn(ipc, "executeBatch").mockImplementation((cs) => reply(cs));
    vi.spyOn(ipc, "undo").mockImplementation(async () => (undone++, null));
    const controller = new EditorController(doc);
    controller.viewSize = { w: 800, h: 600 };
    return { doc, controller };
  }

  const settle = () => new Promise((done) => setTimeout(done));
  /** 止めてある編集を、無くなるまで1つずつ反映する。 */
  async function finish() {
    for (await settle(); waiting.length; await settle()) waiting.shift()!();
  }
  const at = (sheet: Sheet, id: string) => (sheet.entities[id] as { at: { x: number; y: number } }).at;
  const drag = (c: EditorController, x: number, y: number) => c.onPointerMove(c.vp.toScreen({ x, y }), {} as PointerEvent);
  const press = (c: EditorController, x: number, y: number) =>
    c.onPointerDown(c.vp.toScreen({ x, y }), { button: 0 } as PointerEvent);
  const plan = (c: EditorController) => (c as unknown as { movePlan: { changedWires: { points: { x: number; y: number }[] }[] } | null }).movePlan;

  beforeEach(() => {
    setActivePinia(createPinia());
    [sent, waiting, undone] = [[], [], 0];
  });

  // ja: 前の編集を待つ間に選択を変えても、キーを押した時点で選んでいた部品が動く
  it("moves the part that was selected when the key was pressed", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50), part("R2", 50, 100)]));
    doc.selection = new Set(["R1"]);
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    doc.selection = new Set(["R2"]);
    await finish();
    expect(at(doc.project!.sheets[0], "R1")).toEqual({ x: 55, y: 50 });
    expect(at(doc.project!.sheets[0], "R2")).toEqual({ x: 50, y: 100 });
  });

  // ja: 前の編集を待つ間に別のシートを開いても、操作したシートの部品が動き、開いたシートは変わらない
  it("edits the sheet on which the key was pressed after a sheet switch", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50)]), sheetOf("s2", [part("R1", 50, 50)]));
    doc.selection = new Set(["R1"]);
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    doc.activeSheetId = "s2";
    await finish();
    expect(at(doc.project!.sheets[0], "R1")).toEqual({ x: 55, y: 50 });
    expect(at(doc.project!.sheets[1], "R1")).toEqual({ x: 50, y: 50 });
  });

  // ja: 部品を離した後、その編集を待つ間に始めた次のドラッグは、取り消されずに続く
  it("keeps a drag that starts while the previous drop is still being saved", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50), part("R2", 50, 100)]));
    press(controller, 50, 50);
    drag(controller, 60, 50);
    void controller.onPointerUp();
    await settle();
    press(controller, 50, 100);
    drag(controller, 55, 100);
    await finish();
    drag(controller, 70, 100);
    void controller.onPointerUp();
    await finish();
    expect(at(doc.project!.sheets[0], "R1")).toEqual({ x: 60, y: 50 });
    expect(at(doc.project!.sheets[0], "R2")).toEqual({ x: 70, y: 100 });
  });

  // ja: ドラッグ中に図面が変わると、マウスを動かさなくても、配線の追従する形は新しい図面で計算し直される
  it("recalculates the preview when the sheet changes during the drag", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50), wire("w1", [55, 50], [90, 50])]));
    press(controller, 50, 50);
    drag(controller, 50, 60);
    expect(plan(controller)!.changedWires[0].points.slice(-1)[0]).toEqual({ x: 90, y: 50 });
    void doc.execute({ type: "update_entity", sheet_id: "s1", entity: wire("w1", [55, 50], [120, 50]) });
    await finish();
    expect(plan(controller)!.changedWires[0].points.slice(-1)[0]).toEqual({ x: 120, y: 50 });
  });

  // ja: 元に戻す操作は、先に行った編集がすべて図面に反映されてから実行される
  it("undoes only after the edits before it have arrived", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50)]));
    doc.selection = new Set(["R1"]);
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    void doc.undo();
    await settle();
    waiting.shift()!();
    await settle();
    expect([sent.length, undone]).toEqual([2, 0]);
    await finish();
    expect(undone).toBe(1);
  });

  // ja: 移動を待つ間に部品を削除すると、移動の後に削除される。配線の形の更新が、削除した後の図面に届くことはない
  it("deletes after a move that is still being saved", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50), wire("w1", [55, 50], [90, 50])]));
    doc.selection = new Set(["R1"]);
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    void controller.keyAction({ key: "ArrowDown" } as KeyboardEvent)?.();
    void controller.deleteSelection();
    await finish();
    expect(sent.map((cs) => cs.some((c) => c.type === "delete_entities"))).toEqual([false, false, true]);
    expect(Object.keys(doc.project!.sheets[0].entities)).toEqual(["w1"]);
    expect(doc.selection.size).toBe(0);
  });

  // ja: 前の編集が失敗しても、次の編集は実行される
  it("runs the next edit when the previous one fails", async () => {
    const { doc, controller } = setup(sheetOf("s1", [part("R1", 50, 50)]));
    doc.selection = new Set(["R1"]);
    const failed = doc.inOrder(() => Promise.reject(new Error("failed")));
    void controller.keyAction({ key: "ArrowRight" } as KeyboardEvent)?.();
    await expect(failed).rejects.toThrow("failed");
    await finish();
    expect(at(doc.project!.sheets[0], "R1")).toEqual({ x: 52.5, y: 50 });
  });
});
