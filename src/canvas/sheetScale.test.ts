// 盤レイアウトシートの尺度の仕様テスト。座標は実寸mmのままで、用紙がS倍の範囲を映す。
import { describe, expect, it } from "vitest";
import type { Entity, Sheet } from "../ipc";
import { bindContextForSheet, bindValue, DEFAULT_FRAME_TEMPLATE } from "./frameTemplate";
import { balloon, ductHatch, legendRect } from "./panel";
import { dimensionAddCommand, dimensionGeometry } from "./panelMarks";
import { inSheetSize, scaleFactor } from "./sheets";
import { panelMisfit, paperInSheetMm } from "./sheetFit";
import { MIN_SCALE, Viewport } from "./viewport";
import { legendRect as wireLegendRect } from "./wireLegend";
import { zoneAt } from "./xref";

function sheet(scale?: number, ...entities: Entity[]): Sheet {
  return {
    id: "s1",
    name: "Panel1",
    kind: "panel",
    size: "A3",
    orientation: "Landscape",
    ...(scale ? { scale } : {}),
    zone_cols: 4,
    zone_rows: 6,
    title_block: { scale: "NTS" },
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
}

const outline = (w: number, h: number): Entity => ({
  kind: "panel_outline",
  id: "o1",
  at: { x: 50, y: 50 },
  w,
  h,
  name: "",
});

describe("scale of a panel layout sheet", () => {
  // ja: 尺度は盤レイアウトシートだけに効き、一覧に無い値は1:1として扱う
  it("applies only to a panel sheet with a listed value", () => {
    expect(scaleFactor(sheet())).toBe(1);
    expect(scaleFactor(sheet(5))).toBe(5);
    expect(scaleFactor(sheet(3))).toBe(1);
    expect(scaleFactor({ ...sheet(5), kind: "schematic" })).toBe(1);
  });

  // ja: 尺度1:5では、用紙がシート上の5倍の範囲になる
  it("shows five times the paper at 1:5", () => {
    expect(paperInSheetMm(sheet(5))).toEqual({ w: 2100, h: 1485 });
  });

  // ja: 表題欄の尺度は、盤レイアウトシートではシートの尺度、回路図シートでは入力した文字になる
  it("prints the sheet's scale in the title block of a panel sheet", () => {
    expect(bindValue("scale", bindContextForSheet(sheet()))).toBe("1:1");
    expect(bindValue("title_block.scale", bindContextForSheet(sheet(5)))).toBe("1:5");
    expect(bindValue("scale", bindContextForSheet({ ...sheet(5), kind: "schematic" }))).toBe("NTS");
  });

  // ja: ゾーンは実寸ではなく用紙上の位置で決まる
  it("takes the zone on the paper", () => {
    expect(zoneAt(sheet(5), { x: 750, y: 500 })).toBe(zoneAt(sheet(), { x: 150, y: 100 }));
  });

  // ja: 寸法値は実寸のままで、寸法の隙間は用紙上の大きさになる
  it("keeps the dimension value real and the gap on paper", () => {
    const g = dimensionGeometry(sheet(5), {
      id: "d",
      a: { kind: "point", at: { x: 100, y: 100 } },
      b: { kind: "point", at: { x: 700, y: 100 } },
      axis: "horizontal",
      at: 50,
    });
    expect(g?.text).toBe("600");
    expect(g?.extensions[0][0]).toEqual({ x: 100, y: 95 });
    expect(g?.textAt).toEqual({ x: 400, y: 45 });
  });

  // ja: 新しい寸法線は、端点から用紙上で同じだけ離して置く
  it("places a new dimension line the same distance away on paper", () => {
    const command = dimensionAddCommand(
      sheet(5),
      { kind: "point", at: { x: 100, y: 200 } },
      { kind: "point", at: { x: 700, y: 200 } },
    );
    expect(command).toMatchObject({ entity: { at: 150 } });
  });

  // ja: バルーン、ダクトの斜線、2つの表の大きさは用紙上の大きさになる
  it("keeps balloons, hatching and both tables at their paper size", () => {
    const b = balloon(
      { id: "f", at: { x: 100, y: 100 }, w: 20, h: 40, rotation: 0, reference: "K1", part_no: "", item_no: 1 },
      5,
    );
    expect(Math.hypot(100 - b!.leaderFrom.x, 100 - b!.leaderFrom.y)).toBeCloseTo(15);
    expect(ductHatch({ id: "d", at: { x: 0, y: 0 }, w: 100, h: 100 }, 5).length).toBeLessThan(
      ductHatch({ id: "d", at: { x: 0, y: 0 }, w: 100, h: 100 }).length,
    );
    expect(legendRect(sheet(5), { id: "l", at: { x: 0, y: 0 } })).toMatchObject({ w: 400, h: 25 });
    expect(wireLegendRect(sheet(5), [], { id: "w", at: { x: 0, y: 0 } })).toMatchObject({ w: 450, h: 25 });
  });

  // ja: 自由な文字の高さは用紙上の大きさで、保存した値は変えない
  it("draws a free text at its paper height without changing it", () => {
    const note: Entity = { kind: "text", id: "t", at: { x: 0, y: 0 }, text: "A", height: 4, rotation: 0 };
    expect(inSheetSize(sheet(5), note)).toMatchObject({ height: 20 });
    expect(note).toMatchObject({ height: 4 });
  });

  // ja: A0の1:20でも用紙全体が画面に収まる
  it("fits an A0 sheet at 1:20 on a small canvas", () => {
    const vp = new Viewport();
    vp.minScale = MIN_SCALE / 20;
    vp.fit(1189 * 20, 841 * 20, 500, 400);
    expect(1189 * 20 * vp.scale).toBeLessThanOrEqual(420);
  });
});

describe("outline that does not fit the frame", () => {
  const misfit = (scale: number | undefined, w: number, h: number) =>
    panelMisfit(sheet(scale, outline(w, h)), DEFAULT_FRAME_TEMPLATE);

  // ja: 図枠の内側に尺度を掛けた大きさに収まれば、何も知らせない
  it("reports nothing when the outline fits the inner frame times the scale", () => {
    expect(misfit(undefined, 400, 277)).toBeNull();
    expect(misfit(5, 600, 800)).toBeNull();
  });

  // ja: 収まらなければ、収まる尺度を大きく描ける順に挙げる
  it("lists the scales that fit, the largest drawing first", () => {
    expect(misfit(2, 600, 800)).toEqual({ w: 600, h: 800, fitting: [5, 10, 20] });
  });

  // ja: どの尺度でも収まらなければ、候補は空になる
  it("offers nothing when no scale fits", () => {
    expect(misfit(undefined, 9000, 9000)?.fitting).toEqual([]);
  });

  // ja: どの尺度でも収まらない盤枠があるときは、いちばん小さく描く尺度でも収まらない盤枠を知らせる
  it("names the outline that does not fit even at the smallest drawing", () => {
    const two = sheet(undefined, outline(600, 800), { ...outline(9000, 9000), id: "o2" } as Entity);
    expect(panelMisfit(two, DEFAULT_FRAME_TEMPLATE)).toEqual({ w: 9000, h: 9000, fitting: [] });
  });

  // ja: 盤枠の無いシートと回路図シートは対象にしない
  it("says nothing without an outline or on a schematic sheet", () => {
    expect(panelMisfit(sheet(), DEFAULT_FRAME_TEMPLATE)).toBeNull();
    expect(panelMisfit({ ...sheet(undefined, outline(600, 800)), kind: "schematic" }, DEFAULT_FRAME_TEMPLATE)).toBeNull();
  });
});
