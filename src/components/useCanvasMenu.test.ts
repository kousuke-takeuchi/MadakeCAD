// 右クリックしたときの選択と、状況ごとのメニュー (画面01)。
import { createPinia, setActivePinia } from "pinia";
import { effectScope, reactive } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import type { Entity, Project, Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSheetPropertiesStore } from "../stores/sheetProperties";
import { EditorController } from "../tools/controller";
import { useCanvasMenu } from "./useCanvasMenu";

const part = (id: string): Entity => ({
  kind: "symbol", id, symbol_id: "none", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: id, value: "", attrs: {},
});
const wire = (id: string): Entity => ({
  kind: "wire", id, points: [{ x: 0, y: 0 }, { x: 10, y: 0 }], color: "red", sq: 0.75, length_m: null, part_no: null, net: null,
});

function setup() {
  const store = useDocumentStore();
  const sheet = {
    id: "s1", name: "s1", kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: { R1: part("R1"), R2: part("R2"), w1: wire("w1") },
  } as unknown as Sheet;
  store.project = { format_version: 1, name: "p", title_block: {}, sheets: [sheet] } as unknown as Project;
  store.activeSheetId = "s1";
  const controller = reactive(new EditorController(store)) as EditorController;
  const api = effectScope().run(() => useCanvasMenu(controller))!;
  const ids = () => api.menu.value?.groups.flat().map((i) => i.id);
  return { store, controller, api, ids };
}

describe("right click on the drawing area", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 選んでいない部品を右クリックすると、その部品だけを選んでから選択中のメニューを出す
  it("selects an unselected part before showing its menu", () => {
    const { store, api, ids } = setup();
    store.selection = new Set(["R2"]);
    api.open(10, 10, "R1");
    expect([...store.selection]).toEqual(["R1"]);
    expect(ids()).toContain("rotate");
  });

  // ja: 選択中の要素を右クリックすると選択を変えず、何も選んでいないときは空白のメニューを出す
  it("keeps the selection and shows the empty menu without one", () => {
    const { store, api, ids } = setup();
    store.selection = new Set(["R1", "R2"]);
    api.open(10, 10, "R1");
    expect(store.selection.size).toBe(2);
    api.close();
    expect(api.menu.value).toBeNull();
    store.selection = new Set();
    api.open(10, 10, null);
    expect(ids()).toEqual(["paste", "selectAll", "fitAll", "sheetProperties"]);
  });

  // ja: 何も選んでいないときの［シートのプロパティ］は、表示中のシートの画面を開く
  it("opens the properties of the sheet on screen from the empty menu", async () => {
    const { api } = setup();
    api.open(10, 10, null);
    await api.pick(api.menu.value!.groups.flat().find((i) => i.id === "sheetProperties")!);
    expect(useSheetPropertiesStore().sheetId).toBe("s1");
  });

  // ja: 配線と部品を一緒に選んで配線を右クリックすると、線番と接続の項目も出し、線番の編集は配線1本だけのときに使える
  it("keeps the wire items when a wire is clicked in a mixed selection", () => {
    const { store, api, ids } = setup();
    store.selection = new Set(["R1", "w1"]);
    api.open(10, 10, "w1");
    expect(ids()).toEqual(expect.arrayContaining(["fix", "unfix", "auto", "connections", "rotate"]));
    const item = (id: string) => api.menu.value?.groups.flat().find((i) => i.id === id);
    expect(item("edit")?.disabled).toBe(true);
    expect(item("connections")?.disabled).toBe(false);
    api.open(10, 10, "R1");
    expect(ids()).not.toContain("auto");
    store.selection = new Set(["w1"]);
    api.open(10, 10, "w1");
    expect(item("edit")?.disabled).toBe(false);
  });

  // ja: 部品の配置中に部品を右クリックしても選択は変わらず、配線の上では線番と接続の項目だけを出す
  it("does not select parts by a right click while placing", () => {
    const { store, controller, api, ids } = setup();
    controller.setTool("shape_rect");
    api.open(10, 10, "R1");
    expect(store.selection.size).toBe(0);
    expect(api.menu.value).toBeNull();
    api.open(10, 10, "w1");
    expect(ids()).toEqual(["edit", "fix", "unfix", "auto", "connections"]);
  });

  // ja: メニューを開いている間に配線が削除されたときは、接続の順序を選んでも何も起こらない
  it("ignores the connection item when its wire is gone", async () => {
    const { store, api } = setup();
    api.open(10, 10, "w1");
    const item = api.menu.value!.groups.flat().find((i) => i.id === "connections")!;
    store.selection = new Set();
    await expect(api.pick(item)).resolves.toBeUndefined();
  });
});
