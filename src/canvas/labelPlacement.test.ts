// 文字の置き場所の規則。見本は Rust側 madake-base/tests/label_place.rs と共通。
import { createPinia, setActivePinia } from "pinia";
import { describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import type { Entity, Point, Project, Sheet, StrokeFontData, SymbolDef } from "../ipc";
import shared from "../../src-tauri/crates/madake-base/tests/fixtures/label_place_cases.json";
import { resolveInstanceDef } from "./dynamicSymbol";
import { DEFAULT_FRAME_TEMPLATE } from "./frameTemplate";
import { jumperMarks } from "./jumperMarks";
import { labelPlaces, shiftedCaption, type DrawnItems, type LabelPlaces, type WireText } from "./labelPlacement";
import { sheetContactMaps, sheetDeviceBlocks } from "./relayXref";
import { renderSheet } from "./renderer";
import { useDocumentStore } from "../stores/document";
import { EditorController } from "../tools/controller";
import { setActiveStrokeFont } from "./strokeFont";
import { Viewport } from "./viewport";
import { sheetDeviceXrefs, sheetXrefs } from "./xref";

const defs = new Map((shared.symbols as unknown as SymbolDef[]).map((d) => [d.id, d]));

function caseOf(name: string): { sheet: Sheet; drawn: DrawnItems; expected: unknown } {
  const c = shared.cases.find((x) => x.name === name)!;
  const entities = Object.fromEntries((c.entities as unknown as Entity[]).map((e) => [e.id, e]));
  const sheet = { ...shared.sheet, name, ...c.sheet, entities } as unknown as Sheet;
  const project = { name: "labels", sheets: [sheet], wire_parts: [], plc_assignments: [] } as unknown as Project;
  const drawn: DrawnItems = {
    contactMaps: sheetContactMaps(project, sheet.id),
    deviceBlocks: sheetDeviceBlocks(project, sheet.id),
    deviceXrefs: new Map([
      ...sheetDeviceXrefs(project, sheet.id),
      ...(Object.entries(c.device_xrefs) as [string, string][]),
    ]),
    labelXrefs: sheetXrefs(project, sheet.id),
    frame: DEFAULT_FRAME_TEMPLATE,
    jumperMarks: jumperMarks(project, sheet.id, (inst) => resolveInstanceDef(inst, defs)),
  };
  return { sheet, drawn, expected: c.expected };
}

const round = (v: number) => Math.round(v * 1000) / 1000 + 0;
const point = (p: Point | null) => p && [round(p.x), round(p.y)];

function summary(places: LabelPlaces) {
  const text = (t: WireText) => ({
    wire: t.wireId || null,
    text: t.text,
    at: point(t.place.at),
    anchor: t.place.anchor,
    turned: t.place.turned,
    moved: t.moved,
  });
  return {
    captions: Object.fromEntries(
      [...places.captions].map(([id, c]) => [
        id,
        {
          anchor: c.anchor,
          reference: point(c.reference),
          value: point(c.value),
          function: point(c.function),
          device_xref: point(c.deviceXref),
        },
      ]),
    ),
    numbers: places.numbers.map(text),
    notes: places.notes.map(text),
  };
}

describe("labelPlaces", () => {
  // ja: プロジェクトの書体で字が見積もりより広く描かれるときは、線番は描かれる幅で測られ、触れてしまう配線をよけて移る
  it("measures a wire number with the font it is drawn with", () => {
    const glyph = { wide: false, strokes: [[1, 0, 1, 25]] };
    const font: StrokeFontData = { id: "t", baseline: 0, cap_top: 25, glyphs: { A: glyph, B: glyph } };
    const wire = (id: string, x0: number, y0: number, x1: number, y1: number, net: string) =>
      ({ kind: "wire", id, points: [{ x: x0, y: y0 }, { x: x1, y: y1 }], net }) as unknown as Entity;
    const entities = { a: wire("a", 50, 100, 150, 100, "AB"), b: wire("b", 102, 80, 102, 99, "") };
    const sheet = { ...caseOf("free drawing keeps every place").sheet, entities };
    const moved = () => labelPlaces(sheet, defs).numbers.find((t) => t.text === "AB")!.moved;
    expect(moved()).toBe(false);
    setActiveStrokeFont(font, "half", null, 1, 2);
    expect(moved()).toBe(true);
    setActiveStrokeFont(null, "half");
    expect(moved()).toBe(false);
  });

  // ja: 全ての見本で、画面の文字はSVG・PDF・DXF・KiCadの出力と同じ場所に置かれる
  it("puts every text of every sample circuit at the same place as the SVG, PDF, DXF and KiCad output", () => {
    for (const c of shared.cases) {
      const { sheet, drawn, expected } = caseOf(c.name);
      expect(summary(labelPlaces(sheet, defs, drawn)), c.name).toEqual(expected);
    }
  });

  // ja: 配線のないシートでは、動かす文字がない
  it("moves nothing on a sheet without wires", () => {
    const { sheet } = caseOf("motor starter");
    const entities = Object.fromEntries(Object.entries(sheet.entities).filter(([, e]) => e.kind !== "wire"));
    const places = labelPlaces({ ...sheet, entities }, defs);
    expect([places.captions.size, places.numbers.length, places.notes.length]).toEqual([0, 0, 0]);
  });

  // ja: 「すべての配線」に線番を描く設定では、同じ番号でも配線ごとに1か所ずつ置かれる
  it("places the number once per wire when every wire shows its number", () => {
    const { sheet } = caseOf("motor starter with wire numbers");
    const wires = Object.values(sheet.entities).map((e) => (e.kind === "wire" ? { ...e, net: "1" } : e));
    const same = { ...sheet, entities: Object.fromEntries(wires.map((e) => [e.id, e])) } as Sheet;
    expect(labelPlaces(same, defs).numbers).toHaveLength(1);
    expect(labelPlaces(same, defs, { everyWireNumber: true }).numbers).toHaveLength(9);
  });
});

describe("shiftedCaption", () => {
  // ja: 部品をドラッグしている間、動かした文字は部品との位置関係を保ったまま一緒に動く
  it("carries the moved text along with the part while the part is dragged", () => {
    const { sheet, drawn } = caseOf("motor starter");
    const caption = [...labelPlaces(sheet, defs, drawn).captions.values()][0];
    const shifted = shiftedCaption(caption, { x: 10, y: -5 });
    expect(shifted.reference).toEqual({ x: caption.reference!.x + 10, y: caption.reference!.y - 5 });
    expect(shifted.anchor).toBe(caption.anchor);
    expect(shifted.rect.x0).toBe(caption.rect.x0 + 10);
  });
});

/** 書いた文字の (文字, 画面座標, 寄せ方, 回転) を記録する描画先。 */
function recorder() {
  const texts: { text: string; x: number; y: number; align: string; turn: number }[] = [];
  const stack: { x: number; y: number; turn: number }[] = [];
  let at = { x: 0, y: 0, turn: 0 };
  const own: Record<string, unknown> = {
    textAlign: "left",
    save: () => stack.push({ ...at }),
    restore: () => (at = stack.pop() ?? at),
    translate: (x: number, y: number) => (at = { ...at, x: at.x + x, y: at.y + y }),
    rotate: (turn: number) => (at = { ...at, turn: at.turn + turn }),
    fillText: (text: string, x: number, y: number) =>
      texts.push({ text, x: at.x + x, y: at.y + y, align: own.textAlign as string, turn: at.turn }),
    measureText: () => ({ width: 10 }),
  };
  const ctx = new Proxy(own, { get: (t, k: string) => (k in t ? t[k] : () => undefined) });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, texts };
}

describe("moved texts on the canvas", () => {
  // ja: 画面には、部品の文字が左に右揃えで、狭い配線の間の線番が配線に沿う向きで描かれる
  it("draws the text block right-aligned at its new place and the number between close wires along its wire", () => {
    const { sheet, drawn } = caseOf("motor starter with wire numbers");
    const { ctx, texts } = recorder();
    const vp = new Viewport();
    const places = labelPlaces(sheet, defs, drawn);
    renderSheet(ctx, sheet, [...defs.values()], vp, { selection: new Set(), cursor: null, labelPlaces: places });
    const caption = [...places.captions.values()].find((c) => c.function)!;
    const k1 = texts.find((t) => t.text === "K1")!;
    expect([k1.x, k1.y, k1.align]).toEqual([...Object.values(vp.toScreen(caption.reference!)), "right"]);
    const number = places.numbers.find((n) => n.text === "R2")!;
    const r2 = texts.find((t) => t.text === "R2")!;
    expect([r2.x, r2.y, r2.turn]).toEqual([...Object.values(vp.toScreen(number.place.at)), -Math.PI / 2]);
  });

  // ja: 部品をドラッグしている間、移動先を示す部品の文字は、つかんだときと同じ側に付いたまま動く
  it("keeps the text on the same side of the part while the part is dragged", () => {
    setActivePinia(createPinia());
    const { sheet, drawn } = caseOf("motor starter");
    const store = useDocumentStore();
    store.project = { name: "t", sheets: [sheet], wire_parts: [], plc_assignments: [] } as unknown as Project;
    store.symbols = [...defs.values()];
    store.activeSheetId = sheet.id;
    const part = Object.values(sheet.entities).find((e) => e.kind === "symbol" && e.reference === "K1")!;
    store.selection = new Set([part.id]);
    const controller = new EditorController(store);
    controller.movedCaptions = labelPlaces(sheet, defs, drawn).captions;
    const state = controller as unknown as { dragMode: string; moveDelta: Point };
    state.dragMode = "move";
    state.moveDelta = { x: 40, y: 10 };
    const { ctx, texts } = recorder();
    controller.renderPreview(ctx);
    const home = controller.movedCaptions.get(part.id)!.reference!;
    const k1 = texts.find((t) => t.text === "K1")!;
    const want = controller.vp.toScreen({ x: home.x + 40, y: home.y + 10 });
    expect([k1.x, k1.y, k1.align]).toEqual([want.x, want.y, "right"]);
  });
});
