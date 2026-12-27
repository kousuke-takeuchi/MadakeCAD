// 線番の状態の一括変更と右クリックメニュー (画面33) の仕様テスト。
import { describe, expect, it } from "vitest";
import { numbersToChange, otherSheetNames, wireMenuItems, type StateChange } from "./wireNumberStates";
import type { Patch, Project, Sheet, Wire, WireNumberEntry } from "../ipc";

const entry = (id: string, text: string, state: WireNumberEntry["state"]): WireNumberEntry => ({ id, text, state, seq: 1 });
const wire = (id: string, number?: string) => ({ id, kind: "wire", points: [], color: "black", sq: 0.75, number }) as unknown as Wire;
const sheet = (id: string, wires: Wire[], extra: object = {}) => ({ id, entities: Object.fromEntries(wires.map((w) => [w.id, w])), ...extra });

const project = {
  sheets: [
    sheet("s1", [wire("a", "n1"), wire("b", "n1"), wire("c", "n2"), wire("d", "n3"), wire("e")]),
    sheet("s2", [wire("f", "n4")]),
    sheet("v", [wire("g", "n5")], { variant_of: "s1" }),
  ],
  wire_numbers: {
    n1: entry("n1", "1", "manual"),
    n2: entry("n2", "P24", "manual"),
    n3: entry("n3", "3", "issued"),
    n4: entry("n4", "4", "manual"),
    n5: entry("n5", "5", "manual"),
  },
} as unknown as Project;

const change = (over: Partial<StateChange> = {}): StateChange => ({
  sheetId: null,
  wireIds: null,
  from: { auto: false, manual: true, issued: false },
  digitsOnly: true,
  to: "auto",
  ...over,
});

describe("otherSheetNames", () => {
  // ja: 線番の変更が続きのシートにも及んだときは、そのシートの名前を順に返し、編集したシートは含めない
  it("names the other sheets whose wires an edit changed, in sheet order", () => {
    const sheets = [{ id: "s1", name: "A" }, { id: "s2", name: "B" }, { id: "s3", name: "C" }] as Sheet[];
    const op = (sheet_id: string, id: string) => ({ op: "entity_upserted", sheet_id, entity: wire(id) });
    const patch = { revision: 2, ops: [op("s3", "x"), op("s1", "a"), op("s2", "f"), op("s2", "h")] } as unknown as Patch;
    expect(otherSheetNames(patch, sheets, "s1")).toEqual(["B", "C"]);
  });
});

describe("numbersToChange", () => {
  // ja: プロジェクト全体では、整えの複製を除くシートの、指定した状態の数字の線番を1つずつ対象にする
  it("picks each digit number of the chosen state once across the project, without variant sheets", () => {
    expect(numbersToChange(project, change())).toEqual(["n1", "n4"]);
  });

  // ja: 「数字だけの線番に限る」を外すと、文字を含む線番も対象にする
  it("includes numbers with letters when the digit filter is off", () => {
    expect(numbersToChange(project, change({ digitsOnly: false }))).toEqual(["n1", "n2", "n4"]);
  });

  // ja: 対象を現在のシートや選んだ配線にすると、その配線の線番だけになる
  it("narrows to the sheet or to the chosen wires", () => {
    expect(numbersToChange(project, change({ sheetId: "s2" }))).toEqual(["n4"]);
    expect(numbersToChange(project, change({ sheetId: "s1", wireIds: ["a"] }))).toEqual(["n1"]);
  });

  // ja: 変更後と同じ状態の線番は数えない
  it("does not count numbers already in the target state", () => {
    expect(numbersToChange(project, change({ from: { auto: false, manual: true, issued: true }, to: "issued" }))).toEqual(["n1", "n4"]);
  });

  // ja: 接続ごとの線番は、プロジェクト、シート、選んだ配線のどの対象でも含める
  it("includes the numbers of connections for the project, a sheet and chosen wires", () => {
    const key = (entity: string) => ({ a: { entity, pin: "1" }, b: { entity: "other", pin: "1" } });
    const numbered = {
      ...project,
      wire_numbers: { ...project.wire_numbers, n6: entry("n6", "6", "manual"), n7: entry("n7", "7", "manual") },
      connection_data: [
        { key: key("e"), data: { number: "n6" } },
        { key: key("f"), data: { number: "n7" } },
        { key: key("f"), data: { length_m: 1 } },
      ],
    } as unknown as Project;
    const groups = [{ number: "6", number_id: "n6", wire_ids: ["e"], borrowing_wire_ids: [], segment: [] }];
    expect(numbersToChange(numbered, change())).toEqual(["n1", "n4", "n6", "n7"]);
    expect(numbersToChange(numbered, change({ sheetId: "s2" }))).toEqual(["n4", "n7"]);
    expect(numbersToChange(numbered, change({ sheetId: "s1", wireIds: ["e"] }), groups)).toEqual(["n6"]);
  });
});

describe("wireMenuItems", () => {
  const items = (wires: Wire[]) => Object.fromEntries(wireMenuItems(project, wires).map((i) => [i.kind, i]));

  // ja: 接続ごとの線番を持つ配線でも、「線番を確定する」を使える
  it("lets the number of a connection be fixed from its wire", () => {
    const groups = [{ number: "4", number_id: "n4", wire_ids: ["e"], borrowing_wire_ids: [], segment: [] }];
    const fix = (list: typeof groups) => wireMenuItems(project, [wire("e")], list).find((i) => i.kind === "fix");
    expect(fix(groups)).toMatchObject({ disabled: false, ids: ["n4"] });
    expect(fix([])).toMatchObject({ disabled: true });
  });

  // ja: 「接続順の編集」は配線を1本だけ選んでいるときに使える
  it("offers to edit the connections for one selected wire only", () => {
    expect(items([wire("a", "n1")]).connections.disabled).toBe(false);
    expect(items([wire("a", "n1"), wire("c", "n2")]).connections.disabled).toBe(true);
  });

  // ja: 確定していない線番には「線番を確定」が使え、「線番の確定を解除」は使えない
  it("offers to issue a number that is not issued, not to release it", () => {
    const menu = items([wire("a", "n1")]);
    expect([menu.edit.disabled, menu.fix.disabled, menu.unfix.disabled]).toEqual([false, false, true]);
    expect(menu.fix.ids).toEqual(["n1"]);
  });

  // ja: 確定した線番を含む複数選択では解除が使え、番号の打ち替えは使えない
  it("offers release for issued numbers and no single edit for several wires", () => {
    const menu = items([wire("a", "n1"), wire("d", "n3")]);
    expect([menu.edit.disabled, menu.fix.disabled, menu.unfix.disabled]).toEqual([true, false, false]);
    expect(menu.unfix.ids).toEqual(["n3"]);
  });

  // ja: 番号の無い配線では、状態の操作は使えず、自動採番は使える
  it("disables the state items for an unnumbered wire", () => {
    const menu = items([wire("e")]);
    expect([menu.fix.disabled, menu.unfix.disabled, menu.auto.disabled]).toEqual([true, true, false]);
  });
});
