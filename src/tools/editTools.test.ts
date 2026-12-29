// 画面01と02の編集と表示の操作: 回転と反転の可否と実行、向きをそろえる、倍率、窓ズーム、作図中の配線の操作、パネルの表示。
import { createPinia, setActivePinia } from "pinia";
import { reactive } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Patch, type Project, type Sheet, type SymbolDef } from "../ipc";
import { useDeviceReferenceStore } from "../stores/deviceReference";
import { useDocumentStore } from "../stores/document";
import { useTextEntryStore } from "../stores/textEntry";
import { loadPropertiesOpen, savePropertiesOpen, useUiStore } from "../stores/ui";
import { EditorController } from "./controller";
import type { TransformPlan } from "./connectedTransform";
import { canTransform, scaleOfPercent, zoomPercentOf } from "./editActions";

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

const part = (id: string, x: number, y: number, rotation = 0): Entity => ({
  kind: "symbol", id, symbol_id: "res", at: { x, y }, rotation, mirror: false, reference: id, value: "", attrs: {},
});
const wire = (id: string, ...points: [number, number][]): Entity => ({
  kind: "wire", id, points: points.map(([x, y]) => ({ x, y })), color: "red", sq: 0.75, length_m: null, part_no: null, net: null,
});
const text: Entity = { kind: "text", id: "t1", at: { x: 20, y: 20 }, text: "NOTE", height: 3.5, rotation: 0 };
const rail: Entity = { kind: "din_rail", id: "rail", x1: 10, x2: 100, y: 50 };
const footprint: Entity = {
  kind: "footprint", id: "fp", reference: "K1", part_no: "", at: { x: 10, y: 10 }, w: 20, h: 40, rotation: 0, item_no: null,
} as Entity;

function sheetOf(entities: Entity[], extra: Partial<Sheet> = {}): Sheet {
  return {
    id: "s1", name: "s1", kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: Object.fromEntries(entities.map((e) => [e.id, e])), ...extra,
  };
}

function setup(entities: Entity[], extra: Partial<Sheet> = {}) {
  const doc = useDocumentStore();
  doc.symbols = [resistor];
  doc.project = { format_version: 1, name: "p", title_block: {}, sheets: [sheetOf(entities, extra)] } as unknown as Project;
  doc.activeSheetId = "s1";
  const controller = reactive(new EditorController(doc)) as EditorController;
  controller.viewSize = { w: 800, h: 600 };
  return { doc, controller };
}

describe("edit and view tools of screens 01 and 02", () => {
  let sent: Command[][] = [];
  beforeEach(() => {
    setActivePinia(createPinia());
    sent = [];
    vi.spyOn(ipc, "executeCommand").mockImplementation(async (c) => (sent.push([c]), emptyPatch));
    vi.spyOn(ipc, "executeBatch").mockImplementation(async (cs) => (sent.push(cs), emptyPatch));
  });

  // ja: 回転と反転は、何も選んでいないときと、変換を受け付けない要素だけを選んでいるときは、できない
  it("offers no transform without a selection or with only unsuitable items", () => {
    const sheet = sheetOf([part("R1", 0, 0), rail]);
    expect(canTransform("select", sheet, new Set(), "rotate")).toBe(false);
    expect(canTransform("select", sheet, new Set(["rail"]), "rotate")).toBe(false);
    expect(canTransform("select", sheet, new Set(["rail"]), "mirror_x")).toBe(true);
    expect(canTransform("select", sheet, new Set(["rail", "R1"]), "rotate")).toBe(true);
    expect(canTransform("select", sheet, new Set(["gone"]), "rotate")).toBe(false);
    expect(canTransform("select", null, new Set(["R1"]), "rotate")).toBe(false);
  });

  // ja: 文字を1つだけ選んだときは、回転しても見た目が変わらないので、回転と反転はできない。ほかの要素と一緒ならできる
  it("offers no transform for a single text", () => {
    const sheet = sheetOf([part("R1", 0, 0), text]);
    expect(canTransform("select", sheet, new Set(["t1"]), "rotate")).toBe(false);
    expect(canTransform("select", sheet, new Set(["t1", "R1"]), "rotate")).toBe(true);
  });

  // ja: 部品、ネットラベル、文字を一緒に選んで向きを指定すると、どれも位置を変えずにその向きになり、1回の編集になる
  it("sets one rotation on parts, net labels and texts together", async () => {
    const label = { kind: "net_label", id: "n1", at: { x: 80, y: 80 }, name: "P24", rotation: 0, attrs: {} } as Entity;
    const { controller } = setup([part("R1", 50, 50), label, text]);
    await controller.setRotation(["R1", "n1", "t1"], 270);
    expect(sent).toHaveLength(1);
    const entities = sent[0].flatMap((c) => (c.type === "update_entity" ? [c.entity] : []));
    expect(entities.map((e) => [e.id, "rotation" in e && e.rotation, "at" in e && e.at])).toEqual([
      ["R1", 270, { x: 50, y: 50 }], ["n1", 270, { x: 80, y: 80 }], ["t1", 270, { x: 20, y: 20 }],
    ]);
  });

  // ja: 部品の配置中は回転と反転ができ、盤の部品の配置中は回転だけができ、配線の作図中はできない
  it("offers transforms while placing and none while drawing a wire", () => {
    expect(canTransform("place", null, new Set(), "mirror_y")).toBe(true);
    expect(canTransform("macro", null, new Set(), "rotate")).toBe(true);
    expect(canTransform("footprint", null, new Set(), "rotate")).toBe(true);
    expect(canTransform("footprint", null, new Set(), "mirror_x")).toBe(false);
    expect(canTransform("wire", sheetOf([part("R1", 0, 0)]), new Set(["R1"]), "rotate")).toBe(false);
  });

  // ja: 回転や反転で接続が変わる場合は、図面を変えずに、警告を表示する
  it("refuses a mirror that would join two nets and leaves the drawing unchanged", async () => {
    const { doc, controller } = setup([wire("w1", [200, 100], [260, 100]), wire("w2", [230, 120], [230, 140]), wire("w3", [300, 80], [300, 90])]);
    const log = vi.spyOn(useUiStore(), "log");
    doc.selection = new Set(["w2", "w3"]);
    await controller.transformAction("mirror_y")?.();
    expect(sent).toHaveLength(0);
    expect(log).toHaveBeenCalledWith(expect.any(String), "warning");
  });

  // ja: 枝分かれしていた配線を回転して離すだけなら、警告を出さずに実行する
  it("turns a branch away from the wire it left without a refusal", async () => {
    const { doc, controller } = setup([wire("w1", [200, 100], [260, 100]), wire("w2", [230, 100], [230, 120]), { kind: "junction", id: "j", at: { x: 230, y: 100 } }]);
    doc.selection = new Set(["w2"]);
    await controller.transformAction("rotate")?.();
    expect(sent).toHaveLength(1);
  });

  // ja: 部品の2つのピンが入れ替わるだけのときも、一緒に選んだ配線がほかの接続につながる反転は断る
  it("refuses a mirror that joins a wire even when a selected part only swaps its own pins", async () => {
    const { doc, controller } = setup([
      part("R1", 50, 50), wire("a", [55, 50], [80, 50]), wire("b", [45, 50], [20, 50]),
      wire("c", [30, 70], [35, 70]), wire("d", [70, 80], [70, 90]), wire("e", [65, 65], [65, 75]),
    ]);
    // 範囲の中心は x=50。c の右の端は (65, 70) に移り、縦の配線 e の途中に載る
    doc.selection = new Set(["R1", "c", "d"]);
    await controller.transformAction("mirror_x")?.();
    expect(sent).toHaveLength(0);
  });

  // ja: 端子台のジャンパか1本線のケーブルの芯で、すでにつながっている配線どうしが重なる反転は断らない
  it.each(["jumper", "tie", "core"])("allows a mirror that puts together wires already joined by a %s", async (by) => {
    const block = {
      ...part("TB", 100, 200), symbol_id: "terminal_block_2p", device: "dev",
      attrs: by === "jumper" ? { jumpers: "1-2" } : by === "tie" ? { strip_ties: "1=dev:1;2=dev:1" } : {},
    } as Entity;
    const run = {
      kind: "cable", id: "W1", reference: "W1", points: [], run: [{ x: 0, y: 0 }, { x: 5, y: 0 }],
      cores: [{ core: "1", color: "", wire: null, end_a: { kind: "pin", part: "TB", pin: "1" }, end_b: { kind: "wire", wire: "w2" } }],
    } as unknown as Entity;
    const { doc, controller } = setup([
      block, wire("w1", [95, 200], [40, 200]), wire("w2", [105, 200], [160, 200]),
      wire("branch", [160, 200], [160, 230]), wire("loose", [40, 200], [40, 260]), ...(by === "core" ? [run] : []),
    ]);
    doc.symbols = [resistor, { ...resistor, id: "terminal_block_2p" }];
    // 選んだ2本の中心は x=100 なので、w1 と w2 の端につながる相手が入れ替わる
    doc.selection = new Set(["loose", "branch"]);
    await controller.transformAction("mirror_x")?.();
    expect(sent).toHaveLength(1);
  });

  // ja: 回転ボタンとRキーは同じ操作で、選んだ部品を90度回し、つながった配線を追従させる1回の編集を送る
  it("rotates the selection with its wires as one edit", async () => {
    const { doc, controller } = setup([part("R1", 50, 50), wire("w1", [55, 50], [70, 50])]);
    doc.selection = new Set(["R1"]);
    await controller.transformAction("rotate")!();
    expect(sent).toHaveLength(1);
    const entities = sent[0].flatMap((c) => (c.type === "update_entity" ? [c.entity] : []));
    expect(entities.find((e) => e.id === "R1")).toMatchObject({ rotation: 90 });
    const moved = entities.find((e) => e.id === "w1") as Extract<Entity, { kind: "wire" }>;
    expect(moved.points[0]).toEqual({ x: 50, y: 55 });
  });

  // ja: 向きをそろえると、部品はそれぞれの位置で指定の向きになり、配線も追従して、全部が1回の編集になる
  it("sets one rotation on several parts in one edit", async () => {
    const { controller } = setup([part("R1", 50, 50), part("R2", 100, 50, 270), wire("w1", [55, 50], [70, 50])]);
    await controller.setRotation(["R1", "R2"], 180);
    expect(sent).toHaveLength(1);
    const entities = sent[0].flatMap((c) => (c.type === "update_entity" ? [c.entity] : []));
    expect(entities.find((e) => e.id === "R1")).toMatchObject({ rotation: 180, at: { x: 50, y: 50 } });
    expect(entities.find((e) => e.id === "R2")).toMatchObject({ rotation: 180, at: { x: 100, y: 50 } });
    const moved = entities.find((e) => e.id === "w1") as Extract<Entity, { kind: "wire" }>;
    expect(moved.points[0]).toEqual({ x: 45, y: 50 });
  });

  // ja: 180度回す途中の向きでピンが重なる位置に別の部品の配線があっても、その配線はつながらず、動かない
  it("never touches the wires a pin would only pass on its way to the new rotation", async () => {
    const { controller } = setup([part("R1", 50, 50), part("R2", 55, 55), wire("w2", [50, 55], [30, 55])]);
    await controller.setRotation(["R1"], 180);
    const ids = sent[0].map((c) => (c.type === "update_entity" ? c.entity.id : c.type));
    expect(ids).toEqual(["R1"]);
  });

  // ja: 近くに並ぶ部品の向きを同時にそろえても、それぞれの配線は自分の部品のピンにだけつながる
  it("keeps the wires of neighbouring parts apart when both are turned", async () => {
    const { controller } = setup([
      part("R1", 50, 50), part("R2", 55, 55), wire("w1", [55, 50], [90, 50]), wire("w2", [50, 55], [20, 55]),
    ]);
    await controller.setRotation(["R1", "R2"], 90);
    expect(sent).toHaveLength(1);
    const points = (id: string) => {
      const c = sent[0].find((x) => x.type === "update_entity" && x.entity.id === id);
      return ((c as Extract<Command, { type: "update_entity" }>).entity as Extract<Entity, { kind: "wire" }>).points;
    };
    expect(points("w1")[0]).toEqual({ x: 50, y: 55 });
    expect(points("w2")[0]).toEqual({ x: 55, y: 50 });
    expect(sent[0].map((c) => c.type)).toEqual(["update_entity", "update_entity", "update_entity", "update_entity"]);
  });

  // ja: 2つの部品を結ぶ配線は、両方の部品の向きを変えると、両端がそれぞれの部品のピンに追従する
  it("follows both ends of a wire between two turned parts", async () => {
    const { controller } = setup([part("R1", 50, 50), part("R2", 100, 50), wire("w1", [55, 50], [95, 50])]);
    await controller.setRotation(["R1", "R2"], 90);
    const c = sent[0].find((x) => x.type === "update_entity" && x.entity.id === "w1") as Extract<Command, { type: "update_entity" }>;
    const { points } = c.entity as Extract<Entity, { kind: "wire" }>;
    expect(points[0]).toEqual({ x: 50, y: 55 });
    expect(points[points.length - 1]).toEqual({ x: 100, y: 45 });
  });

  // ja: 部品をドラッグしている間に見える配線の形は、離したあとの形と同じ。全部で1回の編集になる
  it("shows the same wire shapes while dragging as after the drop", async () => {
    const { doc, controller } = setup([
      part("R1", 50, 50),
      wire("w1", [55, 50], [90, 50]),
      wire("w2", [45, 30], [45, 60]),
    ]);
    doc.selection = new Set(["R1"]);
    const press = { button: 0, shiftKey: false, altKey: false, metaKey: false, ctrlKey: false } as PointerEvent;
    const at = (x: number, y: number) => controller.vp.toScreen({ x, y });
    controller.onPointerDown(at(50, 50), press);
    controller.onPointerMove(at(50, 70), press);
    const shown = (controller as unknown as { movePlan: TransformPlan }).movePlan;
    const preview = [...shown.changedWires, ...shown.links].map((w) => w.points);
    await controller.onPointerUp();
    expect(preview).toHaveLength(2);
    expect(sent).toHaveLength(1);
    const wires = sent[0].flatMap((c) =>
      (c.type === "update_entity" || c.type === "add_entity") && c.entity.kind === "wire" ? [c.entity] : [],
    );
    expect(wires.map((w) => w.points)).toEqual(preview);
    // 足した配線は新しいidを持ち、元の配線との分岐に接続点が付く
    expect(new Set([...wires.map((w) => w.id), "w1", "w2"]).size).toBe(3);
    expect(sent[0].some((c) => c.type === "add_entity" && c.entity.kind === "junction")).toBe(true);
  });

  // ja: すでに指定の向きの部品だけのときと、対象が無いときは、何も送らない
  it("sends nothing when the rotation does not change", async () => {
    const { controller } = setup([part("R1", 50, 50, 90)]);
    await controller.setRotation(["R1"], 90);
    await controller.setRotation(["gone"], 90);
    await controller.setRotation([], 90);
    expect(sent).toHaveLength(0);
  });

  // ja: 盤の部品の向きは、中心を保ったまま90度になる
  it("turns a footprint about its centre", async () => {
    const { controller } = setup([footprint], { kind: "panel" });
    await controller.setRotation(["fp"], 90);
    const [command] = sent[0];
    expect(command).toMatchObject({ type: "update_entity", entity: { rotation: 90, at: { x: 0, y: 20 } } });
  });

  // ja: 倍率100%は1mmあたり4pxで、盤レイアウトでは尺度の分母を掛けた割合になる
  it("converts between the zoom percentage and the view scale", () => {
    expect(zoomPercentOf(4, 1)).toBe(100);
    expect(zoomPercentOf(0.8, 5)).toBe(100);
    expect(scaleOfPercent(200, 1)).toBe(8);
    expect(scaleOfPercent(100, 5)).toBe(0.8);
  });

  // ja: 倍率を指定すると画面の中央の位置を保ち、上限と下限を超える指定は上限と下限になる
  it("sets the zoom around the centre within the limits", () => {
    const { controller } = setup([]);
    const centre = controller.vp.toWorld({ x: 400, y: 300 });
    controller.setZoomPercent(200);
    expect(controller.vp.scale).toBe(8);
    expect(controller.vp.toWorld({ x: 400, y: 300 })).toEqual(centre);
    controller.setZoomPercent(1_000_000);
    expect(controller.vp.scale).toBe(200);
    controller.setZoomPercent(0.0001);
    expect(controller.vp.scale).toBe(controller.vp.minScale);
  });

  // ja: 窓ズームでドラッグした範囲が画面いっぱいになり、作図ツールは変わらず、窓ズームは終わる
  it("zooms to the dragged window and keeps the tool", async () => {
    const { controller } = setup([]);
    controller.setTool("wire");
    controller.toggleZoomWindow();
    const from = controller.vp.toScreen({ x: 100, y: 100 });
    const to = controller.vp.toScreen({ x: 140, y: 130 });
    controller.onPointerDown(from, { button: 0 } as PointerEvent);
    controller.onPointerMove(to);
    await controller.onPointerUp();
    expect(controller.zoomWindow).toBe(false);
    expect(controller.tool).toBe("wire");
    expect(controller.vp.scale).toBe(20);
    expect(controller.vp.toWorld({ x: 400, y: 300 })).toEqual({ x: 120, y: 115 });
    expect(sent).toHaveLength(0);
  });

  // ja: 窓ズームでクリックしただけのときは表示を変えず、Escキーで取り消せる
  it("ignores a click in window zoom and cancels it with Escape", async () => {
    const { controller } = setup([]);
    controller.toggleZoomWindow();
    controller.onPointerDown({ x: 10, y: 10 }, { button: 0 } as PointerEvent);
    await controller.onPointerUp();
    expect(controller.zoomWindow).toBe(true);
    expect(controller.vp.scale).toBe(4);
    await controller.onKeyDown({ key: "Escape", code: "Escape" } as KeyboardEvent);
    expect(controller.zoomWindow).toBe(false);
  });

  // ja: 窓ズームの範囲をドラッグしている途中でEscキーを使うと、ボタンを離しても表示は変わらない
  it("does not zoom when Escape is pressed during the drag", async () => {
    const { controller } = setup([]);
    controller.toggleZoomWindow();
    controller.onPointerDown({ x: 10, y: 10 }, { button: 0 } as PointerEvent);
    controller.onPointerMove({ x: 200, y: 200 });
    await controller.onKeyDown({ key: "Escape", code: "Escape" } as KeyboardEvent);
    await controller.onPointerUp();
    expect(controller.vp.scale).toBe(4);
    expect(controller.zoomWindow).toBe(false);
  });

  // ja: 窓ズームの間のダブルクリックは、描きかけの配線を確定しない
  it("does not finish a wire on a double click in window zoom", async () => {
    const { controller } = setup([]);
    controller.setTool("wire");
    for (const x of [10, 30]) controller.onPointerDown(controller.vp.toScreen({ x, y: 10 }), { button: 0 } as PointerEvent);
    controller.toggleZoomWindow();
    controller.onDoubleClick();
    expect(controller.drawingWire).toBe(true);
    expect(sent).toHaveLength(0);
  });

  // ja: 文字の配置中に窓ズームを使うと、クリックしても入力欄は開かず、終わると配置の案内に戻る
  it("keeps the text tool and its hint through window zoom", async () => {
    const { controller } = setup([]);
    controller.setTool("text");
    const hint = useUiStore().status;
    expect(hint).toBeTruthy();
    controller.toggleZoomWindow();
    controller.onPointerDown({ x: 10, y: 10 }, { button: 0 } as PointerEvent);
    expect(useTextEntryStore().session).toBeNull();
    controller.onPointerMove({ x: 200, y: 200 });
    await controller.onPointerUp();
    expect(controller.tool).toBe("text");
    expect(useUiStore().status).toBe(hint);
  });

  // ja: 窓ズームの間に文字をダブルクリックしても、文字の入力欄は開かない
  it("does not open a text on a double click in window zoom", () => {
    const { controller } = setup([text]);
    const at = controller.vp.toScreen({ x: 21, y: 19 });
    const click = () => controller.onPointerDown(at, { button: 0 } as PointerEvent);
    click();
    controller.toggleZoomWindow();
    controller.onDoubleClick();
    expect(useTextEntryStore().session).toBeNull();
    controller.toggleZoomWindow();
    controller.onDoubleClick();
    expect(useTextEntryStore().session).not.toBeNull();
  });

  // ja: 窓ズームの途中でツールを選び直すと、窓ズームの案内がステータスバーから消える
  it("clears the window zoom hint when the tool is chosen again", () => {
    const { controller } = setup([]);
    controller.toggleZoomWindow();
    expect(useUiStore().status).toBeTruthy();
    controller.setTool("select");
    expect(controller.zoomWindow).toBe(false);
    expect(useUiStore().status).toBeNull();
  });

  // ja: プロパティパネルを非表示にしていても、参照記号の欄へ移る操作でパネルが表示される
  it("shows the hidden properties panel when the reference field is asked for", () => {
    const ui = useUiStore();
    ui.propertiesOpen = false;
    useDeviceReferenceStore().focusReference();
    expect(ui.propertiesOpen).toBe(true);
  });

  // ja: 作図中の配線は、1点戻す、キャンセル、確定ができ、点が1つだけの確定は配線を作らない
  it("steps back, cancels and finishes a wire being drawn", async () => {
    const { controller } = setup([]);
    controller.setTool("wire");
    const click = (x: number, y: number) => controller.onPointerDown(controller.vp.toScreen({ x, y }), { button: 0 } as PointerEvent);
    expect(controller.drawingWire).toBe(false);
    click(10, 10);
    expect(controller.drawingWire).toBe(true);
    controller.backWirePoint();
    expect(controller.drawingWire).toBe(false);
    click(10, 10);
    controller.cancelWire();
    expect(controller.drawingWire).toBe(false);
    click(10, 10);
    await controller.confirmWire();
    expect(sent).toHaveLength(0);
    click(10, 10);
    click(30, 10);
    await controller.confirmWire();
    expect(sent).toHaveLength(1);
    expect(sent[0][0]).toMatchObject({ type: "add_entity", entity: { kind: "wire" } });
  });

  // ja: 表示タブの「プロジェクト」と「エージェント」は、左ドックの表示中の内容を切り替え、表示中のものは閉じるか戻す
  it("toggles the project and agent panels of the left dock", () => {
    const ui = useUiStore();
    expect([ui.projectPanelShown, ui.agentPanelShown]).toEqual([true, false]);
    ui.toggleProjectPanel();
    expect(ui.leftPanelCollapseRequest).toBe(1);
    ui.leftPanelCollapsed = true;
    expect([ui.projectPanelShown, ui.agentPanelShown]).toEqual([false, false]);
    const before = ui.leftPanelRevealRequest;
    ui.toggleProjectPanel();
    expect(ui.leftPanelRevealRequest).toBeGreaterThan(before);
    ui.leftPanelCollapsed = false;
    ui.toggleAgentPanel();
    expect([ui.projectPanelShown, ui.agentPanelShown]).toEqual([false, true]);
    ui.toggleAgentPanel();
    expect([ui.leftPanelTab, ui.agentPanelShown]).toEqual(["project", false]);
  });

  // ja: プロパティパネルの表示は次の起動でも保ち、保存を読めないときは表示する
  it("remembers whether the properties panel is shown", () => {
    const data = new Map<string, string>();
    vi.stubGlobal("localStorage", { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => data.set(k, v) });
    expect(loadPropertiesOpen()).toBe(true);
    savePropertiesOpen(false);
    expect(loadPropertiesOpen()).toBe(false);
    vi.stubGlobal("localStorage", { getItem: () => { throw new Error("blocked"); }, setItem: () => { throw new Error("blocked"); } });
    expect(loadPropertiesOpen()).toBe(true);
    expect(() => savePropertiesOpen(true)).not.toThrow();
    vi.unstubAllGlobals();
  });
});
