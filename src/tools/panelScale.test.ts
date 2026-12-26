// 尺度のある盤レイアウトシートの操作 (当たり判定・表示範囲・盤枠の案内) の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Project, type Sheet } from "../ipc";
import { i18n } from "../i18n";
import { useDocumentStore } from "../stores/document";
import { useMessagesStore } from "../stores/messages";
import { useToastsStore } from "../stores/toasts";
import { EditorController } from "./controller";

function seed(scale: number, ...entities: Entity[]) {
  const doc = useDocumentStore();
  const sheet: Sheet = {
    id: "sheet-1",
    name: "Panel1",
    kind: "panel",
    size: "A3",
    orientation: "Landscape",
    scale,
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
  doc.project = { sheets: [sheet] } as unknown as Project;
  doc.activeSheetId = "sheet-1";
  return doc;
}

function spyCommands(): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  return sent;
}

/** 尺度1:5の用紙を1mm=1pxで見るコントローラ (実寸1mm=0.2px)。 */
function controllerAt(doc: ReturnType<typeof useDocumentStore>) {
  const controller = new EditorController(doc);
  controller.vp.scale = 0.2;
  return controller;
}

const down = () => ({ button: 0, shiftKey: false, altKey: false }) as PointerEvent;

/** 画面の (40,30) から (w, h) mm の盤枠を描く。 */
async function drawOutline(controller: EditorController, w: number, h: number) {
  controller.setTool("panel_outline");
  controller.onPointerDown({ x: 10, y: 10 }, down());
  controller.onPointerMove({ x: 10 + w * 0.2, y: 10 + h * 0.2 });
  await controller.onPointerUp();
}

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
  i18n.global.locale.value = "ja";
});

describe("picking on a sheet at 1:5", () => {
  const legend: Entity = { kind: "panel_legend", id: "l", at: { x: 1000, y: 100 } };
  const note: Entity = { kind: "text", id: "t", at: { x: 500, y: 900 }, text: "NOTE", height: 4, rotation: 0 };
  const dimension: Entity = {
    kind: "dimension",
    id: "d",
    a: { kind: "point", at: { x: 100, y: 200 } },
    b: { kind: "point", at: { x: 700, y: 200 } },
    axis: "horizontal",
    at: 150,
  };

  // ja: 凡例表と自由な文字は、用紙上の大きさの範囲で掴める
  it("grabs the legend and a free text over their paper size", () => {
    const controller = controllerAt(seed(5, legend, note));
    expect(controller.hitTest({ x: 1390, y: 120 })).toBe("l");
    expect(controller.hitTest({ x: 505, y: 885 })).toBe("t");
  });

  // ja: 寸法線は画面上で同じ近さで掴める
  it("grabs a dimension line within the same distance on screen", () => {
    const controller = controllerAt(seed(5, dimension));
    expect(controller.hitTest({ x: 400, y: 170 })).toBe("d");
    expect(controller.hitTest({ x: 400, y: 190 })).toBeNull();
  });

  // ja: 用紙全体の表示は、用紙の5倍の範囲を画面に収める
  it("fits the area the paper shows", () => {
    const controller = controllerAt(seed(5));
    controller.viewSize = { w: 2180, h: 1565 };
    controller.fitSheet();
    expect(controller.vp.scale).toBeCloseTo(1);
  });
});

describe("outline drawn with the outline tool", () => {
  // ja: 収まらない盤枠を描くと、収まる尺度のボタンがある警告を1回表示する
  it("warns once and offers the scale that fits", async () => {
    const controller = controllerAt(seed(1));
    spyCommands();
    await drawOutline(controller, 600, 800);
    const toasts = useToastsStore().items;
    expect(toasts).toHaveLength(1);
    expect(toasts[0]).toMatchObject({
      kind: "warn",
      title: "盤枠が図枠に収まりません",
      body: "盤枠は 600 × 800 mm です。尺度を 1:5 にすると A3 横に収まります。",
    });
    expect(toasts[0].actions.map((a) => a.label)).toEqual(["尺度を1:5にする"]);
    expect(useMessagesStore().items.filter((m) => m.severity === "warning")).toHaveLength(1);
  });

  // ja: 警告のボタンは、用紙変更と同じコマンドで尺度を変える
  it("changes the scale with the paper command", async () => {
    const controller = controllerAt(seed(1));
    const sent = spyCommands();
    await drawOutline(controller, 600, 800);
    useToastsStore().items[0].actions[0].run();
    expect(sent[sent.length - 1]).toEqual({
      type: "set_sheet_paper",
      sheet_id: "sheet-1",
      size: "A3",
      orientation: "Landscape",
      scale: 5,
    });
  });

  // ja: どの尺度でも収まらないときは、ボタンを出さない
  it("offers no button when no scale fits", async () => {
    const controller = controllerAt(seed(1));
    spyCommands();
    await drawOutline(controller, 9000, 9000);
    expect(useToastsStore().items[0].actions).toEqual([]);
    expect(useToastsStore().items[0].body).toContain("どの尺度でも");
  });

  // ja: 盤枠を描いた直後にEscキーで選択に戻っても、「盤の外形を追加しました」と記録する
  it("records the added outline even when the tool changes right after drawing", async () => {
    const controller = controllerAt(seed(1));
    spyCommands();
    const drawn = drawOutline(controller, 200, 100);
    controller.setTool("select");
    await drawn;
    expect(useMessagesStore().items.map((m) => m.text)).toContain("盤: 盤の外形を追加しました (Cmd+Zで戻せます)");
  });

  // ja: 収まる盤枠では何も表示しない
  it("says nothing when the outline fits", async () => {
    const controller = controllerAt(seed(5));
    spyCommands();
    await drawOutline(controller, 600, 800);
    expect(useToastsStore().items).toEqual([]);
  });
});

describe("view after a scale change", () => {
  // ja: 表示中のシートの尺度が変わると、用紙全体を表示し直す
  it("fits the paper again", () => {
    const doc = seed(1);
    const controller = controllerAt(doc);
    controller.viewSize = { w: 500, h: 377 };
    const detach = controller.attach();
    controller.fitSheet();
    const at1 = controller.vp.scale;
    doc.project!.sheets[0].scale = 5;
    expect(controller.vp.scale).toBeCloseTo(at1 / 5);
    detach();
  });
});
