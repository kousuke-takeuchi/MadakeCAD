import { describe, expect, it } from "vitest";
import type { Project } from "../ipc";
import type { SymbolDef, SymbolInstance } from "../ipc";
import { coreEndPin } from "./cable";
import { designation, distinctView, parseTag, plainCollisions, prefixFor, shownReference, tagText } from "./deviceTag";
import { mateLinks } from "./mate";
import { deviceDescriptions } from "./panelMarks";
import { simMenuItems } from "./simMenu";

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

  // ja: 日本の慣用ではタイマがTLR、サーマルリレーがTHRになり、電磁弁はどちらもSV
  it("uses TLR and THR for timers and thermal relays in the Japanese set", () => {
    const ids = ["timer_on_coil", "timer_off_contact_co", "thermal_overload_3p", "thermal_overload_contact_no", "solenoid_valve"];
    expect(ids.map((id) => prefixFor("japanese", id, "SV"))).toEqual(["TLR", "TLR", "THR", "THR", "SV"]);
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

  // ja: 計算ケースの右クリックメニューは、同じ参照記号の2台のうち、右クリックした1台だけを指す
  it("operates only the clicked one of two parts with the same reference", () => {
    const p = project();
    const def = { id: "relay_contact_no", category: "relay", pins: [], sim: null } as unknown as SymbolDef;
    const items = (style: Project) => simMenuItems("s2", style.sheets[0], () => def, { x: 0, y: 0 }, null, style);
    expect(items(p)).toContainEqual({ kind: "operate", reference: "+MP2-K1" });
    p.devices!.b.tag.product = "K2";
    expect(items(p)).toContainEqual({ kind: "operate", reference: "K1" });
  });

  // ja: ケーブルの芯の行き先は、同じ参照記号の部品が2つあると位置を付けて示す
  it("names the end of a cable core by its location when the reference is shared", () => {
    const p = project();
    const end = { kind: "pin", part: "s2", pin: "1" } as const;
    expect(coreEndPin(p.sheets[0], end, p)).toBe("+MP2-K1.1");
    expect(shownReference(null, { reference: "K1", device: "a" })).toBe("K1");
  });

  // ja: 盤の銘板の説明は、同じ参照記号でも位置ごとの部品の説明になる
  it("keeps the panel descriptions of two parts with one reference apart", () => {
    const p = project();
    const symbols = p.sheets[0].entities as unknown as Record<string, SymbolInstance>;
    symbols.s1.attrs = { function_label: "start" };
    symbols.s2.attrs = { function_label: "stop" };
    expect([...deviceDescriptions(p)]).toEqual([["+MP1-K1", "start"], ["+MP2-K1", "stop"]]);
  });

  // ja: 参照記号が同じで位置の違うコネクタが2つあっても、嵌合の破線は指定した位置の相手へ引く
  it("draws the mating line to the partner at the named location", () => {
    const p = project();
    const symbols = p.sheets[0].entities as unknown as Record<string, SymbolInstance>;
    for (const s of Object.values(symbols)) s.symbol_id = "connector_plug";
    symbols.s3 = { ...sym("s3", "CN9", "c"), symbol_id: "connector_socket", attrs: { mates_with: "+MP2-K1" } } as unknown as SymbolInstance;
    const def = { id: "x", pins: [], primitives: [] } as unknown as SymbolDef;
    const defs = new Map([["connector_plug", def], ["connector_socket", def]]);
    expect(mateLinks(p, defs)).toEqual([{ sheetId: "s", a: "s2", b: "s3" }]);
  });
});
