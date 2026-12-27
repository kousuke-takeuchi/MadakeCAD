// 検証・シミュレーションの指摘を文章で見せる仕様。
import { describe, expect, it } from "vitest";

import de from "../locales/de.json";
import es from "../locales/es.json";
import fr from "../locales/fr.json";
import zh from "../locales/zh.json";
import en from "../locales/en.json";
import ja from "../locales/ja.json";
import { DIAGNOSTIC_CODES, diagnosticTitle, severityMark } from "./diagnosticText";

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

  // ja: 知らない重さには中立の印を付ける。
  it("marks an unknown severity with a neutral mark", () => {
    expect(severityMark("not_evaluated")).toBe("•");
    expect(severityMark("warning")).toBe("⚠");
  });

  // ja: 検証とシミュレーションが出す指摘には、すべての言語で見出しがある。
  it("has a title in every language for each code the check and the simulation can report", () => {
    const list = (prefix: string, names: string) => names.split(" ").map((c) => prefix + c);
    const codes = [
      ...list("conn.", "attribute_conflict data_orphaned sequence_stale terminal_many_wires terminal_overfilled"),
      ...list("elec.", "solve_failed not_evaluated assumptions approximate_mode unreadable_value not_judged wire_unchecked voltage_drop_unevaluated voltage_drop_unevaluated_load load_not_energized device_excluded exclusive_contacts no_current_attr unreachable_load wire_ampacity fuse_rating voltage_drop"),
      ...list("device.", "function_unassigned generated_terminals invalid_function_template"),
      ...list("erc.", "pin_on_wire"),
      ...list("strip.", "jumper_unknown_terminal"),
      ...list("terminal.", "accessory_invalid jumper_invalid unconnected"),
      ...list("wireno.", "duplicate_text net_has_two shared_by_nets"),
      ...list("sim.", "unreadable_value not_judged wire_unchecked contacts_unstable fuse_rating pin_rating source_overload converter_overload load_voltage wire_ampacity"),
    ];
    for (const dict of [ja, en, de, es, fr, zh]) {
      const t = lookup(dict);
      for (const code of codes) {
        expect(DIAGNOSTIC_CODES as readonly string[]).toContain(code);
        expect(diagnosticTitle(code, t), code).not.toBe("");
      }
    }
  });
});
