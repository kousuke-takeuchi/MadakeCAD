// 線番テキストの配置計算 (IEC 62491)。Rust側 svg.rs の render_wire_numbers と同一ルールであること。
import { describe, expect, it } from "vitest";

import type { Entity, Sheet, WireNumberGroup } from "../ipc";
import {
  WIRE_NO_FONT,
  WIRE_NO_GAP,
  needsWireNumberGroups,
  wireNumberFont,
  wireNumberLabels,
} from "./wireNumbers";

let seq = 0;
function wire(points: [number, number][], net: string | null): Entity {
  seq += 1;
  return {
    kind: "wire",
    id: `w${seq}`,
    points: points.map(([x, y]) => ({ x, y })),
    color: "black",
    sq: 0.3,
    length_m: null,
    part_no: null,
    net,
  } as Entity;
}

function sheet(entities: Entity[]): Sheet {
  return {
    id: "s1",
    name: "Sheet1",
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  } as unknown as Sheet;
}

describe("wireNumberLabels", () => {
  // ja: 横向きの配線の線番は、配線の中点の2.5mm上に中央揃えで置かれる
  it("puts the number of a horizontal wire 2.5mm above the midpoint, centred", () => {
    const labels = wireNumberLabels(sheet([wire([[10, 40], [30, 40]], "12")]));
    expect(labels).toEqual([{ number: "12", at: { x: 20, y: 40 - WIRE_NO_GAP }, align: "center" }]);
    expect(WIRE_NO_GAP).toBe(2.5);
    expect(WIRE_NO_FONT).toBe(2.5);
  });

  // ja: 縦向きの配線の線番は、配線の中点の2.5mm左に右揃えで置かれる
  it("puts the number of a vertical wire 2.5mm to the left of the midpoint, right aligned", () => {
    const labels = wireNumberLabels(sheet([wire([[50, 20], [50, 60]], "7")]));
    expect(labels).toEqual([{ number: "7", at: { x: 50 - WIRE_NO_GAP, y: 40 }, align: "right" }]);
  });

  // ja: 1つの線番は、何本のワイヤに分かれていても最も長い線分の中点に1回だけ置かれる
  it("draws one net's number only once, at the midpoint of its longest segment", () => {
    const labels = wireNumberLabels(
      sheet([
        wire([[0, 10], [10, 10]], "3"),
        wire([[10, 10], [10, 90]], "3"),
      ]),
    );
    expect(labels).toEqual([{ number: "3", at: { x: 10 - WIRE_NO_GAP, y: 50 }, align: "right" }]);
  });

  // ja: 線番の無い配線、空白だけの線番は描かない
  it("skips wires without a number and numbers that are only whitespace", () => {
    expect(wireNumberLabels(sheet([wire([[0, 0], [10, 0]], null)]))).toEqual([]);
    expect(wireNumberLabels(sheet([wire([[0, 0], [10, 0]], "  ")]))).toEqual([]);
  });

  // ja: 複数の線番があると線番順に並んで返り、同じ図面なら常に同じ並びになる
  it("returns every number in a stable order", () => {
    const labels = wireNumberLabels(
      sheet([
        wire([[0, 30], [20, 30]], "2"),
        wire([[0, 10], [20, 10]], "1"),
      ]),
    );
    expect(labels.map((l) => l.number)).toEqual(["1", "2"]);
  });

  // ja: 斜めの配線は、横に長ければ上、縦に長ければ左に線番を置く
  it("places a diagonal wire's number above when it runs wide and to the left when it runs tall", () => {
    expect(wireNumberLabels(sheet([wire([[0, 0], [40, 10]], "A")]))[0].align).toBe("center");
    expect(wireNumberLabels(sheet([wire([[0, 0], [10, 40]], "B")]))[0].align).toBe("right");
  });

  // ja: 配線以外のエンティティは線番の計算に影響しない
  it("ignores entities that are not wires", () => {
    const label = { kind: "net_label", id: "l1", at: { x: 0, y: 0 }, name: "24V", rotation: 0 } as Entity;
    expect(wireNumberLabels(sheet([label]))).toEqual([]);
  });
});

describe("annotation text height", () => {
  // ja: 注記文字高を設定していないシートの線番は、これまでどおり2.5mm・配線から2.5mmで描かれる
  it("keeps the default wire number size and offset on a sheet with no setting", () => {
    const s = sheet([wire([[10, 40], [30, 40]], "12")]);
    expect(wireNumberFont(s)).toBeCloseTo(WIRE_NO_FONT, 9);
    expect(wireNumberLabels(s)[0].at.y).toBeCloseTo(40 - WIRE_NO_GAP, 9);
  });

  // ja: シートの注記文字高を1.4mmにすると、線番も同じ比率(0.7倍)で小さくなり配線に寄る
  it("shrinks the wire number in proportion to the sheet's annotation text height", () => {
    const s = { ...sheet([wire([[10, 40], [30, 40]], "12")]), annotation_text_mm: 1.4 };
    expect(wireNumberFont(s)).toBeCloseTo(WIRE_NO_FONT * 0.7, 9);
    expect(wireNumberLabels(s)[0].at.y).toBeCloseTo(40 - WIRE_NO_GAP * 0.7, 9);
  });
});

describe("wireNumberLabels with the groups of the backend", () => {
  // ja: バックエンドのまとまりがあれば、同じ番号でもつながっていない配線にはそれぞれ番号を描く (印刷と同じ)
  it("draws one number for each group of the backend, even when the text is the same", () => {
    const a = wire([[0, 10], [20, 10]], "5");
    const b = wire([[0, 30], [40, 30]], "5");
    const labels = wireNumberLabels(sheet([a, b]), [
      { number: "5", wire_ids: [a.id], borrowing_wire_ids: [] },
      { number: "5", wire_ids: [b.id], borrowing_wire_ids: [] },
    ]);
    expect(labels.map((l) => l.at.y)).toEqual([10 - WIRE_NO_GAP, 30 - WIRE_NO_GAP]);
  });

  // ja: まとまりを受け取ったあとで番号が変わった配線は、まとまりを使わず同じ文字で束ねて描く
  it("falls back to grouping by text for wires the groups do not describe", () => {
    const a = wire([[0, 10], [20, 10]], "9");
    const gone = wire([[0, 30], [40, 30]], null);
    const labels = wireNumberLabels(sheet([a, gone]), [{ number: "5", wire_ids: [a.id, "deleted"], borrowing_wire_ids: [] }]);
    expect(labels).toEqual([{ number: "9", at: { x: 10, y: 10 - WIRE_NO_GAP }, align: "center" }]);
  });
});

describe("needsWireNumberGroups", () => {
  // ja: 同じ番号が2本以上の配線にあるシートと、番号のある配線と無い配線が混ざるシートだけ、バックエンドに調べてもらう
  it("asks only when the text alone cannot tell the groups apart", () => {
    const at = (net: string | null) => wire([[0, 10], [20, 10]], net);
    expect(needsWireNumberGroups(sheet([at(null), at(null)]))).toBe(false);
    expect(needsWireNumberGroups(sheet([at("1"), at("2")]))).toBe(false);
    expect(needsWireNumberGroups(sheet([at("1"), at("1")]))).toBe(true);
    expect(needsWireNumberGroups(sheet([at("1"), at(null)]))).toBe(true);
  });

  // ja: 番号のある図面に2枚以上のシートがあれば、番号の無い配線だけのシートも、別のシートの番号を問い合わせる
  it("asks for a sheet of blank wires when the number may come from another sheet", () => {
    const at = (net: string | null) => wire([[0, 10], [20, 10]], net);
    expect(needsWireNumberGroups(sheet([at(null)]), true)).toBe(true);
    expect(needsWireNumberGroups(sheet([at("1"), at("2")]), true)).toBe(false);
  });
});

describe("a number borrowed from another sheet", () => {
  // ja: 番号の無い配線のまとまりを、バックエンドが別のシートの番号として答えたら、その番号を1回描く
  it("draws the number the backend gives to wires without their own", () => {
    const blank = wire([[0, 20], [40, 20]], null);
    const groups = [{ number: "42", wire_ids: [blank.id], borrowing_wire_ids: [blank.id] }];
    expect(wireNumberLabels(sheet([blank]), groups)).toEqual([
      { number: "42", at: { x: 20, y: 17.5 }, align: "center" },
    ]);
  });
});

describe("図面への表示「すべての配線」", () => {
  // ja: 同じ番号の配線が2本あると、1か所ではなく配線ごとに線番を描く
  it("draws the number beside each wire instead of once", () => {
    const wires = ["a", "b"].map((id, i) => ({ kind: "wire", id, points: [{ x: 0, y: i * 10 }, { x: 10, y: i * 10 }], net: "5" }));
    const sheet = { entities: Object.fromEntries(wires.map((w) => [w.id, w])) } as unknown as Parameters<typeof wireNumberLabels>[0];
    expect(wireNumberLabels(sheet)).toHaveLength(1);
    expect(wireNumberLabels(sheet, [], true)).toHaveLength(2);
  });
});

describe("wireNumberLabels with numbers per connection", () => {
  // ja: 接続ごとの線番は、指定された線分の中点に描き、配線にその番号を借りさせない
  it("draws a connection number at its own segment", () => {
    const trunk = wire([[0, 10], [100, 10]], null);
    const groups = [
      { number: "1", wire_ids: [trunk.id], borrowing_wire_ids: [], segment: [{ x: 0, y: 10 }, { x: 40, y: 10 }] },
      { number: "2", wire_ids: [trunk.id], borrowing_wire_ids: [], segment: [{ x: 40, y: 10 }, { x: 100, y: 10 }] },
    ] satisfies WireNumberGroup[];
    expect(wireNumberLabels(sheet([trunk]), groups).map((l) => [l.number, l.at.x])).toEqual([
      ["1", 20],
      ["2", 70],
    ]);
  });
});
