// プロパティの［適用］でシンボルを変更する手順。部品DBを調べる間に図面が変わることがあるので、
// 送る内容は調べ終えた時点のシンボルから作る。

import { CONTACT_CONFIG_ATTR, isDeviceBlock } from "../canvas/relayXref";
import type { Command, Entity, Part, SymbolDef } from "../ipc";
import { attrsForPartChange, currentAttr, FUNCTION_TEMPLATE_ATTR, lookupPart, ratingTarget, type RatingTarget } from "./partRating";
import { symbolAttrs } from "./propertyCommands";

export type SymbolEntity = Extract<Entity, { kind: "symbol" }>;

/** プロパティの入力欄の内容。 */
import type { Severity } from "../stores/severity";
export interface SymbolEdit {
  reference: string;
  value: string;
  functionLabel: string;
  deviceBlock: boolean;
  mate: string;
}

export interface SymbolApplyDeps {
  /** いまの図面のシンボル (削除されていれば null)。 */
  find: (sheetId: string, entityId: string) => SymbolEntity | null;
  resolve: (entity: SymbolEntity) => SymbolDef | undefined;
  search: (query: string) => Promise<Part[]>;
  execute: (command: Command) => Promise<unknown>;
  log: (line: string, severity?: Severity) => void;
  t: (key: string, values?: Record<string, unknown>) => string;
}

function sameAttrs(a: Record<string, string>, b: Record<string, string>): boolean {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => a[k] === b[k]);
}

/** 型番の変更で変わった定格を伝える1行 (変わっていなければ null)。 */
function ratingMessage(
  before: Record<string, string>,
  after: Record<string, string>,
  target: RatingTarget,
  reference: string,
  t: SymbolApplyDeps["t"],
): string | null {
  const key = currentAttr(target);
  const currentChanged = before[key] !== after[key];
  const contactsChanged = before[CONTACT_CONFIG_ATTR] !== after[CONTACT_CONFIG_ATTR];
  if (currentChanged && after[key] !== undefined) {
    return t("properties.ratingFromPartLog", { reference, amps: after[key] });
  }
  if (!currentChanged && contactsChanged && after[CONTACT_CONFIG_ATTR] !== undefined) {
    return t("properties.contactFromPartLog", { reference, contacts: after[CONTACT_CONFIG_ATTR] });
  }
  return currentChanged || contactsChanged ? t("properties.ratingClearedLog", { reference }) : null;
}

/**
 * シンボルの変更を適用する関数を作る。適用は1件ずつ順に行うので、続けて2回押しても
 * 2回目は反映済みの内容と同じになり、何も送らない。
 */
export function createSymbolApply(deps: SymbolApplyDeps) {
  async function run(sheetId: string, entityId: string, edited: SymbolEdit): Promise<void> {
    let entity = deps.find(sheetId, entityId);
    if (!entity) return;
    let newPartSearch: Promise<Part | null> | undefined;
    let oldPart: Part | null = null;
    let newPart: Part | null = null;
    // 調べている間に型番が別の編集で変わったら、変わった後の型番で調べ直す
    for (;;) {
      const value: string = entity.value;
      const changed = value.trim() !== edited.value.trim();
      [newPart, oldPart] = changed
        ? await Promise.all([(newPartSearch ??= lookupPart(edited.value, deps.search)), lookupPart(value, deps.search)])
        : [null, null];
      const fresh = deps.find(sheetId, entityId);
      if (!fresh) return;
      entity = fresh;
      if (fresh.value === value) break;
    }

    const target = ratingTarget(deps.resolve(entity));
    // 機能ラベル (G4)・実機ブロック表示 (G7)・嵌合相手 (G14) もattrsに入る (パネルに無い属性は残す)
    const base = symbolAttrs(entity, edited);
    const kept = { ...base };
    // 端子の定義は型番ごとのもの。前の部品のものが残ると、新しい部品に無い端子番号を印字する
    if (entity.value.trim() !== edited.value.trim()) delete kept[FUNCTION_TEMPLATE_ATTR];
    const attrs = attrsForPartChange(kept, oldPart, newPart, target);
    const unchanged =
      entity.reference === edited.reference && entity.value === edited.value && sameAttrs(entity.attrs ?? {}, attrs);
    if (unchanged) return;

    const reference = edited.reference.trim() || deps.t("simulation.unnamedPart");
    const blockChanged = isDeviceBlock(entity) !== edited.deviceBlock;
    try {
      await deps.execute({
        type: "update_entity",
        sheet_id: sheetId,
        entity: { ...entity, reference: edited.reference, value: edited.value, attrs },
      });
    } catch (e) {
      deps.log(deps.t("properties.applyFailedLog", { reference, message: String(e) }), "error");
      return;
    }
    if (blockChanged) {
      const state = deps.t(edited.deviceBlock ? "relay.deviceBlockOn" : "relay.deviceBlockOff");
      deps.log(deps.t("relay.deviceBlockChangedLog", { reference: edited.reference.trim(), state }));
    }
    const message = ratingMessage(base, attrs, target, reference, deps.t);
    if (message) deps.log(message);
  }

  let last: Promise<void> = Promise.resolve();
  return (sheetId: string, entityId: string, edited: SymbolEdit): Promise<void> => {
    last = last.then(() => run(sheetId, entityId, edited));
    return last;
  };
}
