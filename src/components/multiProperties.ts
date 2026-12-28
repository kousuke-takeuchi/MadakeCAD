// 複数選択のプロパティ (画面02) の組み立て。値を入力すると、対象のすべてを1回の操作で変える。
import { computed, ref, watch } from "vue";
import { isDeviceBlock } from "../canvas/relayXref";
import { MATES_WITH_ATTR } from "../canvas/mate";
import { FUNCTION_LABEL_ATTR } from "../canvas/textStyle";
import type { Command, Entity, Part, Sheet, SymbolDef } from "../ipc";
import { productOf } from "./deviceReference";
import { createSymbolApply, type SymbolApplyDeps, type SymbolEntity } from "./symbolApply";

/** 「対象」で選ぶ種類。ケーブルの2つの形は1つの種類にする。 */
export type TargetKind = Exclude<Entity["kind"], "run_cable">;

export interface TargetGroup {
  kind: TargetKind;
  entities: Entity[];
}

/** 「対象」の一覧で先に並べる順 (残りは選択に現れた順)。 */
const FIRST_KINDS: TargetKind[] = ["symbol", "wire"];

export function selectedEntities(sheet: Sheet | null | undefined, selection: ReadonlySet<string>): Entity[] {
  return sheet ? [...selection].flatMap((id) => sheet.entities[id] ?? []) : [];
}

export function targetGroups(entities: Entity[]): TargetGroup[] {
  const groups = new Map<TargetKind, Entity[]>();
  for (const e of entities) {
    const kind: TargetKind = e.kind === "run_cable" ? "cable" : e.kind;
    const list = groups.get(kind);
    if (list) list.push(e);
    else groups.set(kind, [e]);
  }
  const order = (k: TargetKind) => (FIRST_KINDS.includes(k) ? FIRST_KINDS.indexOf(k) : FIRST_KINDS.length);
  return [...groups].map(([kind, list]) => ({ kind, entities: list })).sort((a, b) => order(a.kind) - order(b.kind));
}

/** 全部が同じ値ならその値、違えば null (画面は `*各種*`)。対象が無いときも null。 */
export function commonValue<T>(values: T[]): T | null {
  return values.length && values.every((v) => v === values[0]) ? values[0] : null;
}

/** 型番を持つ部品。電源と接地の記号の値はネットの名前なので、型番の対象にしない。 */
export function withPartNo(symbols: SymbolEntity[], resolve: (e: SymbolEntity) => SymbolDef | undefined): SymbolEntity[] {
  return symbols.filter((e) => {
    const def = resolve(e);
    return !def?.net_from_value && !def?.net?.trim();
  });
}

/**
 * 入力の途中の文字を持つ欄。図面の値 (`shown`) が変わっても入力した文字を残し、
 * 選び直したとき (`selection`) と`clear`で図面の値へ戻す。
 */
export function useTypedText(shown: () => string, selection: () => string) {
  const typed = ref<string | null>(null);
  const clear = () => {
    typed.value = null;
  };
  watch(selection, clear, { flush: "sync" });
  return { text: computed(() => typed.value ?? shown()), type: (value: string) => void (typed.value = value), clear };
}

type Rotatable = Extract<Entity, { kind: "symbol" | "net_label" | "footprint" }>;

/** 向きを指定できる要素。 */
export function rotatable(entities: Entity[]): Rotatable[] {
  return entities.filter((e): e is Rotatable => e.kind === "symbol" || e.kind === "net_label" || e.kind === "footprint");
}

/** 選べる向き。盤の部品を含むときは0度と90度だけ。 */
export function rotationChoices(entities: Rotatable[]): number[] {
  return entities.some((e) => e.kind === "footprint") ? [0, 90] : [0, 90, 180, 270];
}

export type WireEntity = Extract<Entity, { kind: "wire" }>;

/** 配線の線色か線径をそろえるコマンド。値が変わる配線だけを送る。 */
export function wireCommands(sheetId: string, wires: WireEntity[], patch: { color: string } | { sq: number }): Command[] {
  return wires
    .filter((w) => ("color" in patch ? w.color !== patch.color : w.sq !== patch.sq))
    .map((w) => ({ type: "update_entity", sheet_id: sheetId, entity: { ...w, ...patch } }));
}

/**
 * 部品の型番をそろえるコマンド。1つずつのときと同じ手順 (部品DBの定格の反映) で組み立て、
 * まとめて返す。通知は`flush`で、送ったあとに出す。
 */
export async function partNoCommands(
  deps: Pick<SymbolApplyDeps, "find" | "resolve" | "search" | "project" | "inputs" | "t">,
  sheetId: string,
  symbols: SymbolEntity[],
  value: string,
): Promise<{ commands: Command[]; flush: (log: SymbolApplyDeps["log"]) => void }> {
  const collected: Command[] = [];
  const lines: Parameters<SymbolApplyDeps["log"]>[] = [];
  const found = new Map<string, Promise<Part[]>>();
  let waited = false;
  const apply = createSymbolApply({
    ...deps,
    search: (query) => {
      const known = found.get(query);
      if (known) return known;
      waited = true;
      const answer = deps.search(query);
      found.set(query, answer);
      return answer;
    },
    execute: async (c) => void collected.push(c),
    executeBatch: async (cs) => void collected.push(...cs),
    log: (...line) => void lines.push(line),
  });
  // 部品DBを調べている間に図面が変わることがある。調べた結果がそろってから、いまの図面で組み立て直す
  do {
    waited = false;
    collected.length = 0;
    lines.length = 0;
    for (const { id } of symbols) {
      const s = deps.find(sheetId, id);
      if (!s) continue;
      await apply(sheetId, id, {
        reference: productOf(deps.project?.() ?? null, s),
        value,
        functionLabel: s.attrs?.[FUNCTION_LABEL_ATTR] ?? "",
        deviceBlock: isDeviceBlock(s),
        mate: s.attrs?.[MATES_WITH_ATTR] ?? "",
      });
    }
  } while (waited);
  // 同じデバイスのシンボルを2つ以上選んでいると同じ要素への変更が重なるので、後のものだけを送る
  const unique = new Map<string, Command>();
  for (const c of collected) {
    unique.set(c.type === "update_entity" ? `${c.sheet_id}/${c.entity.id}` : JSON.stringify(c), c);
  }
  return { commands: [...unique.values()], flush: (log) => lines.forEach((line) => log(...line)) };
}
