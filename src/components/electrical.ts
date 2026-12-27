// プロパティの「電気特性」(画面34) の、表示内容と送るコマンドの組み立て。

import type { Command, ElectricalField, ElectricalView, Part, RatingValue } from "../ipc";

/** 入力中の文字 (項目名 → 文字)。入力していない項目は持たない。 */
export type Drafts = Record<string, string>;

type Translate = (key: string, values?: Record<string, unknown>) => string;

/** 単位を持つ項目の、基本の単位と、エラーの例に使う数。 */
const UNITS: Record<string, [string, string]> = {
  rated_v: ["V", "24"],
  v_min: ["V", "20"],
  coil_v: ["V", "24"],
  nominal_v: ["V", "200"],
  v_out: ["V", "24"],
  v_in_min: ["V", "100"],
  v_in_max: ["V", "240"],
  primary_v: ["V", "200"],
  secondary_v: ["V", "100"],
  rated_a: ["A", "20"],
  coil_a: ["A", "0.04"],
  contact_a: ["A", "5"],
  i_max_a: ["A", "10"],
  i_out_a: ["A", "5"],
  i_limit_a: ["A", "6"],
  rated_w: ["W", "750"],
  rated_va: ["VA", "500"],
  frequency_hz: ["Hz", "60"],
  breaking_ka: ["kA", "2.5"],
  short_circuit_ka: ["kA", "5"],
  resistance_ohm: ["Ω", "100"],
  r_int_ohm: ["Ω", "0.1"],
  pickup_ratio: ["%", "85"],
  impedance_pct: ["%", "4"],
};

export function fieldLabel(field: string, t: Translate): string {
  return t(`electrical.field.${field}`);
}

/** 入力欄に表示する文字 (入力中ならその文字)。 */
export function shownText(field: ElectricalField, drafts: Drafts): string {
  return drafts[field.field] ?? field.text;
}

/** 値がないときの欄の文字。 */
export function placeholderKey(field: ElectricalField): string {
  return field.mixed ? "electrical.mixed" : "electrical.none";
}

export type Badge = { key: string; tone: "info" | "off" | "warn" | "muted" };

/** 値の出所の印。複数の部品を選んだときは表示しない。 */
export function badgeOf(field: ElectricalField, count: number): Badge | null {
  if (count > 1) return null;
  const tone = ({ part: "info", input: "off", unset: "warn", default: "muted" } as const)[field.source];
  return { key: `electrical.source.${field.source}`, tone };
}

/** 入力中の文字が読めない理由の文。 */
export function errorText(view: ElectricalView, field: ElectricalField, t: Translate): string | null {
  if (!field.error) return null;
  const label = fieldLabel(field.field, t);
  if (field.error === "range") return t("electrical.error.range", { label });
  const unit = UNITS[field.field];
  if (!unit) return t("electrical.error.number", { label });
  const [symbol, sample] = unit;
  const example = `${sample} ${symbol}`;
  if (field.error === "unit") return t("electrical.error.unit", { label, unit: symbol, example, number: sample });
  const poles = view.role === "protective" && field.field === "rated_a" ? t("electrical.error.poles") : "";
  return t("electrical.error.format", { label, example }) + poles;
}

export type Hint = { tone: "muted" | "warn" | "err"; text: string; revert?: boolean };

/** 項目の下に表示する補足。 */
export function fieldHints(view: ElectricalView, field: ElectricalField, t: Translate): Hint[] {
  const error = errorText(view, field, t);
  if (error) return [{ tone: "err", text: error }];
  if (view.devices.length > 1) return [];
  if (field.old_text !== undefined) {
    const label = fieldLabel(field.field, t);
    return [{ tone: "warn", text: t("electrical.oldValue", { text: field.old_text, label }) }];
  }
  if (field.part_text !== undefined) {
    return [{ tone: "muted", text: t("electrical.partValue", { value: field.part_text }), revert: true }];
  }
  return [];
}

/** 欄の並びの下に表示する補足。`detailOpen` は「詳細」を開いているか。 */
export function sectionHints(view: ElectricalView, detailOpen: boolean, t: Translate): Hint[] {
  if (view.devices.length > 1) return [{ tone: "muted", text: t("electrical.multiHint") }];
  const hints: Hint[] = [];
  const unset = (name: string) => view.fields.some((f) => f.field === name && f.source === "unset");
  if (view.role === "load" && unset("rated_a") && unset("rated_w")) {
    hints.push({ tone: "warn", text: t("electrical.loadUnset") });
  }
  if (view.role === "coil" && detailOpen) hints.push({ tone: "muted", text: t("electrical.pickupHint") });
  return hints;
}

/** 入力を反映する値。読めない文字と、変えていない欄は含めない。null は入力の取り消し。 */
export function changedValues(view: ElectricalView, drafts: Drafts): Record<string, RatingValue | null> {
  const values: Record<string, RatingValue | null> = {};
  for (const field of view.fields) {
    const draft = drafts[field.field]?.trim();
    if (draft === undefined || field.error || draft === field.text) continue;
    if (draft) values[field.field] = draft;
    // 空にした欄は、この図面で入力した値だけを取り消す (部品DBの値は消せない)
    else if (field.source === "input") values[field.field] = null;
  }
  return values;
}

/** 選んだ機器それぞれへ同じ値を入れるコマンド。 */
export function deviceCommands(devices: string[], values: Record<string, RatingValue | null>): Command[] {
  if (Object.keys(values).length === 0) return [];
  return devices.map((id) => ({ type: "set_device_electrical", id, values }));
}

/**
 * 型番の変更で取り消す、機器の入力値。以前の版で部品を配置すると定格は属性に入り、版を上げると入力値になる。
 * `part_ratings` を持たないシンボル (以前の版で配置したもの) で、前の部品の定格電流と同じ値は、部品の値として扱う。
 */
export function staleInputs(
  deviceId: string | null | undefined,
  inputs: Record<string, RatingValue> | undefined,
  attrs: Record<string, string>,
  oldPart: Part | null,
): Command[] {
  const amps = oldPart?.rated_current_a;
  if (!deviceId || !inputs || amps == null || attrs.part_ratings !== undefined) return [];
  const values: Record<string, null> = {};
  for (const field of ["rated_a", "coil_a"]) if (inputs[field] === amps) values[field] = null;
  return deviceCommands([deviceId], values);
}
