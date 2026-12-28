import { describe, expect, it } from "vitest";
import type { SimCase, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import ja from "../locales/ja.json";
import { SUPPORTED_LOCALES } from "../i18n/locales";
import { i18n } from "../i18n";
import { attributeLabelKey, drawingValue, faultPoints, roleAttributes } from "./simCaseView";

const def = (role?: string) => ({ id: "d", pins: [{ number: "1", at: { x: 0, y: 0 } }, { number: "2", at: { x: 10, y: 0 } }], sim: role ? { role } : undefined }) as unknown as SymbolDef;
const sym = { kind: "symbol", id: "f1", symbol_id: "d", at: { x: 0, y: 10 }, rotation: 0, mirror: false, reference: "F1", value: "", attrs: {} } as unknown as SymbolInstance;
const sheet = {
  id: "s",
  entities: {
    w1: { kind: "wire", id: "w1", points: [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 20 }] },
    f1: sym,
  },
} as unknown as Sheet;
const caseWith = (faults: SimCase["faults"]): SimCase => ({ id: "c", name: "c", open_switches: [], overrides: {}, faults });

describe("simulation case view helpers", () => {
  // ja: 選んだ部品で編集できる値は役割で決まり、どの部品でもピン定格を最後に足す
  it("the editable attributes follow the part's role, always ending with the pin rating", () => {
    expect(roleAttributes(def("source"))).toEqual(["voltage", "r_int_ohm", "i_max_a", "pin_rating_a"]);
    expect(roleAttributes(def("load"))).toEqual(["current_a", "v_min", "pin_rating_a"]);
    expect(roleAttributes(def("fuse"))).toEqual(["rating_a", "pin_rating_a"]);
    expect(roleAttributes(def("converter"))).toEqual(["v_out", "eta", "i_out_a", "i_limit_a", "v_in_min", "pin_rating_a"]);
    expect(roleAttributes(def())).toEqual(["pin_rating_a"]);
    expect(roleAttributes(undefined)).toEqual(["pin_rating_a"]);
  });

  // ja: 短絡の印は電線の始点かピンの点、断線の印は電線の長さの半分の所に置き、消えた対象は飛ばす
  it("places short marks at the wire start or the pin and break marks halfway along the wire, skipping missing targets", () => {
    const pts = faultPoints(
      caseWith([
        { kind: "short", target: { wire_id: "w1" } },
        { kind: "short", target: { entity_id: "f1", pin: "2" } },
        { kind: "open", wire_id: "w1" },
        { kind: "open", wire_id: "gone" },
        { kind: "short", target: { entity_id: "f1", pin: "9" } },
      ]),
      sheet,
      () => def(),
    );
    expect(pts).toEqual([
      { kind: "short", at: { x: 0, y: 0 } },
      { kind: "short", at: { x: 10, y: 10 } },
      { kind: "open", at: { x: 10, y: 5 } },
    ]);
    expect(faultPoints(null, sheet, () => def())).toEqual([]);
  });

  // ja: 同梱の電池、ヒューズ、出力機器、リレーのコイル、LED は、役割の指定が無くても役割に合う値を編集できる
  it("offers role values for bundled symbols that carry no role", () => {
    const bundled = (id: string, category: string) => ({ id, category, pins: [] }) as unknown as SymbolDef;
    expect(roleAttributes(bundled("battery", "power"))).toEqual(["voltage", "r_int_ohm", "i_max_a", "pin_rating_a"]);
    expect(roleAttributes(bundled("fuse", "protection"))).toEqual(["rating_a", "pin_rating_a"]);
    for (const d of [bundled("lamp", "output"), bundled("relay_coil", "relay"), bundled("led", "output")]) {
      expect(roleAttributes(d), d.id).toEqual(["current_a", "v_min", "pin_rating_a"]);
    }
    expect(roleAttributes(bundled("switch_spst", "switch"))).toEqual(["pin_rating_a"]);
  });

  // ja: シンボルに役割の指定があれば、id や分類より指定を使う
  it("prefers the role of the definition over the id and category", () => {
    const d = { id: "battery", category: "output", pins: [], sim: { role: "none" } } as unknown as SymbolDef;
    expect(roleAttributes(d)).toEqual(["pin_rating_a"]);
  });
});

describe("the value of the drawing beside a case value", () => {
  // ja: 計算ケースの「図面の値」は、計算と同じ順に、属性、入力値、部品DBの値から読む
  it("reads the attribute, then the entered value, then the part value", () => {
    const attrs = { part_ratings: '{"rated_a":5}' };
    expect(drawingValue({ ...attrs, current_a: "2" }, { rated_a: 3 }, "current_a")).toBe("2");
    expect(drawingValue({ ...attrs, current_a: " " }, { rated_a: 3 }, "current_a")).toBe("3");
    expect(drawingValue(attrs, undefined, "rating_a")).toBe("5");
    expect(drawingValue({}, { nominal_v: 24 }, "voltage")).toBe("24");
    expect(drawingValue({ part_ratings: "x" }, undefined, "current_a")).toBeNull();
  });
});

describe("roles of the tutorial symbols", () => {
  const of = (id: string, category: string) => roleAttributes({ id, category, pins: [] } as unknown as SymbolDef);

  // ja: タイマのコイルと電磁弁は負荷、6端子の電動機は計算しないので負荷の値を編集しない
  it("treats a timer coil and a valve as loads and leaves the six-terminal motor out", () => {
    expect(of("timer_on_coil", "relay")).toContain("current_a");
    expect(of("solenoid_valve", "output")).toContain("current_a");
    expect(of("motor_3ph_6t", "output")).toEqual(["pin_rating_a"]);
  });

  // ja: 値の欄は、属性の名前ではなくプロパティパネルと同じ項目名を、どの言語でも表示する
  it("names every editable value as the property panel does, in every language", () => {
    const part = (id: string) => ({ id, category: "relay", sim: undefined }) as unknown as SymbolDef;
    expect(attributeLabelKey(part("relay_coil"), "current_a")).toBe("electrical.field.coil_a");
    expect(attributeLabelKey(part("lamp"), "current_a")).toBe("electrical.field.rated_a");
    expect(attributeLabelKey(part("battery"), "voltage")).toBe("electrical.field.nominal_v");
    expect(attributeLabelKey(part("fuse"), "rating_a")).toBe("electrical.field.rated_a");
    expect(ja.electrical.field.v_min).toBe("最低動作電圧");
    const attrs = ["voltage", "r_int_ohm", "i_max_a", "current_a", "v_min", "rating_a", "v_out", "eta", "i_out_a", "i_limit_a", "v_in_min", "pin_rating_a"];
    for (const locale of SUPPORTED_LOCALES) {
      for (const attr of attrs) {
        expect(i18n.global.te(attributeLabelKey(part("d"), attr), locale), `${locale} ${attr}`).toBe(true);
      }
    }
  });
});
