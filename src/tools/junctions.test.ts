// 配線をつなぐために足す接続点 (junction) の位置
import { describe, expect, it } from "vitest";

import type { Point, Sheet } from "../ipc";
import { missingJunctions, type WireShape } from "./junctions";

const p = (x: number, y: number): Point => ({ x, y });
const wire = (id: string, ...points: Point[]): WireShape => ({ id, points });
const sheetOf = (wires: WireShape[], junctions: Point[] = []): Sheet => {
  const entities: Record<string, unknown> = {};
  for (const w of wires) entities[w.id] = { kind: "wire", id: w.id, points: w.points };
  junctions.forEach((at, i) => (entities[`j${i}`] = { kind: "junction", id: `j${i}`, at }));
  return { entities } as unknown as Sheet;
};
const bus = wire("bus", p(0, 0), p(20, 0));

describe("adding junction dots so that edited wires connect", () => {
  // ja: 新しい配線の端が別の配線の途中に届くと、そこに接続点が必要になる
  it("asks for a dot where a new wire ends on the middle of another wire", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("n", p(10, 10), p(10, 0))], [])).toEqual([p(10, 0)]);
  });

  // ja: 折れ線の途中の曲がり角に端が届いても、接続点が必要になる
  it("asks for a dot where a wire ends on a corner of another wire", () => {
    const bent = wire("bent", p(0, 0), p(10, 0), p(10, 10));
    expect(missingJunctions(sheetOf([bent]), [wire("n", p(20, 0), p(10, 0))], [])).toEqual([p(10, 0)]);
  });

  // ja: 新しい配線が既存の配線の端の上を通ると、そこに接続点が必要になる
  it("asks for a dot where a new wire passes over the end of an existing wire", () => {
    const stub = wire("stub", p(10, 10), p(10, 0));
    expect(missingJunctions(sheetOf([stub]), [wire("n", p(0, 0), p(20, 0))], [])).toEqual([p(10, 0)]);
  });

  // ja: 配線の途中どうしが交差しても接続ではないので、接続点は要らない
  it("asks for nothing where two wires only cross", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("n", p(10, -10), p(10, 10))], [])).toEqual([]);
  });

  // ja: 端と端が重なれば接続済みなので、接続点は要らない
  it("asks for nothing where a wire end meets another wire end", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("n", p(20, 0), p(20, 10))], [])).toEqual([]);
  });

  // ja: すでに接続点がある場所には足さない
  it("asks for nothing where a junction dot already exists", () => {
    expect(missingJunctions(sheetOf([bus], [p(10, 0)]), [wire("n", p(10, 10), p(10, 0))], [])).toEqual([]);
  });

  // ja: シンボルのピンの位置は、ピンが配線をつなぐので接続点は要らない
  it("asks for nothing at a symbol pin", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("n", p(10, 10), p(10, 0))], [p(10, 0)])).toEqual([]);
  });

  // ja: 新しい配線の両端がそれぞれ別の配線の途中に届くと、接続点が2つ必要になる
  it("asks for two dots when both ends of a new wire land on two wires", () => {
    const low = wire("low", p(0, 10), p(20, 10));
    expect(missingJunctions(sheetOf([bus, low]), [wire("n", p(10, 0), p(10, 10))], [])).toEqual([p(10, 0), p(10, 10)]);
  });

  // ja: 同時に変えた配線どうしでも、一方の端が他方の途中に届けば接続点が必要になる
  it("asks for a dot where one changed wire ends on the middle of another changed wire", () => {
    const changed = [wire("a", p(0, 0), p(20, 0)), wire("b", p(10, 10), p(10, 0))];
    expect(missingJunctions(sheetOf([]), changed, [])).toEqual([p(10, 0)]);
  });

  // ja: 同じ配線を置き換えるときは、置き換える前の形とは比べない
  it("does not compare a changed wire with its own old shape", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("bus", p(10, 0), p(10, 10))], [])).toEqual([]);
  });

  // ja: 2本の端が同じ場所に届いても、接続点は1つだけ
  it("returns one dot when two ends land on the same place", () => {
    const changed = [wire("a", p(10, 10), p(10, 0)), wire("b", p(10, -10), p(10, 0))];
    expect(missingJunctions(sheetOf([bus]), changed, [])).toEqual([p(10, 0)]);
  });

  // ja: 配線の端がその配線自身の途中に重なっても、接続点は足さない
  it("does not ask for a dot where a wire ends on itself", () => {
    const loop = wire("n", p(0, 0), p(20, 0), p(20, 10), p(10, 10), p(10, 0));
    expect(missingJunctions(sheetOf([]), [loop], [])).toEqual([]);
  });

  // ja: 点が2つ未満の配線は無視する
  it("ignores wires with fewer than two points", () => {
    expect(missingJunctions(sheetOf([bus]), [wire("n", p(10, 0))], [])).toEqual([]);
    expect(missingJunctions(sheetOf([wire("dot", p(10, 0))]), [wire("n", p(0, 0), p(20, 0))], [])).toEqual([]);
  });
});
