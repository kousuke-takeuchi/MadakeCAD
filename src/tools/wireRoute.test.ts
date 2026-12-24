// 配線ツールの経路の組み立て (L字の折れ方、折れ線の整理、線分上の判定)
import { describe, expect, it } from "vitest";

import { CONNECT_EPS, expandAnchors, lRoute, onSegment, samePoint, simplifyPolyline, type WireAnchor } from "./wireRoute";

const p = (x: number, y: number) => ({ x, y });
const a = (x: number, y: number, horizontalFirst = true, ortho = true): WireAnchor => ({ at: p(x, y), horizontalFirst, ortho });

describe("telling whether two points are the same place", () => {
  // ja: 0.01mm より近い2点は同じ場所とみなす
  it("treats two points closer than 0.01 mm as the same place", () => {
    expect(CONNECT_EPS).toBe(0.01);
    expect(samePoint(p(10, 10), p(10.005, 10))).toBe(true);
  });

  // ja: 0.01mm 以上離れた2点は別の場所とみなす
  it("treats two points 0.01 mm or more apart as different places", () => {
    expect(samePoint(p(0, 0), p(CONNECT_EPS, 0))).toBe(false);
    expect(samePoint(p(10, 10), p(10, 10.02))).toBe(false);
  });
});

describe("routing one L-shaped leg of a wire", () => {
  // ja: 横を先にすると、まず横へ進んでから縦に曲がって行き先へ届く
  it("goes sideways first and then up or down when horizontal is first", () => {
    expect(lRoute(p(0, 0), p(10, 5), true)).toEqual([p(10, 0), p(10, 5)]);
  });

  // ja: 縦を先にすると、まず縦へ進んでから横に曲がって行き先へ届く
  it("goes up or down first and then sideways when horizontal is not first", () => {
    expect(lRoute(p(0, 0), p(10, 5), false)).toEqual([p(0, 5), p(10, 5)]);
  });

  // ja: 行き先が真横か真上にあれば、曲がり角なしでまっすぐ届く
  it("adds no corner when the target is straight across or straight up", () => {
    expect(lRoute(p(0, 0), p(10, 0), false)).toEqual([p(10, 0)]);
    expect(lRoute(p(0, 0), p(0, -5), true)).toEqual([p(0, -5)]);
  });

  // ja: 始点と行き先が同じなら、何も足さない
  it("adds nothing when the target is where the leg starts", () => {
    expect(lRoute(p(3, 3), p(3, 3), true)).toEqual([]);
  });

  // ja: 行き先がグリッドから外れたピンでも、その位置ちょうどで終わる
  it("ends exactly at an off-grid target", () => {
    const route = lRoute(p(0, 0), p(118.05, 63.3), true);
    expect(route[route.length - 1]).toEqual(p(118.05, 63.3));
  });
});

describe("tidying a wire polyline", () => {
  // ja: 同じ場所が続く点は1つにまとめる
  it("merges consecutive points at the same place", () => {
    expect(simplifyPolyline([p(0, 0), p(0, 0), p(10, 0), p(10, 0.001)])).toEqual([p(0, 0), p(10, 0)]);
  });

  // ja: まっすぐな線の途中にある点は取り除く
  it("removes a point in the middle of a straight run", () => {
    expect(simplifyPolyline([p(0, 0), p(5, 5), p(10, 10), p(15, 15)])).toEqual([p(0, 0), p(15, 15)]);
  });

  // ja: 曲がり角は残す
  it("keeps the corners", () => {
    const pts = [p(0, 0), p(10, 0), p(10, 10)];
    expect(simplifyPolyline(pts)).toEqual(pts);
  });

  // ja: 行って戻る折り返しの点は残す
  it("keeps the tip of a line that doubles back", () => {
    const pts = [p(0, 0), p(10, 0), p(5, 0)];
    expect(simplifyPolyline(pts)).toEqual(pts);
  });

  // ja: 始点へ戻る折り返しでも、折り返し点は残す
  it("keeps the tip of a line that returns to its start", () => {
    const pts = [p(0, 0), p(10, 0), p(0, 0)];
    expect(simplifyPolyline(pts)).toEqual(pts);
  });

  // ja: 点が無い、または1点だけのときはそのまま返す
  it("returns an empty or single-point line as it is", () => {
    expect(simplifyPolyline([])).toEqual([]);
    expect(simplifyPolyline([p(1, 2)])).toEqual([p(1, 2)]);
  });

  // ja: 返す点はコピーで、元の点を書き換えない
  it("returns copies and leaves the given points untouched", () => {
    const pts = [p(0, 0), p(5, 0), p(10, 0)];
    const out = simplifyPolyline(pts);
    out[0].x = 99;
    expect(pts).toEqual([p(0, 0), p(5, 0), p(10, 0)]);
  });
});

describe("building the wire from the clicked points", () => {
  // ja: 直交のときは、クリックした点の間を着く側の指定に従ったL字でつなぐ
  it("joins clicked points with L-shaped legs using the arriving point's direction", () => {
    expect(expandAnchors([a(0, 0, false), a(10, 5, true), a(20, 10, false)])).toEqual([p(0, 0), p(10, 0), p(10, 10), p(20, 10)]);
  });

  // ja: 直交でないときは、クリックした点の間をまっすぐつなぐ
  it("draws a straight leg when the leg is not orthogonal", () => {
    expect(expandAnchors([a(0, 0), a(10, 5, true, false)])).toEqual([p(0, 0), p(10, 5)]);
  });

  // ja: 同じ場所を2回クリックしても、点は増えない
  it("adds no point for a repeated click", () => {
    expect(expandAnchors([a(0, 0), a(0, 0), a(10, 0), a(10, 0)])).toEqual([p(0, 0), p(10, 0)]);
  });

  // ja: クリックが無ければ空、1回だけなら1点になる
  it("returns nothing for no clicks and one point for one click", () => {
    expect(expandAnchors([])).toEqual([]);
    expect(expandAnchors([a(5, 5)])).toEqual([p(5, 5)]);
  });
});

describe("telling whether a point is on a line segment", () => {
  // ja: 線分の途中にある点は、線分の上にあると判定する
  it("accepts a point in the middle of the segment", () => {
    expect(onSegment(p(5, 5), p(0, 0), p(10, 10))).toBe(true);
  });

  // ja: 線分の両端も、線分の上にあると判定する
  it("accepts both ends of the segment", () => {
    expect(onSegment(p(0, 0), p(0, 0), p(10, 0))).toBe(true);
    expect(onSegment(p(10, 0), p(0, 0), p(10, 0))).toBe(true);
  });

  // ja: 線分の延長上の点は、上にないと判定する
  it("rejects a point on the line beyond the end of the segment", () => {
    expect(onSegment(p(10.02, 0), p(0, 0), p(10, 0))).toBe(false);
  });

  // ja: 線分から 0.01mm 以上離れた点は、上にないと判定する
  it("rejects a point 0.01 mm or more away from the segment", () => {
    expect(onSegment(p(5, 0.005), p(0, 0), p(10, 0))).toBe(true);
    expect(onSegment(p(5, 0.02), p(0, 0), p(10, 0))).toBe(false);
  });

  // ja: 長さゼロの線分では、その点と同じ場所だけを上にあると判定する
  it("treats a zero-length segment as a single point", () => {
    expect(onSegment(p(1, 1), p(1, 1), p(1, 1))).toBe(true);
    expect(onSegment(p(2, 1), p(1, 1), p(1, 1))).toBe(false);
  });
});
