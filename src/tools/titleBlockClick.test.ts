// 表題欄のダブルクリックでシートのプロパティを開く条件 (画面03)。
import { createPinia, setActivePinia } from "pinia";
import { reactive } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { DEFAULT_FRAME_TEMPLATE, titleBlockOrigin } from "../canvas/frameTemplate";
import type { Entity, Project } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import { EditorController } from "./controller";

const origin = titleBlockOrigin(DEFAULT_FRAME_TEMPLATE, 420, 297);
const inside = { x: origin.x + 60, y: origin.y + 12 };

function setup(entities: Entity[] = []) {
  const doc = useDocumentStore();
  const sheet = {
    id: "s1", name: "s1", kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
  doc.project = { format_version: 1, name: "p", sheets: [sheet] } as unknown as Project;
  doc.activeSheetId = "s1";
  return reactive(new EditorController(doc)) as EditorController;
}

describe("double click on the title block", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 選択ツールで表題欄の何もない場所をダブルクリックしたときだけ、シートのプロパティを開く
  it("applies to an empty place of the title block with the select tool", () => {
    const controller = setup();
    expect(controller.onEmptyTitleBlock(inside)).toBe(true);
    expect(controller.onEmptyTitleBlock({ x: 100, y: 100 })).toBe(false);
    controller.setTool("wire");
    expect(controller.onEmptyTitleBlock(inside)).toBe(false);
  });

  // ja: 窓ズームの間と、図枠を表示していないときは開かない
  it("does not apply during a zoom window or while the frame is hidden", () => {
    const controller = setup();
    controller.toggleZoomWindow();
    expect(controller.onEmptyTitleBlock(inside)).toBe(false);
    controller.toggleZoomWindow();
    useUiStore().toggleViewClass("frame");
    expect(controller.onEmptyTitleBlock(inside)).toBe(false);
  });

  // ja: 表題欄に重なる文字とネットラベルの上では、その内容の編集を優先する
  it("leaves a text or a net label on the title block to its own editor", () => {
    const text = { kind: "text", id: "t", at: inside, text: "NOTE", height: 3.5, rotation: 0 } as Entity;
    expect(setup([text]).onEmptyTitleBlock({ x: inside.x + 2, y: inside.y - 1 })).toBe(false);
    const label = { kind: "net_label", id: "l", at: inside, name: "LONG_NET_NAME" } as Entity;
    expect(setup([label]).onEmptyTitleBlock({ x: inside.x + 12, y: inside.y - 1.5 })).toBe(false);
  });
});
