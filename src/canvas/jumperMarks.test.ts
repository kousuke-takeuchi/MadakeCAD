// 端子台のジャンパの図形。Rust側 madake-base/src/strip_drawing.rs と同一ルール。
import { describe, expect, it } from "vitest";
import { jumperMarks, type JumperMark } from "./jumperMarks";
import { resolveInstanceDef } from "./dynamicSymbol";
import type { Project, Sheet, StripJumper, SymbolInstance } from "../ipc";

const resolve = (inst: SymbolInstance) => resolveInstanceDef(inst, new Map());

function strip(id: string, x: number, attrs: Record<string, string> = {}, symbol = "terminal_block_8p") {
  return { kind: "symbol" as const, id, symbol_id: symbol, at: { x, y: 100 }, rotation: 0, mirror: false,
    reference: "X1", value: "", attrs, device: "d1" };
}

function project(jumpers: StripJumper[], sheets: ReturnType<typeof strip>[][], internal?: "left" | "right"): Project {
  return {
    sheets: sheets.map((list, i) => ({ id: `s${i + 1}`, name: `S${i + 1}`, size: "A3", orientation: "Landscape",
      zone_cols: 4, zone_rows: 6, title_block: {}, revisions: [],
      entities: Object.fromEntries(list.map((e) => [e.id, e])) }) as unknown as Sheet),
    devices: { d1: { id: "d1", content: { type: "terminal_strip", jumpers, sides: internal ? { internal } : {} } } },
  } as unknown as Project;
}

const row = (pole: number) => 82.5 + 5 * (pole - 1);
const lines = (marks: JumperMark[]) => marks.flatMap((m) => (m.kind === "line" ? [[m.from, m.to, m.width]] : []));
const texts = (marks: JumperMark[]) => marks.flatMap((m) => (m.kind === "text" ? [m] : []));
const split = () => [strip("a", 100, { strip_poles: "1-4" }, "terminal_block_4p"),
  strip("b", 200, { strip_poles: "5-8" }, "terminal_block_4p")];

describe("jumperMarks", () => {
  // ja: 隣の端子のジャンパは太線で描くので、図形を足さない
  it("adds nothing for adjacent terminals", () => {
    expect(jumperMarks(project([{ from: "1", to: "2" }], [[strip("a", 100)]]), "s1", resolve)).toEqual([]);
  });

  // ja: 離れた端子は内部側の外形から1.25mm外の線と、両端の黒丸になる
  it("draws a line with two dots for distant terminals", () => {
    const marks = jumperMarks(project([{ from: "2", to: "5" }], [[strip("a", 100)]]), "s1", resolve);
    expect(lines(marks)).toEqual([[{ x: 96.25, y: row(2) }, { x: 96.25, y: row(5) }, 0.8]]);
    expect(marks.filter((m) => m.kind === "dot")).toHaveLength(2);
  });

  // ja: 範囲が重なる線は外へずれ、電線は細く、内部側が右なら右に描く
  it("shifts overlapping ranges outward, thin for wire, on the internal side", () => {
    const doc = project([{ from: "1", to: "4", kind: "wire" }, { from: "3", to: "6" }], [[strip("a", 100)]], "right");
    expect(lines(jumperMarks(doc, "s1", resolve)).map((l) => [(l[0] as { x: number }).x, l[2]])).toEqual([
      [103.75, 0.3], [105, 0.8],
    ]);
  });

  // ja: 別のシンボルの端子には、短い線と相手先の文字を両方の端子に付ける
  it("labels both ends when the partner is on another symbol", () => {
    const marks = jumperMarks(project([{ from: "2", to: "7", kind: "wire" }], [split()]), "s1", resolve);
    expect(texts(marks).map((t) => [t.text.split(" ")[0], t.end])).toEqual([["X1:7", true], ["X1:2", true]]);
    expect(lines(marks).map((l) => l[2])).toEqual([0.3, 0.3]);
  });

  // ja: 別のシートの相手はシート番号で示し、各シートは自分の側だけを描く
  it("addresses the partner on another sheet", () => {
    const [a, b] = split();
    const doc = project([{ from: "4", to: "5" }], [[a], [b]]);
    expect(texts(jumperMarks(doc, "s1", resolve)).map((t) => t.text)).toEqual([expect.stringMatching(/^X1:5 \/2\./)]);
    expect(texts(jumperMarks(doc, "s2", resolve)).map((t) => t.text)).toEqual([expect.stringMatching(/^X1:4 \/1\./)]);
  });

  // ja: 何もつながないジャンパは描かない
  it("draws nothing for jumpers that connect nothing", () => {
    const jumpers: StripJumper[] = [{ from: "1", to: "5", rejected: true }, { from: "1", text: "1-99" }, { from: "2", to: "20" }];
    expect(jumperMarks(project(jumpers, [[strip("a", 100)]]), "s1", resolve)).toEqual([]);
  });

  // ja: 1つの端子に相手が複数あるときは、1行に続けて書く
  it("lists several partners of one terminal on one line", () => {
    const doc = project([{ from: "2", to: "5" }, { from: "2", to: "6" }], [split()]);
    const of2 = texts(jumperMarks(doc, "s1", resolve))[0];
    expect(of2.text).toMatch(/^X1:5 \/1\.\w+ X1:6 \/1\.\w+$/);
  });

  // ja: 途中を通るジャンパの線の上には、相手先の黒丸を置かない
  it("keeps the partner dot off a jumper line that only passes the terminal", () => {
    const marks = jumperMarks(project([{ from: "1", to: "3" }, { from: "2", to: "6" }], [split()]), "s1", resolve);
    const dots = marks.flatMap((m) => (m.kind === "dot" && m.at.x < 100 ? [m.at] : []));
    expect(dots).toContainEqual({ x: 95, y: 97.5 });
    expect(dots).not.toContainEqual({ x: 96.25, y: 97.5 });
  });

  // ja: 端子が横に並ぶ向きでは、相手先の文字を配線に沿って書く
  it("writes the address along the wire when the terminals stand side by side", () => {
    const turned = split().map((s) => ({ ...s, rotation: 90 }));
    const marks = jumperMarks(project([{ from: "2", to: "6" }], [turned]), "s1", resolve);
    expect(texts(marks).map((t) => [t.vertical, t.end])).toEqual([[true, false], [true, false]]);
  });

  // ja: 内外を入れ替えた端子の相手先は、その端子の内部側に書く
  it("marks a swapped terminal on its own internal side", () => {
    const doc = project([{ from: "2", to: "6" }], [split()]);
    (doc.devices!.d1.content as { sides: object }).sides = { internal: "left", swapped: ["2"] };
    expect(texts(jumperMarks(doc, "s1", resolve)).map((t) => t.end)).toEqual([false, true]);
  });
});
