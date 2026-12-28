// シミュレーションパネルの追加の一覧 (design/opendesign/screens/41-simulation-additions.html) を組み立てる純ロジック。
// 値と理由は本体が返し、ここでは表示の範囲で絞り、まとめて並べるだけにする。

import { toRaw } from "vue";
import type { DropReason, LoadDrop, NotCalculated, Project, Sheet, SimOpResult, SkipReason } from "../ipc";
import { isPanelSheet } from "../canvas/sheets";
import type { SimRow } from "./resultTables";

/** 「表示」で選べるシート: 回路図だけ。バリアントを計算したときは、そのシートだけ。 */
export function viewSheets(project: Project | null, calcSheet: string | null): Sheet[] {
  const sheets = project?.sheets ?? [];
  return calcSheet ? sheets.filter((s) => s.id === calcSheet) : sheets.filter((s) => !isPanelSheet(s) && !s.variant_of);
}

/** 部品・配線の id から、それがあるシート。 */
export function sheetOfEntity(sheets: readonly Sheet[]): (id: string) => Sheet | undefined {
  // 全部品の表は作らない (編集のたびに、大きい図面のすべての部品をたどることになる)
  const found = new Map<string, Sheet>();
  return (id) => {
    const known = found.get(id) ?? sheets.find((s) => id in toRaw(s.entities));
    if (known) found.set(id, known);
    return known;
  };
}

/** `sheet` の部品の項目だけ (null = すべて)。対象のない項目は残す。 */
export function inSheet<T>(items: readonly T[], sheet: Sheet | null, idOf: (item: T) => string | undefined): T[] {
  return items.filter((item) => {
    const id = idOf(item);
    return !sheet || id === undefined || id in sheet.entities;
  });
}

/**
 * 「定格の確認」の行。安定しない接点の注意と、「計算していない部品」に理由ごとに並ぶ部品のまとめの指摘は、
 * それぞれの欄で示すので除く。安定しない機器の行は先頭にする。
 */
export function ratingRows(rows: readonly SimRow[], result: SimOpResult): { rows: SimRow[]; unstable: Set<string> } {
  const unstable = new Set(result.unstable?.devices.map((d) => d.entity_id) ?? []);
  const skipped = new Set(result.not_calculated?.map((p) => p.entity_id) ?? []);
  const kept = rows.filter((r) => {
    if (result.unstable && r.findings.some((f) => f.code === "sim.contacts_unstable")) return false;
    return !(r.reference === "" && r.entity_ids.length && r.findings.every((f) => f.code === "sim.not_judged") && r.entity_ids.every((id) => skipped.has(id)));
  });
  const first = (r: SimRow) => (unstable.has(r.entity_ids[0]) ? 0 : 1);
  return { rows: kept.sort((a, b) => first(a) - first(b)), unstable };
}

/** この件数までの理由は開いて表示する。 */
export const OPEN_UP_TO = 3;
const SKIP_ORDER: SkipReason[] = ["no_current", "not_fed", "unreadable_supply", "no_power_factor", "open_contact", "alternating", "other"];

export interface Group<K, T> {
  reason: K;
  items: T[];
  open: boolean;
}

/** 理由ごとのまとまり。件数の多い理由が先。`toggled` の理由は開閉を反対にする。 */
export function skippedGroups(parts: readonly NotCalculated[], toggled: ReadonlySet<string>): Group<SkipReason, NotCalculated>[] {
  const groups = new Map<SkipReason, NotCalculated[]>();
  for (const p of parts) groups.set(p.reason, [...(groups.get(p.reason) ?? []), p]);
  return [...groups]
    .sort((a, b) => b[1].length - a[1].length || SKIP_ORDER.indexOf(a[0]) - SKIP_ORDER.indexOf(b[0]))
    .map(([reason, items]) => ({ reason, items, open: items.length <= OPEN_UP_TO !== toggled.has(reason) }));
}

/**
 * 「電圧降下」の行。判定した負荷は本体の順 (割合の大きい順)。判定していない負荷は後ろで、
 * 同じ理由が多いときは理由の見出しにまとめる。
 */
export function dropRows(loads: readonly LoadDrop[], toggled: ReadonlySet<string>) {
  const judged = loads.filter((l) => !l.reason);
  const groups = new Map<DropReason, LoadDrop[]>();
  for (const l of loads) if (l.reason) groups.set(l.reason, [...(groups.get(l.reason) ?? []), l]);
  const rows: ({ load: LoadDrop; group?: undefined } | { group: Group<DropReason, LoadDrop>; load?: undefined })[] = judged.map((load) => ({ load }));
  for (const [reason, items] of groups) {
    const many = items.length > OPEN_UP_TO;
    const open = !many || toggled.has(reason);
    if (many) rows.push({ group: { reason, items, open } });
    if (open) rows.push(...items.map((load) => ({ load })));
  }
  return rows;
}
