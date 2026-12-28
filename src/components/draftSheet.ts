// 機能シートの下書き (画面05) の入力の扱いと、照合結果の読み方。

import type { Diagnostic, DraftCheckResult, Sheet } from "../ipc";
import { parseNets, unknownNets } from "./autoTools";

/** 下書きに並べられる列の上限 (madake-layout `draft`と同じ)。 */
export const MAX_COLUMNS = 8;

/** 列 (左から右)。列の中は上から下。 */
export type Columns = string[][];

/** 列の表で選んでいる行。`reference`があればその機器、なければ列。 */
export interface ColumnPick {
  column: number;
  reference: string | null;
}

/** 選んでいる列 (無ければ最後の列) の下へ機器を足す。同じ機器は1回だけ。 */
export function addDevice(columns: Columns, column: number, reference: string): Columns {
  if (columns.some((c) => c.includes(reference))) return columns;
  const target = columns[column] ? column : Math.max(0, columns.length - 1);
  const next = columns.length ? columns.map((c) => [...c]) : [[]];
  next[target].push(reference);
  return next;
}

/** 選んでいる機器を外す。列を選んでいるときは、その列の最後の機器を外し、空の列は削除する。 */
export function removeDevice(columns: Columns, pick: ColumnPick): Columns {
  const column = columns[pick.column];
  if (!column) return columns;
  if (!column.length) return columns.length > 1 ? columns.filter((_, i) => i !== pick.column) : columns;
  const reference = pick.reference ?? column[column.length - 1];
  return columns.map((c, i) => (i === pick.column ? c.filter((r) => r !== reference) : c));
}

function swapped<T>(list: T[], a: number, b: number): T[] {
  if (a < 0 || b < 0 || a >= list.length || b >= list.length) return list;
  const next = [...list];
  [next[a], next[b]] = [next[b], next[a]];
  return next;
}

/** 上へ (-1) / 下へ (+1)。機器を選んでいれば列の中で、列を選んでいれば列の順序を入れ替える。 */
export function movePick(columns: Columns, pick: ColumnPick, delta: number): { columns: Columns; pick: ColumnPick } {
  if (pick.reference === null) {
    const next = swapped(columns, pick.column, pick.column + delta);
    return next === columns ? { columns, pick } : { columns: next, pick: { ...pick, column: pick.column + delta } };
  }
  const column = columns[pick.column] ?? [];
  const at = column.indexOf(pick.reference);
  const moved = swapped(column, at, at + delta);
  return { columns: columns.map((c, i) => (i === pick.column ? moved : c)), pick };
}

export interface DraftInput {
  name: string;
  columns: Columns;
  powerText: string;
  groundText: string;
}

/** 入力の誤り (文言は`autoTools.draftError.<key>`)。空なら作成できる。 */
export type DraftProblem = { key: string; nets?: string };

export function draftProblems(
  input: DraftInput,
  source: { nets: string[]; is_open_file: boolean } | null,
  sheetNames: readonly string[],
): DraftProblem[] {
  const problems: DraftProblem[] = [];
  if (!source) return [{ key: "noSource" }];
  if (source.is_open_file) problems.push({ key: "openFile" });
  const name = input.name.trim();
  if (!name) problems.push({ key: "name" });
  else if (sheetNames.some((n) => n.trim() === name)) problems.push({ key: "nameTaken" });
  if (!input.columns.some((c) => c.length)) problems.push({ key: "noDevice" });
  const unknown = unknownNets([...parseNets(input.powerText), ...parseNets(input.groundText)], source.nets);
  if (unknown.length) problems.push({ key: "nets", nets: unknown.join(", ") });
  return problems;
}

/** 接地のネットの「自動」に出す名前 (図記号の付いたネットのうち、電源に指定していないもの)。 */
export function autoGroundNets(marked: readonly string[], powerText: string): string[] {
  const power = parseNets(powerText);
  return marked.filter((n) => !power.includes(n));
}

/** 下書きを断られた理由 (文言は`autoTools.draftReason.<key>`)。元は madake-layout `draft` の英語の文。 */
export function draftReason(detail: string): { key: string; params: Record<string, string> } | null {
  const patterns: [string, RegExp][] = [
    ["tooTall", /^Column (?<column>\d+) is [\d.]+ mm taller/],
    ["tooWide", /^Column \d+ does not fit the width/],
    ["port", /^The pin (?<pin>.+) is a port with contacts/],
    ["core", /^The net '.*' of the pin (?<pin>.+) runs through the cable core/],
    ["already", /^The (?:pin|library symbol) (?<item>.+) is already (?:shown by a view )?on the sheet '(?<sheet>.*)' of the open project/],
    ["noPins", /^No pin is left to draw/],
  ];
  for (const [key, pattern] of patterns) {
    const match = pattern.exec(detail);
    if (match) return { key, params: { ...match.groups } };
  }
  return null;
}

/** 一致しないネットの本数。 */
export function mismatchCount(check: DraftCheckResult): number {
  const nets = new Set<string>();
  check.split.forEach((s) => nets.add(s.source_net));
  check.merged.forEach((m) => m.source_nets.forEach((n) => nets.add(n)));
  check.missing_pins.forEach((p) => nets.add(p.source_net));
  return nets.size + (check.extra_pins.length && !nets.size ? 1 : 0);
}

/** 照合の不一致を、検証結果パネルの行にする。 */
export function draftFindings(check: DraftCheckResult, sheet: Sheet, t: (key: string, p: Record<string, unknown>) => string): Diagnostic[] {
  const ids = (pins: string[]) => {
    const references = new Set(pins.map((p) => p.slice(0, p.lastIndexOf(":") < 0 ? p.length : p.lastIndexOf(":"))));
    return Object.entries(sheet.entities)
      .filter(([, e]) => e.kind === "symbol" && references.has(e.reference))
      .map(([id]) => id);
  };
  const row = (code: string, message: string, pins: string[]): Diagnostic => ({
    severity: "error",
    code,
    message,
    sheet_id: sheet.id,
    entity_ids: ids(pins),
  });
  const list = (pins: string[]) => pins.join(", ");
  const pin = (p: { reference: string; pin: string }) => `${p.reference}:${p.pin}`;
  return [
    ...check.split.map((s) =>
      row("draft.split", t("autoTools.finding.split", { net: s.source_net, parts: s.parts.map(list).join(" / ") }), s.parts.flat()),
    ),
    ...check.merged.map((m) =>
      row("draft.merged", t("autoTools.finding.merged", { nets: list(m.source_nets), pins: list(m.pins) }), m.pins),
    ),
    ...check.missing_pins.map((p) =>
      row("draft.missing", t("autoTools.finding.missing", { net: p.source_net, pin: pin(p) }), [pin(p)]),
    ),
    ...check.extra_pins.map((p) => row("draft.extra", t("autoTools.finding.extra", { pin: pin(p) }), [pin(p)])),
  ];
}
