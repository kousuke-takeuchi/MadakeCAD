import { describe, expect, it } from "vitest";
import type { Project } from "../ipc";
import { designation, distinctView, parseTag, plainCollisions, prefixFor, tagText } from "./deviceTag";

function sym(id: string, reference: string, device: string) {
  return { kind: "symbol", id, symbol_id: "relay_coil", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference, value: "", attrs: {}, device };
}

function project(style: "plain" | "aspects" = "plain"): Project {
  const device = (id: string, location: string) => ({ id, kind: "relay", tag: { location, product: "K1" } });
  return {
    name: "p",
    tag_style: style,
    devices: { a: device("a", "MP1"), b: device("b", "MP2") },
    sheets: [{ id: "s", entities: { s1: sym("s1", "K1", "a"), s2: sym("s2", "K1", "b") } }],
  } as unknown as Project;
}

describe("device tag", () => {
  // ja: 参照記号だけの形式では参照記号、機能と位置を付ける形式では入力した項目を付けた表示になる
  it("prints the reference alone or with the entered aspects", () => {
    const tag = { function: "A1", location: "MP1", product: "K1" };
    expect(tagText("plain", tag)).toBe("K1");
    expect(tagText("aspects", tag)).toBe("=A1+MP1-K1");
    expect(designation({ product: "PB1" })).toBe("-PB1");
  });

  // ja: 記号付きの参照記号は機能、位置、参照記号に分けて読み、記号の無い文字は参照記号にする
  it("reads a signed reference back into its parts", () => {
    expect(parseTag("aspects", "=A1+MP1-K1")).toEqual({ aspects: { function: "A1", location: "MP1" }, product: "K1" });
    expect(parseTag("aspects", "K1")).toEqual({ aspects: null, product: "K1" });
    expect(parseTag("plain", "+MP1-K1")).toEqual({ aspects: null, product: "+MP1-K1" });
  });

  // ja: 日本の慣用では電磁接触器がMC、補助リレーがCR、配線用遮断器がMCCB、表示灯がPLになる
  it("uses the Japanese letters when that prefix set is chosen", () => {
    const ids = ["contactor_3p", "relay_coil", "breaker_3p", "lamp", "resistor"];
    expect(ids.map((id) => prefixFor("japanese", id, "X"))).toEqual(["MC", "CR", "MCCB", "PL", "X"]);
    expect(prefixFor("standard", "lamp", "L")).toBe("L");
  });

  // ja: 参照記号だけでは区別できない組は、機能と位置を付けた表示で返す
  it("lists the devices that the reference alone cannot tell apart", () => {
    expect(plainCollisions(project())).toEqual([["+MP1-K1", "+MP2-K1"]]);
  });

  // ja: 区別できないデバイスがあるときだけ、参照記号の文字でまとめる処理が読む図面の参照記号を機能と位置付きにする
  it("gives split devices their full name in the view that groups by reference", () => {
    const p = project();
    const view = distinctView(p);
    expect(Object.values(view.sheets[0].entities).map((e) => (e as { reference: string }).reference)).toEqual(["+MP1-K1", "+MP2-K1"]);
    expect(Object.values(p.sheets[0].entities).map((e) => (e as { reference: string }).reference)).toEqual(["K1", "K1"]);
    const same = project("aspects");
    expect(distinctView(same)).toBe(same);
  });
});
