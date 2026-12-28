// 端子台のシンボルを分けるときの「描く端子」の指定。Rust側 madake-base/src/strip.rs の
// parse_poles / poles_to_string / symbol_poles と同じ規則。

import type { Project, SymbolDef, SymbolInstance } from "../ipc";
import { parseTerminalNo } from "./terminalNo";
import { polesAndLevelsOf, terminalNumbers } from "./terminalJumpers";
import { zoneAt } from "./xref";

/** 極の指定の上限 (Rust側 symbol::DYNAMIC_PIN_MAX)。 */
const RANGE_MAX = 512;

/** "5-8" や "1-4,9" を極の番号にする。読めない指定と重複はnull。 */
export function parsePoles(spec: string): number[] | null {
  const out: number[] = [];
  for (const item of spec.split(",").map((s) => s.trim())) {
    const m = /^(\d+)\s*(?:-\s*(\d+))?$/.exec(item);
    if (!m) return null;
    const a = Number(m[1]);
    const b = m[2] === undefined ? a : Number(m[2]);
    if (a === 0 || b < a || b - a >= RANGE_MAX) return null;
    for (let p = a; p <= b; p++) out.push(p);
  }
  return new Set(out).size === out.length ? out : null;
}

export function polesToString(poles: readonly number[]): string {
  const ranges: [number, number][] = [];
  for (const p of poles) {
    const last = ranges[ranges.length - 1];
    if (last && last[1] + 1 === p) last[1] = p;
    else ranges.push([p, p]);
  }
  return ranges.map(([a, b]) => (a === b ? String(a) : `${a}-${b}`)).join(",");
}

/** シンボルが描く極 (`strip_poles`。省略・数の合わない指定は1から順)。 */
export function symbolPoles(def: SymbolDef, attrs: Readonly<Record<string, string>>): number[] {
  const count = new Set(terminalNumbers(def).map((n) => parseTerminalNo(n)[0])).size;
  const poles = attrs.strip_poles === undefined ? null : parsePoles(attrs.strip_poles);
  return poles && poles.length === count ? poles : Array.from({ length: count }, (_, i) => i + 1);
}

/** 指定が使えない理由。i18nキー`terminals.split.error.<code>`と、差し込む値。 */
export type SplitProblem =
  | { code: "unreadable" | "empty" | "all" }
  | { code: "unknown"; unknown: number[] };

export interface SplitPlan {
  moved: number[];
  kept: number[];
}

/** `drawn`を描くシンボルから`input`の端子を分けられるか。 */
export function planSplit(input: string, drawn: readonly number[]): SplitPlan | SplitProblem {
  if (input.trim() === "") return { code: "empty" };
  const wanted = parsePoles(input);
  if (!wanted) return { code: "unreadable" };
  const unknown = wanted.filter((p) => !drawn.includes(p));
  if (unknown.length) return { code: "unknown", unknown };
  if (wanted.length === drawn.length) return { code: "all" };
  return { moved: drawn.filter((p) => wanted.includes(p)), kept: drawn.filter((p) => !wanted.includes(p)) };
}

/** はじめに入れておく指定 (後ろ半分)。 */
export function defaultSplit(drawn: readonly number[]): string {
  return drawn.length < 2 ? "" : polesToString(drawn.slice(Math.ceil(drawn.length / 2)));
}

/** 端子台を描くシンボル1つ。 */
export interface StripSymbol {
  sheetId: string;
  /** 1始まりのシートの番号。 */
  sheetNo: number;
  sheetName: string;
  entityId: string;
  zone: string;
  poles: number[];
  levels: number;
}

/** 端子台の機器を描くシンボル (比較用のシートは除く)。先の極から。 */
export function stripSymbols(
  project: Project | null,
  device: string | null | undefined,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
): StripSymbol[] {
  if (!project || !device) return [];
  const out: StripSymbol[] = [];
  project.sheets.forEach((sheet, i) => {
    if (sheet.variant_of) return;
    for (const e of Object.values(sheet.entities)) {
      if (e.kind !== "symbol" || e.device !== device || !e.symbol_id.startsWith("terminal_block_")) continue;
      const def = resolve(e);
      if (!def) continue;
      out.push({
        sheetId: sheet.id,
        sheetNo: i + 1,
        sheetName: sheet.name,
        entityId: e.id,
        zone: zoneAt(sheet, e.at),
        poles: symbolPoles(def, e.attrs),
        levels: polesAndLevelsOf(def)[1],
      });
    }
  });
  return out.sort((a, b) => a.poles[0] - b.poles[0]);
}
