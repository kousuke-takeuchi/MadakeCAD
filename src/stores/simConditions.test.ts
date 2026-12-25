import { describe, it, expect } from "vitest";
import { parseSimCondition } from "./simConditions";

describe("simulation condition input", () => {
  // ja: 「参照記号.属性=値」は部品の属性の置き換えとして読む (空白は無視)
  it("reads REF.ATTR=VALUE as an attribute override, ignoring spaces", () => {
    expect(parseSimCondition("M1.current_a=40")).toEqual({ kind: "set", reference: "M1", attr: "current_a", value: "40" });
    expect(parseSimCondition("  M1 . current_a = 40 ")).toEqual({ kind: "set", reference: "M1", attr: "current_a", value: "40" });
  });

  // ja: 「短絡 ネット名」と「short ネット名」はネットの短絡として読む
  it("reads 短絡 NET and short NET as a short of that net", () => {
    expect(parseSimCondition("短絡 P24")).toEqual({ kind: "short", net: "P24" });
    expect(parseSimCondition("short N048")).toEqual({ kind: "short", net: "N048" });
  });

  // ja: どちらの形でもない入力 (値の無い置き換え・ネット名の無い短絡・ただの文字) は読めないと返す
  it("refuses input that is neither form", () => {
    for (const bad of ["", "M1=40", "M1.current_a", "M1.current_a=", "短絡", "short", "hello"]) {
      expect(parseSimCondition(bad), bad).toEqual({ kind: "error" });
    }
  });

  // ja: 大文字の SHORT、全角の空白、日本語入力の全角の ． ＝ も読める。値には空白や = を含められる
  it("accepts upper-case SHORT, full-width spaces and full-width punctuation, and values with spaces or =", () => {
    expect(parseSimCondition("SHORT P24")).toEqual({ kind: "short", net: "P24" });
    expect(parseSimCondition("短絡　P24")).toEqual({ kind: "short", net: "P24" });
    expect(parseSimCondition("Ｍ１．current_a＝４０")).toEqual({ kind: "set", reference: "M1", attr: "current_a", value: "40" });
    expect(parseSimCondition("M1.note=a = b")).toEqual({ kind: "set", reference: "M1", attr: "note", value: "a = b" });
  });

  // ja: 短絡のネット名の後ろに余計な語があれば読めないと返す
  it("refuses a short with extra words after the net name", () => {
    expect(parseSimCondition("短絡 P24 extra")).toEqual({ kind: "error" });
  });

  // ja: 「操作 K1」と「operate K1」は、部品を操作した状態にする条件として読む (カンマで複数指定できる)
  it("reads 操作 REF and operate REF as operated devices, several separated by commas", () => {
    expect(parseSimCondition("操作 K1")).toEqual({ kind: "operate", references: ["K1"] });
    expect(parseSimCondition("Operate K1, K2")).toEqual({ kind: "operate", references: ["K1", "K2"] });
    expect(parseSimCondition("操作　Ｋ１、Ｋ２，Ｋ３")).toEqual({ kind: "operate", references: ["K1", "K2", "K3"] });
  });

  // ja: 「開路 SW1」と「open SW1」は、部品を開路にする条件として読む
  it("reads 開路 REF and open REF as opened switches", () => {
    expect(parseSimCondition("開路 SW1")).toEqual({ kind: "open_switch", references: ["SW1"] });
    expect(parseSimCondition("open SW1,SW2")).toEqual({ kind: "open_switch", references: ["SW1", "SW2"] });
  });

  // ja: 参照記号が無い、空の区切りがある、空白で並べた入力は読めないと返す
  it("refuses operate or open without a proper reference list", () => {
    for (const bad of ["操作", "開路 ", "操作 K1,", "開路 ,SW1", "操作 K1 K2"]) {
      expect(parseSimCondition(bad), bad).toEqual({ kind: "error" });
    }
  });
});
