// 接続点、ネットラベル、文字、配線の線色と線径の取得の、作図領域の操作の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Patch, type Project, type Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useTextEntryStore } from "../stores/textEntry";
import { useUiStore } from "../stores/ui";
import { useWireTypeStore } from "../stores/wireType";
import { EditorController } from "./controller";

const emptyPatch: Patch = { revision: 1, ops: [] };

function seed(entities: Entity[], kind: Sheet["kind"] = "schematic") {
  const doc = useDocumentStore();
  const sheet = {
    id: "s1", name: "Sheet1", kind, size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  } as Sheet;
  doc.project = { sheets: [sheet], wire_parts: [] } as unknown as Project;
  doc.activeSheetId = "s1";
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return emptyPatch;
  });
  const controller = new EditorController(doc);
  controller.vp.scale = 8;
  const click = (x: number, y: number) =>
    controller.onPointerDown(controller.vp.toScreen({ x, y }), { button: 0, shiftKey: false, altKey: false } as PointerEvent);
  return { doc, controller, sent, click };
}

const wire = (id: string, color: string, sq: number, ...xy: [number, number][]): Entity =>
  ({ kind: "wire", id, points: xy.map(([x, y]) => ({ x, y })), color, sq, length_m: null, part_no: null, net: null }) as unknown as Entity;
const cross = [wire("h", "red", 0.75, [40, 50], [80, 50]), wire("v", "black", 2, [60, 30], [60, 70])];
const note = (text: string): Entity => ({ kind: "text", id: "t1", at: { x: 100, y: 100 }, text, height: 3.5, rotation: 0 });
const key = (k: string) => ({ key: k, code: k, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false }) as KeyboardEvent;

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
});

describe("junction tool", () => {
  // ja: 配線の交差部分をクリックすると接続点を1回の編集で置き、ツールは続く
  it("adds one junction at a crossing and stays active", async () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("junction");
    click(60.3, 50.2);
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ type: "add_entity", entity: { kind: "junction", at: { x: 60, y: 50 } } });
    expect(controller.tool).toBe("junction");
  });

  // ja: 図面に反映する前に続けてクリックしても、接続点は重ならない
  it("does not stack junctions on a double click", async () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("junction");
    click(60, 50);
    click(60, 50);
    await Promise.resolve();
    expect(sent).toHaveLength(1);
  });

  // ja: 前の接続点が図面に反映される前でも、別の位置のクリックは接続点になる
  it("keeps a quick click at another position", async () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("junction");
    click(60, 50);
    click(70, 50);
    await new Promise((done) => setTimeout(done));
    expect(sent).toMatchObject([{ entity: { at: { x: 60, y: 50 } } }, { entity: { at: { x: 70, y: 50 } } }]);
  });

  // ja: 非表示にした配線は、接続点のツールを選んだ時点で表示に戻る。ネットラベルと文字も同じ
  it("shows the hidden display class as soon as its tool is chosen", () => {
    const { controller } = seed(cross);
    const ui = useUiStore();
    for (const [tool, view] of [["junction", "wires"], ["net_label", "net_labels"], ["text", "texts"], ["wire_pick", "wires"]] as const) {
      ui.toggleViewClass(view);
      expect(ui.hiddenViewClasses.has(view)).toBe(true);
      controller.setTool(tool);
      expect(ui.hiddenViewClasses.has(view)).toBe(false);
    }
  });

  // ja: 配線のない所をクリックすると、何も置かずに理由を表示する
  it("places nothing away from wires and says why", () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("junction");
    const guide = useUiStore().lastMessage;
    click(20, 20);
    expect(sent).toHaveLength(0);
    expect(useUiStore().lastMessage).not.toBe(guide);
  });

  // ja: 盤レイアウトシートでは、接続点、ネットラベル、文字のツールに切り替わらない
  it("is not available on a panel layout sheet, like the other placement tools", () => {
    const { controller } = seed([], "panel");
    for (const tool of ["junction", "net_label", "text", "wire_pick"] as const) {
      controller.setTool(tool);
      expect(controller.tool).toBe("select");
    }
  });

  // ja: Esc で選択ツールへ戻る
  it("leaves the tool with Escape", () => {
    const { controller } = seed(cross);
    controller.setTool("junction");
    void controller.keyAction(key("Escape"))?.();
    expect(controller.tool).toBe("select");
  });
});

describe("net label and text tools", () => {
  // ja: 配線をクリックして名前を入力すると、前後の空白を除いたネットラベルを1回の編集で置き、続けて置ける
  it("adds a trimmed net label at the clicked wire and keeps the tool", async () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("net_label");
    click(50.1, 50.2);
    const entry = useTextEntryStore();
    entry.value = "  P24 ";
    await entry.confirm();
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ type: "add_entity", entity: { kind: "net_label", name: "P24", at: { x: 50, y: 50 } } });
    expect(controller.tool).toBe("net_label");
    expect(entry.session).toBeNull();
  });

  // ja: 位置をクリックして文字を入力すると、文字高 3.5 mm の文字を1回の編集で置く
  it("adds a text of height 3.5 mm", async () => {
    const { controller, sent, click } = seed([]);
    controller.setTool("text");
    click(101, 99);
    useTextEntryStore().value = "運転準備回路";
    await useTextEntryStore().confirm();
    expect(sent[0]).toMatchObject({ entity: { kind: "text", text: "運転準備回路", height: 3.5, at: { x: 100, y: 100 } } });
  });

  // ja: 文字ツールで既存の文字をクリックすると、その文字の変更になる
  it("edits an existing text clicked with the text tool", async () => {
    const { controller, sent, click } = seed([note("前")]);
    controller.setTool("text");
    click(101, 99);
    expect(useTextEntryStore().value).toBe("前");
    useTextEntryStore().value = "後";
    await useTextEntryStore().confirm();
    expect(sent[0]).toMatchObject({ type: "update_entity", entity: { id: "t1", text: "後" } });
  });

  // ja: 選択ツールでは、ダブルクリックで文字とネットラベルを変更できる
  it("opens the editor on a double click with the select tool", () => {
    const label: Entity = { kind: "net_label", id: "l1", at: { x: 45, y: 50 }, name: "N24", rotation: 0 };
    const { controller, click } = seed([note("注意"), label]);
    click(101, 99);
    controller.onDoubleClick();
    expect(useTextEntryStore().session?.entityId).toBe("t1");
    useTextEntryStore().cancel();
    click(47, 48.5);
    controller.onDoubleClick();
    expect(useTextEntryStore().value).toBe("N24");
  });

  // ja: ツールを替えると、入力中の内容を確定してから替える
  it("commits the pending entry when the tool changes", async () => {
    const { controller, sent, click } = seed([]);
    controller.setTool("text");
    click(100, 100);
    useTextEntryStore().value = "A";
    controller.setTool("select");
    await vi.waitFor(() => expect(sent).toHaveLength(1));
  });
});

describe("current wire type", () => {
  // ja: 新しく引く配線は、現在の電線種別の線色と線径になり、最近使った電線に残る
  it("draws new wires with the current colour and size and remembers them", async () => {
    const { controller, sent, click } = seed([]);
    useWireTypeStore().choose({ color: "blue", sq: 22 });
    controller.setTool("wire");
    click(10, 10);
    click(30, 10);
    void controller.keyAction(key("Enter"))?.();
    await vi.waitFor(() => expect(useWireTypeStore().recent).toEqual([{ color: "blue", sq: 22 }]));
    expect(sent[0]).toMatchObject({ entity: { kind: "wire", color: "blue", sq: 22 } });
  });

  // ja: 配線から取得は、クリックした配線の線色と線径を設定して、元のツールへ戻る
  it("takes the colour and size from a clicked wire and returns to the wire tool", () => {
    const { controller, sent, click } = seed(cross);
    controller.setTool("wire");
    controller.setTool("wire_pick");
    click(60, 40);
    expect(useWireTypeStore().$state).toMatchObject({ color: "black", sq: 2 });
    expect(controller.tool).toBe("wire");
    expect(sent).toHaveLength(0);
  });

  // ja: 接続点やほかの要素と重なる所でも、クリックした配線の線色と線径を取得する
  it("takes the wire even where another item lies on top of it", () => {
    const { controller, click } = seed([{ kind: "junction", id: "j", at: { x: 60, y: 40 } }, ...cross]);
    controller.setTool("wire_pick");
    click(60, 40);
    expect(useWireTypeStore().$state).toMatchObject({ color: "black", sq: 2 });
  });

  // ja: 配線を図面に反映できなかったときは、最近使った電線に残さない
  it("does not remember the type of a wire that could not be added", async () => {
    const { controller, click } = seed([]);
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("refused"));
    controller.setTool("wire");
    click(10, 10);
    click(30, 10);
    void controller.keyAction(key("Enter"))?.();
    await vi.waitFor(() => expect(useUiStore().lastMessage).toContain("refused"));
    expect(useWireTypeStore().recent).toEqual([]);
  });

  // ja: 配線を反映している間に線色を変えても、最近使った電線には引いた配線の線色が残る
  it("remembers the type of the drawn wire, not a type chosen meanwhile", async () => {
    const { controller, click } = seed([]);
    controller.setTool("wire");
    click(10, 10);
    click(30, 10);
    void controller.keyAction(key("Enter"))?.();
    useWireTypeStore().choose({ color: "blue" });
    await vi.waitFor(() => expect(useWireTypeStore().recent).toEqual([{ color: "red", sq: 0.75 }]));
  });

  // ja: 配線のない所をクリックすると、設定を変えずに取得を続ける
  it("keeps waiting when the click misses every wire", () => {
    const { controller, click } = seed(cross);
    controller.setTool("wire_pick");
    click(20, 20);
    expect(controller.tool).toBe("wire_pick");
    expect(useWireTypeStore().$state).toMatchObject({ color: "red", sq: 0.75 });
  });
});
