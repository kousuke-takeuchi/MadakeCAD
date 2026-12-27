// ケーブルの芯の選択と、部品の芯の表の適用 (設計 2026-12-25-connection-model-design.md の段階6)。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ipc, type Cable, type ConnectionInfo, type Device, type Project } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { applyCableEdit, coreChangeCommand, coreChoices, coresOverflow, spareCores } from "./cableCores";

const cable = (id: string, cores: Cable["cores"]): Cable & { kind: "cable" } => ({
  kind: "cable",
  id,
  reference: "W1",
  part_no: "",
  core_count: 3,
  sq: 0.75,
  points: [],
  cores,
  shield: null,
  length_m: null,
  device: "d",
});

const row = (core: string, wire: string, color = "black") => ({ core, color, wire });

const project = (content?: Device["content"]): Project =>
  ({
    sheets: [
      { id: "s1", name: "1", entities: { a: cable("a", [row("1", "w1"), row("2", "w2", "white")]) } },
      { id: "s2", name: "2", entities: { b: cable("b", [row("3", "w3", "red")]) } },
    ],
    devices: { d: { id: "d", tag: { product: "W1" }, kind: "cable", content } },
  }) as unknown as Project;

const connections = [{ cores: ["W1/1"], to: "X1:3" }] as unknown as ConnectionInfo[];

describe("cable core selection", () => {
  // ja: 選択肢はケーブルの芯で、使用中の芯には接続先が付き、選んだ配線の芯は現在の芯になる
  it("lists the cores with where each used one goes", () => {
    const found = coreChoices(project(), "s1", "w2", connections);
    expect(found?.current).toBe("2");
    expect(found?.choices.map((c) => [c.key, c.used, c.usedBy])).toEqual([
      ["1", true, "X1:3"],
      ["2", false, ""],
      ["3", true, ""],
    ]);
  });

  // ja: 芯の表があるケーブルは、表の芯と線色を選択肢にする
  it("takes the choices from the core table", () => {
    const table: Device["content"] = {
      type: "cable",
      core_count: 4,
      defined: true,
      cores: [{ key: "1" }, { key: "2" }, { key: "3" }, { key: "4", color: "green" }],
    };
    expect(coreChoices(project(table), "s1", "w2", [])?.choices[3]).toEqual({
      key: "4",
      color: "green",
      used: false,
      usedBy: "",
    });
  });

  // ja: 芯を選び直すと、その行の芯の呼びと表の線色だけを変えるコマンドになる
  it("renames the core row of the wire", () => {
    const found = coreChoices(project(), "s1", "w2", [])!;
    const command = coreChangeCommand(found, { key: "3", color: "red", used: false, usedBy: "" });
    expect(command).toMatchObject({ type: "update_entity", sheet_id: "s1" });
    expect((command as { entity: Cable }).entity.cores).toEqual([row("1", "w1"), { core: "3", color: "red", wire: "w2" }]);
  });

  // ja: 空きの芯の数は、ドレイン線を芯数に含めずに数える
  it("does not count the drain core as a used core", () => {
    const shielded = { ...cable("a", [row("1", "w1"), row("SH", "w9")]), shield: { grounded: true, drain_core: "SH" } };
    expect(spareCores(null, shielded)).toEqual(["2", "3"]);
    expect(coresOverflow({ ...shielded, core_count: 1 })).toBe(false);
    expect(coresOverflow({ ...shielded, core_count: 0 })).toBe(true);
  });

  // ja: ほかの図で使っている芯は、空きの芯に数えない
  it("does not list cores used by the other drawings as spare", () => {
    const p = project();
    const a = p.sheets[0].entities.a as unknown as Parameters<typeof spareCores>[1];
    expect(spareCores(p, a)).toEqual([]);
    expect(spareCores(p, { ...a, core_count: 5 })).toEqual(["4", "5"]);
  });

  // ja: 芯の表があるケーブルの空きの芯は、表の呼び名で示す
  it("names the spare cores by the core table", () => {
    const table: Device["content"] = { type: "cable", core_count: 4, defined: true, cores: [{ key: "1" }, { key: "2" }, { key: "3" }, { key: "PE" }] };
    const p = project(table);
    const a = p.sheets[0].entities.a as unknown as Parameters<typeof spareCores>[1];
    expect(spareCores(p, a)).toEqual(["PE"]);
  });
});

describe("applying a cable edit", () => {
  const before = cable("a", []);
  const command = { type: "update_entity" as const, sheet_id: "s1", entity: { ...before, part_no: "SAMPLE-CBL" } };

  beforeEach(() => setActivePinia(createPinia()));

  // ja: 型番を変え、その部品に芯の表があると、型番の変更と芯の表の設定を1回の編集にする
  it("sets the core table of a new part in the same edit", async () => {
    vi.spyOn(ipc, "getPart").mockResolvedValue({ part_no: "SAMPLE-CBL", cable_cores: [{ key: "1" }] } as never);
    const store = useDocumentStore();
    const batch = vi.spyOn(store, "executeBatch").mockResolvedValue(null);
    await applyCableEdit(store, before, command);
    expect(batch).toHaveBeenCalledWith([command, { type: "set_cable_cores", cable: "a", cores: [{ key: "1" }] }]);
  });

  // ja: 芯の表の無い部品の型番は、型番の変更だけになる
  it("only changes the part number of a part without a core table", async () => {
    vi.spyOn(ipc, "getPart").mockResolvedValue(null);
    const store = useDocumentStore();
    const execute = vi.spyOn(store, "execute").mockResolvedValue(null as never);
    await applyCableEdit(store, before, command);
    expect(execute).toHaveBeenCalledWith(command);
  });
});
