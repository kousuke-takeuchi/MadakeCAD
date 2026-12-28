// 電位の表示と入力の仕様。
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import { defOf, draftOf, potentialText, sameDef, suppliesText, voltsError, voltsText } from "./potential";

const t = i18n.global.t as unknown as (key: string, values?: Record<string, unknown>) => string;
const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

describe("potential text", () => {
  // ja: 電圧は3桁区切りと「−」で表示する
  it("writes volts with thousands separators and a real minus sign", () => {
    expect(voltsText(-1234.5)).toBe("−1,234.5 V");
    expect(voltsText(0)).toBe("0 V");
  });

  // ja: 電位は種類、極・相、公称電圧の順に表示し、ない項目は省く
  it("joins the kind, pole and voltage, leaving out what is missing", () => {
    expect(potentialText({ kind: "dc", pole: "plus", nominal_v: 24 }, t)).toBe("直流 + 24 V");
    expect(potentialText({ kind: "pe", pole: null, nominal_v: null }, t)).toBe("保護接地");
  });

  // ja: 供給元が多いときは、3つまで表示して残りを個数にする
  it("shortens a long list of supplies", () => {
    expect(suppliesText(["PS1", "PS2", "PS3", "PS4", "PS5"], t, 3)).toBe("PS1、PS2、PS3、ほか 2 個");
    expect(suppliesText(["PS1"], t, 3)).toBe("PS1");
    expect(suppliesText([], t)).toBe("なし");
  });
});

describe("potential input", () => {
  // ja: 交流の負の電圧と数値でない入力は誤りにし、直流の負の電圧と空欄は受け付ける
  it("rejects a negative AC voltage and text that is not a number", () => {
    expect(voltsError({ kind: "ac", pole: "l2", volts: "-200" })).toBe("potential.error.negative");
    expect(voltsError({ kind: "dc", pole: "", volts: "abc" })).toBe("potential.error.number");
    expect(voltsError({ kind: "dc", pole: "", volts: "-24" })).toBeNull();
    expect(voltsError({ kind: "ac", pole: "", volts: " " })).toBeNull();
    expect(voltsError({ kind: "pe", pole: "", volts: "abc" })).toBeNull();
  });

  // ja: カンマは3桁区切りだけを受け付け、小数点のつもりの「24,5」は245にせず誤りにする
  it("takes a comma only as a thousands separator, so 24,5 is an error and not 245", () => {
    const volts = (text: string) => ({ kind: "dc", pole: "", volts: text }) as const;
    for (const wrong of ["24,5", "1,00", ",100", "0x10", "1e3", "-", "."]) expect(voltsError(volts(wrong))).toBe("potential.error.number");
    for (const [text, v] of [["1,234.5", 1234.5], ["−24", -24], ["24.0", 24], [".5", 0.5], ["+12", 12]] as const) {
      expect(voltsError(volts(text))).toBeNull();
      expect(defOf(volts(text))?.nominal_v).toBe(v);
    }
  });

  // ja: 「指定しない」は指定の解除になり、種類に合わない極・相と電圧は送らない
  it("turns the fields into the value to set, dropping what the kind does not take", () => {
    expect(defOf({ kind: "", pole: "plus", volts: "24" })).toBeNull();
    expect(defOf({ kind: "pe", pole: "plus", volts: "24" })).toEqual({ kind: "pe" });
    expect(defOf({ kind: "ac", pole: "plus", volts: "1,000" })).toEqual({ kind: "ac", nominal_v: 1000 });
    expect(defOf({ kind: "dc", pole: "minus", volts: "0" })).toEqual({ kind: "dc", pole: "minus", nominal_v: 0 });
  });

  // ja: 保存した指定は入力欄に戻り、読めない指定は「指定しない」にする
  it("reads a stored value back, and treats an unreadable one as not specified", () => {
    const draft = draftOf('{"kind":"dc","nominal_v":24.0,"pole":"plus"}');
    expect(draft).toEqual({ kind: "dc", pole: "plus", volts: "24" });
    expect(sameDef(defOf(draft), { kind: "dc", nominal_v: 24, pole: "plus" })).toBe(true);
    expect(draftOf("{").kind).toBe("");
    expect(draftOf(undefined).kind).toBe("");
  });
});
