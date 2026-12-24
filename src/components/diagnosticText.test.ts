// 検証・シミュレーションの指摘を文章で見せる仕様。
import { describe, expect, it } from "vitest";

import en from "../locales/en.json";
import ja from "../locales/ja.json";
import { DIAGNOSTIC_CODES, diagnosticTitle, severityMark, severityOf } from "./diagnosticText";

function lookup(dict: unknown): (key: string) => string {
  return (key: string) => {
    let node: unknown = dict;
    for (const part of key.split(".")) node = (node as Record<string, unknown> | undefined)?.[part];
    return typeof node === "string" ? node : "";
  };
}

describe("diagnostic titles", () => {
  // ja: 知っている指摘コードには、すべて英語と日本語の文がある。
  it("has an English and a Japanese sentence for every known code", () => {
    for (const dict of [en, ja]) {
      const t = lookup(dict);
      for (const code of DIAGNOSTIC_CODES) {
        const title = diagnosticTitle(code, t);
        expect(title, code).not.toBe("");
        expect(title, code).not.toContain(code);
      }
    }
  });

  // ja: 知らないコードには汎用の文を出す。
  it("shows the generic sentence for an unknown code", () => {
    const t = lookup(ja);
    expect(diagnosticTitle("erc.brand_new", t)).toBe(t("verification.unknownCode"));
    expect(diagnosticTitle("erc.brand_new", t)).not.toBe("");
  });

  // ja: 内部コードそのものを画面の文として返すことはない。
  it("never returns the raw code", () => {
    const identity = (key: string) => key;
    expect(diagnosticTitle("sim.brand_new", identity)).not.toContain("brand_new");
  });

  // ja: 知らない重さは「情報」として扱う。
  it("treats an unknown severity as info", () => {
    expect(severityOf("not_evaluated")).toBe("info");
    expect(severityOf("error")).toBe("error");
  });

  // ja: 知らない重さには中立の印を付ける。
  it("marks an unknown severity with a neutral mark", () => {
    expect(severityMark("not_evaluated")).toBe("•");
    expect(severityMark("warning")).toBe("⚠");
  });
});
