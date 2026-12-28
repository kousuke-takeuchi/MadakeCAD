// 右クリックしたときの選択と、状況ごとのメニュー (画面01)。
import { createPinia, setActivePinia } from "pinia";
import { effectScope, reactive } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import type { Entity, Project, Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { EditorController } from "../tools/controller";
import { useCanvasMenu } from "./useCanvasMenu";

const part = (id: string): Entity => ({
  kind: "symbol", id, symbol_id: "none", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: id, value: "", attrs: {},
});

function setup() {
  const store = useDocumentStore();
  const sheet = {
    id: "s1", name: "s1", kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: { R1: part("R1"), R2: part("R2") },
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
    expect(ids()).toEqual(["paste", "selectAll", "fitAll"]);
  });
});
