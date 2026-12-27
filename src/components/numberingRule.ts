// 「線番の書式」ダイアログ (画面33) の入力欄と、保存する書式 (Rustの NumberingRule) の変換。
import type { NumberingRule, NumberToken } from "../ipc";

export type { NumberingRule, NumberToken };
export type Preset = "sequential" | "sheet_line" | "custom";

export const DEFAULT_RULE: NumberingRule = {
  format: [{ type: "counter", digits: 1 }],
  reset: "project",
  start: 1,
  step: 1,
  exclude: [],
  unique_in: "project",
  show: "once_per_sheet",
};

const PRESETS: Record<Exclude<Preset, "custom">, Pick<NumberingRule, "format" | "reset">> = {
  sequential: { format: DEFAULT_RULE.format, reset: "project" },
  sheet_line: {
    format: [{ type: "sheet", digits: 2 }, { type: "zone_row" }, { type: "counter", digits: 1 }],
    reset: "sheet",
  },
};

export function presetOf(rule: Pick<NumberingRule, "format" | "reset">): Preset {
  const shape = (r: Pick<NumberingRule, "format" | "reset">) =>
    r.format.map((t) => `${t.type}:${"digits" in t ? t.digits : "text" in t ? t.text : ""}`).join() + r.reset;
  const found = (["sequential", "sheet_line"] as const).find((id) => shape(PRESETS[id]) === shape(rule));
  return found ?? "custom";
}

/** ダイアログの入力欄。 */
export interface Draft {
  preset: Preset;
  format: NumberToken[];
  reset: NumberingRule["reset"];
  /** 画面に入力欄の無い設定。開いた値のまま保存する。 */
  scope?: NumberingRule["scope"];
  through_terminal?: NumberingRule["through_terminal"];
  start: string;
  step: string;
  exclude: string;
  unique_in: NumberingRule["unique_in"];
  show: NumberingRule["show"];
}

export function draftOf(rule: NumberingRule): Draft {
  return {
    preset: presetOf(rule),
    format: rule.format.map((t) => ({ ...t })),
    reset: rule.reset,
    ...(rule.scope && { scope: rule.scope }),
    ...(rule.through_terminal && { through_terminal: rule.through_terminal }),
    start: String(rule.start),
    step: String(rule.step),
    exclude: rule.exclude.map((r) => (r.from === r.to ? `${r.from}` : `${r.from}-${r.to}`)).join(", "),
    unique_in: rule.unique_in,
    show: rule.show,
  };
}

/** 左の一覧で書式を選んだときの入力欄。カスタムは今の要素のまま。 */
export function withPreset(draft: Draft, preset: Preset): Draft {
  if (preset === "custom") return { ...draft, preset };
  const { format, reset } = PRESETS[preset];
  return { ...draft, preset, format: format.map((t) => ({ ...t })), reset };
}

const MAX = 4294967295;

function whole(text: string): number | null {
  const s = text.trim();
  return /^\d+$/.test(s) && Number(s) <= MAX ? Number(s) : null;
}

/** 「13, 90-99」の形を読む。読めなければ null。 */
export function parseExclude(text: string): NumberingRule["exclude"] | null {
  if (!text.trim()) return [];
  const ranges = text.split(",").map((part) => {
    const match = /^\s*(\d+)\s*(?:-\s*(\d+)\s*)?$/.exec(part);
    if (!match) return null;
    const from = Number(match[1]);
    const to = match[2] === undefined ? from : Number(match[2]);
    return from <= to && to <= MAX ? { from, to } : null;
  });
  return ranges.every((r) => r !== null) ? (ranges as NumberingRule["exclude"]) : null;
}

export interface DraftErrors {
  format?: "noCounter" | "text" | "digits";
  start?: true;
  step?: true;
  exclude?: true;
}

/** 入力欄の内容を書式にする。直す欄があれば `rule` は null。 */
export function ruleOf(draft: Draft): { rule: NumberingRule | null; errors: DraftErrors } {
  const errors: DraftErrors = {};
  const badDigits = (t: NumberToken) => "digits" in t && !(Number.isInteger(t.digits) && t.digits >= 1 && t.digits <= 10);
  if (draft.format.filter((t) => t.type === "counter").length !== 1) errors.format = "noCounter";
  else if (draft.format.some((t) => t.type === "text" && (!t.text || t.text.trim() !== t.text))) errors.format = "text";
  else if (draft.format.some(badDigits)) errors.format = "digits";
  const start = whole(draft.start);
  const step = whole(draft.step);
  const exclude = parseExclude(draft.exclude);
  if (!start) errors.start = true;
  if (!step) errors.step = true;
  if (!exclude) errors.exclude = true;
  if (Object.keys(errors).length || !start || !step || !exclude) return { rule: null, errors };
  const { format, reset, unique_in, show, scope, through_terminal } = draft;
  const kept = { ...(scope && { scope }), ...(through_terminal && { through_terminal }) };
  return { rule: { format, reset, start, step, exclude, unique_in, show, ...kept }, errors };
}

/** 番号がシートごとに戻り、重複もシートの中だけを禁止し、書式にシート番号が無い。 */
export function repeatsAcrossSheets(draft: Draft): boolean {
  return draft.reset === "sheet" && draft.unique_in === "sheet" && !draft.format.some((t) => t.type === "sheet");
}
