// 複数選択のプロパティ (画面02): 対象の種類と件数、共通の値、まとめて変えるコマンド。
import { describe, expect, it } from "vitest";
import type { Entity, Part, Project, Sheet } from "../ipc";
import { commonValue, partNoCommands, rotatable, rotationChoices, selectedEntities, targetGroups, wireCommands, type WireEntity } from "./multiProperties";
import { selectionBadge } from "./multiText";
import type { SymbolEntity } from "./symbolApply";

const symbol = (id: string, value = "", extra: Partial<SymbolEntity> = {}): SymbolEntity => ({
  kind: "symbol", id, symbol_id: "relay_coil", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: id, value, attrs: {}, ...extra,
});
const wire = (id: string, color = "red", sq = 0.75): WireEntity => ({
  kind: "wire", id, points: [], color, sq, length_m: null, part_no: null, net: null,
});
const t = (key: string, values?: Record<string, unknown>) => `${key}${values ? JSON.stringify(values) : ""}`;

describe("properties of several selected items", () => {
  // ja: 対象は部品、配線、ほかの種類の順に種類ごとにまとめ、削除された要素は数えない
  it("groups the selection by kind with parts and wires first", () => {
    const text = { kind: "text", id: "t1" } as Entity;
    const sheet = { entities: { t1: text, w1: wire("w1"), R1: symbol("R1"), R2: symbol("R2") } } as unknown as Sheet;
    const picked = selectedEntities(sheet, new Set(["t1", "w1", "R1", "R2", "gone"]));
    expect(targetGroups(picked).map((g) => [g.kind, g.entities.length])).toEqual([["symbol", 2], ["wire", 1], ["text", 1]]);
    expect(selectedEntities(null, new Set(["w1"]))).toEqual([]);
  });

  // ja: 見出しは、配線だけなら本数、1種類なら種類と個数、2種類以上なら合計の個数を書く
  it("words the heading by what is selected", () => {
    expect(selectionBadge(targetGroups([wire("a"), wire("b")]), t)).toBe('editTools.selectedWires{"n":2}');
    expect(selectionBadge(targetGroups([symbol("a"), symbol("b")]), t)).toBe('editTools.selectedKind{"kind":"editTools.kindPart","n":2}');
    expect(selectionBadge(targetGroups([symbol("a"), wire("b")]), t)).toBe('editTools.selectedMixed{"n":2}');
  });

  // ja: 値が全部同じならその値、違うときと対象が無いときは値なし (*各種*) になる
  it("finds the common value", () => {
    expect(commonValue(["a", "a"])).toBe("a");
    expect(commonValue(["a", "b"])).toBeNull();
    expect(commonValue([])).toBeNull();
    expect(commonValue([0, 0])).toBe(0);
  });

  // ja: 向きは部品、ネットラベル、盤の部品にだけ指定でき、盤の部品を含むときは0度と90度だけを選べる
  it("limits the rotation choices", () => {
    const fp = { kind: "footprint", id: "f" } as Entity;
    expect(rotatable([wire("w"), symbol("R1"), fp]).map((e) => e.id)).toEqual(["R1", "f"]);
    expect(rotationChoices(rotatable([symbol("R1")]))).toEqual([0, 90, 180, 270]);
    expect(rotationChoices(rotatable([symbol("R1"), fp]))).toEqual([0, 90]);
  });

  // ja: 線色と線径は、値が変わる配線だけを変更する
  it("updates only the wires whose colour or size changes", () => {
    const wires = [wire("a", "red"), wire("b", "black")];
    const colour = wireCommands("s1", wires, { color: "red" });
    expect(colour).toEqual([{ type: "update_entity", sheet_id: "s1", entity: { ...wires[1], color: "red" } }]);
    expect(wireCommands("s1", wires, { sq: 2 })).toHaveLength(2);
    expect(wireCommands("s1", wires, { sq: 0.75 })).toEqual([]);
  });

  // ja: 型番は対象の全部の部品に設定し、部品DBの定格も反映し、通知はあとで出す
  it("sets one part number on every part with its ratings", async () => {
    const symbols = [symbol("K1"), symbol("K2", "OLD"), symbol("K3", "SAMPLE-1")];
    const part = { part_no: "SAMPLE-1", maker: "SAMPLE", rated_current_a: 3 } as unknown as Part;
    const { commands, flush } = await partNoCommands(
      {
        find: (_, id) => symbols.find((s) => s.id === id) ?? null,
        resolve: () => undefined,
        search: async (q) => (q === "SAMPLE-1" ? [part] : []),
        project: () => ({ sheets: [] }) as unknown as Project,
        t,
      },
      "s1",
      symbols,
      "SAMPLE-1",
    );
    const values = commands.map((c) => (c.type === "update_entity" && c.entity.kind === "symbol" ? [c.entity.id, c.entity.value] : null));
    expect(values).toEqual([["K1", "SAMPLE-1"], ["K2", "SAMPLE-1"]]);
    const lines: string[] = [];
    flush((line) => lines.push(line));
    expect(lines.length).toBeGreaterThan(0);
  });
});
