import { describe, expect, it } from "vitest";
import type { Device, Project, Sheet } from "../ipc";
import { aspectCommands, invalidAspect, referenceState, selectedDevices } from "./deviceReference";

function sym(id: string, device: string, reference = "K1") {
  return { kind: "symbol" as const, id, symbol_id: "relay_coil", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference, value: "", attrs: {}, device };
}

const devices: Record<string, Device> = {
  a: { id: "a", kind: "relay", tag: { location: "MP1", product: "K1" } },
  b: { id: "b", kind: "relay", tag: { location: "MP2", product: "K1" } },
};
const sheet = { id: "s", entities: { s1: sym("s1", "a"), s2: sym("s2", "b"), w: { kind: "wire", id: "w" } } } as unknown as Sheet;
const project = { name: "p", devices, sheets: [sheet] } as unknown as Project;

describe("device aspects", () => {
  // ja: 同じ参照記号は位置が違えば使え、同じ位置にすると重複の名前を知らせる
  it("reports a duplicate only for the same function, location and reference", () => {
    const entity = sym("s2", "b");
    expect(referenceState(project, entity, "K1", "all", { function: "", location: "MP2" }).error).toBeNull();
    expect(referenceState(project, entity, "K1", "all", { function: "", location: "MP1" }).error).toEqual({
      key: "deviceAspects.duplicate",
      values: { name: "+MP1-K1" },
    });
  });

  // ja: 機能と位置に =、+、- は入力できない
  it("rejects the signs in function and location", () => {
    expect(["A1", "A-1", "=A", "MP+1"].map(invalidAspect)).toEqual([false, true, true, true]);
  });

  // ja: 複数選択では部品のシンボルを数え、ケーブルや配線を除いたデバイスに、入力した欄だけを適用する
  it("applies only the filled fields to the devices of the selected parts", () => {
    const picked = selectedDevices(project, sheet, new Set(["s1", "s2", "w"]));
    expect([picked.symbols, picked.devices.map((d) => d.id)]).toEqual([2, ["a", "b"]]);
    expect(aspectCommands(picked.devices, { function: " A1 ", location: "" })).toEqual([
      { type: "update_device", id: "a", tag: { location: "MP1", product: "K1", function: "A1" } },
      { type: "update_device", id: "b", tag: { location: "MP2", product: "K1", function: "A1" } },
    ]);
    expect(aspectCommands(picked.devices, { function: "", location: "MP1" }).map((c) => (c as { id: string }).id)).toEqual(["b"]);
  });
});
