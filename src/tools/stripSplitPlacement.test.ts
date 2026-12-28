// 端子台のシンボルを分けるときの、新しいシンボルの位置の指定 (画面40)。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Project, type Sheet, type SymbolInstance } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useToastsStore } from "../stores/toasts";
import { EditorController, type StripSplitPlacement } from "./controller";

const sheet = (id: string): Sheet => ({
  id,
  name: id,
  kind: "schematic",
  size: "A3",
  orientation: "Landscape",
  zone_cols: 4,
  zone_rows: 6,
  title_block: {},
  revisions: [],
  entities: {},
});

const ghost = {
  kind: "symbol", id: "ghost", symbol_id: "terminal_block_4p", at: { x: 0, y: 0 }, rotation: 0,
  mirror: false, reference: "X1", value: "", attrs: { strip_poles: "5-8" },
} as SymbolInstance & { kind: "symbol" };

const placement: StripSplitPlacement = {
  sheetId: "s1", entityId: "tb", poles: "5-8", ghost, reference: "X1", label: "5 から 8",
};

function setup() {
  const doc = useDocumentStore();
  doc.project = { sheets: [sheet("s1"), sheet("s2")], wire_parts: [] } as unknown as Project;
  doc.activeSheetId = "s1";
  const controller = new EditorController(doc);
  controller.vp.scale = 1;
  const sent: Command[] = [];
  const spy = vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  controller.startStripSplit(placement);
  return { doc, controller, sent, spy };
}

const click = (controller: EditorController) =>
  controller.onPointerDown({ x: 60, y: 40 }, { button: 0, shiftKey: false, altKey: false } as PointerEvent);

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
});

describe("placing the new symbol of a split terminal strip", () => {
  // ja: クリックした位置に、分ける指定を1回のコマンドで送り、選択ツールに戻る
  it("sends one split command at the clicked position and returns to selection", async () => {
    const { controller, sent } = setup();
    click(controller);
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toEqual({
      type: "split_strip_symbol", sheet_id: "s1", entity_id: "tb", poles: "5-8", to_sheet_id: "s1", at: { x: 60, y: 40 },
    });
    await vi.waitFor(() => expect(controller.tool).toBe("select"));
  });

  // ja: シートを切り替えても指定は続き、切り替えた先のシートに配置する
  it("keeps placing after a sheet switch and places on the new sheet", async () => {
    const { doc, controller, sent } = setup();
    const detach = controller.attach();
    doc.activeSheetId = "s2";
    detach();
    click(controller);
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ sheet_id: "s1", to_sheet_id: "s2" });
  });

  // ja: Escで中止すると、何も送らない
  it("sends nothing when cancelled with Esc", async () => {
    const { controller, sent } = setup();
    await controller.onKeyDown({ key: "Escape", preventDefault: () => {} } as KeyboardEvent);
    expect(controller.tool).toBe("select");
    expect(controller.placeSplit).toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: 配置を断られたら、理由を図面の上に通知して、位置の指定を続ける
  it("shows the reason over the drawing and keeps placing when the position is refused", async () => {
    const { controller, spy } = setup();
    spy.mockRejectedValue("invalid command: この位置では、ほかの端子につながります。");
    click(controller);
    await vi.waitFor(() => expect(spy).toHaveBeenCalled());
    await vi.waitFor(() => expect(useToastsStore().items).toHaveLength(1));
    expect(useToastsStore().items[0]).toMatchObject({ kind: "err", body: "この位置では、ほかの端子につながります。" });
    expect(controller.tool).toBe("place");
    expect(controller.placeSplit).not.toBeNull();
  });
});
