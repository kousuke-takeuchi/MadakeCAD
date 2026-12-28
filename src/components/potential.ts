// 電位の表示と入力の変換 (プロパティの「電位」と「電位の一覧」で共通)。

import type { Pole, PotentialDef, PotentialFact, PotentialKind, PotentialRow } from "../ipc";

type T = (key: string, values?: Record<string, unknown>) => string;

export const kindLabel = (kind: PotentialKind, t: T) => t(`potential.kind.${kind}`);

export const POLE_TEXT: Record<Pole, string> = { plus: "+", minus: "−", l: "L", l1: "L1", l2: "L2", l3: "L3", n: "N" };

/** 種類ごとに選べる極・相。 */
export function polesOf(kind: PotentialKind | ""): Pole[] {
  if (kind === "dc") return ["plus", "minus"];
  return kind === "ac" ? ["l", "l1", "l2", "l3", "n"] : [];
}

/** 「−1,234.5 V」。 */
export function voltsText(v: number): string {
  return `${v.toLocaleString("en-US", { maximumFractionDigits: 3 }).replace("-", "−")} V`;
}

/** 「直流 + 24 V」。 */
export function potentialText(p: { kind: PotentialKind; pole: Pole | null; nominal_v: number | null }, t: T): string {
  const parts = [kindLabel(p.kind, t)];
  if (p.pole) parts.push(POLE_TEXT[p.pole]);
  if (p.nominal_v !== null) parts.push(voltsText(p.nominal_v));
  return parts.join(" ");
}

/** 指定や端子がある所。「ネットラベル「P24」」「PS2 のピン L1」。 */
export function factPlace(f: PotentialFact, t: T): string {
  return t(`potential.source.${f.source}`, { name: f.name, pin: f.pin });
}

/** 供給元の参照記号。`max`を超える分は個数にまとめる。 */
export function suppliesText(supplies: string[], t: T, max = Infinity): string {
  if (!supplies.length) return t("potential.none");
  const shown = supplies.slice(0, max).join(t("potential.separator"));
  const rest = supplies.length - Math.min(max, supplies.length);
  return rest > 0 ? t("potential.moreSupplies", { list: shown, count: rest }) : shown;
}

export function netName(r: PotentialRow, t: T): string {
  if (!r.unnamed) return r.name;
  return r.first_pin ? t("potential.unnamedAt", { pin: r.first_pin }) : t("potential.unnamed");
}

/** 電位の入力欄の内容。`kind`の空は「指定しない」。 */
export interface PotentialDraft {
  kind: PotentialKind | "";
  pole: Pole | "";
  volts: string;
}

export const emptyDraft = (): PotentialDraft => ({ kind: "", pole: "", volts: "" });

/** 属性 `potential` の文字を入力欄へ。読めない指定は「指定しない」にする。 */
export function draftOf(attr: string | undefined): PotentialDraft {
  if (!attr?.trim()) return emptyDraft();
  try {
    const def = JSON.parse(attr) as PotentialDef;
    return { kind: def.kind ?? "", pole: def.pole ?? "", volts: def.nominal_v === undefined ? "" : String(def.nominal_v) };
  } catch {
    return emptyDraft();
  }
}

const hasVolts = (kind: PotentialKind | "") => kind === "dc" || kind === "ac";

function parseVolts(text: string): number {
  return Number(text.trim().replace("−", "-").replace(/,/g, ""));
}

/** 公称電圧の欄の誤り (i18nの鍵)。 */
export function voltsError(draft: PotentialDraft): string | null {
  if (!hasVolts(draft.kind) || !draft.volts.trim()) return null;
  const v = parseVolts(draft.volts);
  if (!Number.isFinite(v)) return "potential.error.number";
  return draft.kind === "ac" && v < 0 ? "potential.error.negative" : null;
}

/** 入力欄の内容を `set_potential` の値へ。null は指定の解除。種類に合わない極・相と電圧は送らない。 */
export function defOf(draft: PotentialDraft): PotentialDef | null {
  if (!draft.kind) return null;
  const def: PotentialDef = { kind: draft.kind };
  if (draft.pole && polesOf(draft.kind).includes(draft.pole)) def.pole = draft.pole;
  if (hasVolts(draft.kind) && draft.volts.trim()) def.nominal_v = parseVolts(draft.volts);
  return def;
}

export function sameDef(a: PotentialDef | null, b: PotentialDef | null): boolean {
  return a?.kind === b?.kind && a?.pole === b?.pole && a?.nominal_v === b?.nominal_v;
}
