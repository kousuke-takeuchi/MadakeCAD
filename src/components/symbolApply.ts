// プロパティの［適用］でシンボルを変更する手順。部品DBを調べる間に図面が変わることがあるので、
// 送る内容は調べ終えた時点のシンボルから作る。

import { CONTACT_CONFIG_ATTR, isDeviceBlock } from "../canvas/relayXref";
import type { Command, Device, Entity, Part, Project, RatingValue, SymbolDef } from "../ipc";
import { joinsDevice, placedSymbols, placeOf, productOf, targetDevice, type ReferenceScope } from "./deviceReference";
import {
  attrsForPartChange,
  currentAttr,
  FUNCTION_TEMPLATE_ATTR,
  lookupPart,
  PART_RATINGS_ATTR,
  ratingTarget,
  type RatingTarget,
} from "./partRating";
import { fieldLabel, keptInputs } from "./electrical";
import type { Severity } from "../stores/severity";
import { symbolAttrs } from "./propertyCommands";

export type SymbolEntity = Extract<Entity, { kind: "symbol" }>;

/** プロパティの入力欄の内容。 */
export interface SymbolEdit {
  reference: string;
  value: string;
  functionLabel: string;
  deviceBlock: boolean;
  mate: string;
  /** 機能 (=) と位置 (+)。省略は変えない。 */
  function?: string;
  location?: string;
  /** 参照記号の変更の対象 (省略はすべて)。 */
  scope?: ReferenceScope;
}

export interface SymbolApplyDeps {
  /** いまの図面のシンボル (削除されていれば null)。 */
  find: (sheetId: string, entityId: string) => SymbolEntity | null;
  resolve: (entity: SymbolEntity) => SymbolDef | undefined;
  search: (query: string) => Promise<Part[]>;
  execute: (command: Command) => Promise<unknown>;
  /** いまの図面 (デバイスを持つシンボルの変更に使う)。 */
  project?: () => Project | null;
  /** 2つ以上のコマンドを1回の操作にする。 */
  executeBatch?: (commands: Command[]) => Promise<unknown>;
  /** 機器の入力値 (型番を変えたとき、残した値を知らせるのに使う)。 */
  inputs?: (deviceId: string) => Record<string, RatingValue> | undefined;
  log: (line: string, severity?: Severity) => void;
  t: (key: string, values?: Record<string, unknown>) => string;
}

function sameAttrs(a: Record<string, string>, b: Record<string, string>): boolean {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => a[k] === b[k]);
}

/** タグの参照記号と機能・位置を置き換える。空で、もともと無い機能と位置は足さない。 */
function withAspects(tag: Device["tag"], aspects: { function: string; location: string }, product: string): Device["tag"] {
  const next = { ...tag, product };
  if (aspects.function || tag.function !== undefined) next.function = aspects.function;
  if (aspects.location || tag.location !== undefined) next.location = aspects.location;
  return next;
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
  const ratingsChanged = before[PART_RATINGS_ATTR] !== after[PART_RATINGS_ATTR];
  if (ratingsChanged && after[PART_RATINGS_ATTR] !== undefined) return t("properties.ratingsFromPartLog", { reference });
  const currentChanged = before[key] !== after[key] || ratingsChanged;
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
  async function run(sheetId: string, entityId: string, edited: SymbolEdit, extra: Command[], applied: () => void): Promise<void> {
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
    const attrs = attrsForPartChange(kept, oldPart, newPart, target, entity.value.trim() !== edited.value.trim());
    const project = deps.project?.() ?? null;
    const device = entity.device ? project?.devices?.[entity.device] : undefined;
    const to = edited.reference.trim();
    const renamed = !!device && !!project && to !== productOf(project, entity);
    const aspects = device
      ? {
          function: (edited.function ?? device.tag.function ?? "").trim(),
          location: (edited.location ?? device.tag.location ?? "").trim(),
        }
      : null;
    const relocated =
      !!device && (aspects!.function !== (device.tag.function ?? "") || aspects!.location !== (device.tag.location ?? ""));
    const peers = project && device ? placedSymbols(project).filter((p) => p.symbol.device === device.id) : [];
    const joins = !!project && !!aspects && joinsDevice(project, entity, to, aspects);
    const one = joins || (edited.scope === "one" && peers.length >= 2);
    const partChanged = entity.value.trim() !== edited.value.trim();
    // デバイスの参照記号は専用のコマンドで変える
    const written = device ? entity.reference : edited.reference;

    const commands: Command[] = [];
    // すべてを変更するときは、同じ型番を持つほかのシンボルも合わせる (入力した属性は残る)
    if (!one && partChanged && entity.value.trim()) {
      for (const { sheetId: other, symbol } of peers) {
        if (symbol.id === entity.id || symbol.value.trim() !== entity.value.trim()) continue;
        const rest = { ...(symbol.attrs ?? {}) };
        delete rest[FUNCTION_TEMPLATE_ATTR];
        const next = attrsForPartChange(rest, oldPart, newPart, ratingTarget(deps.resolve(symbol)), true);
        commands.push({ type: "update_entity", sheet_id: other, entity: { ...symbol, value: edited.value, attrs: next } });
      }
    }
    if (entity.reference !== written || entity.value !== edited.value || !sameAttrs(entity.attrs ?? {}, attrs)) {
      commands.push({
        type: "update_entity",
        sheet_id: sheetId,
        entity: { ...entity, reference: written, value: edited.value, attrs },
      });
    }
    // 移し替えるときの電気特性は、移った先のデバイスへ書く (元のデバイスの値を変えない)
    const moves = (renamed || relocated) && one;
    if (moves) {
      const target = targetDevice(project!, entity, to, aspects!);
      const place = target ? placeOf(target) : aspects!;
      const split = Object.values(project!.devices ?? {}).some((d) => d.tag.product === to && (d.tag.function || d.tag.location));
      const named = place.function || place.location || split ? { aspects: place } : {};
      commands.push({ type: "move_to_device", sheet_id: sheetId, entity_id: entity.id, reference: to, ...named });
    } else {
      if (device && (renamed || relocated)) {
        commands.push({ type: "update_device", id: device.id, tag: withAspects(device.tag, aspects!, to) });
      }
      commands.push(...extra);
    }
    if (!commands.length) return applied();

    // 同時に入力した項目は、いま決めた値なので知らせない
    const entering = new Set(extra.flatMap((c) => (c.type === "set_device_electrical" ? Object.keys(c.values) : [])));
    const keptFields =
      !partChanged || !entity.device
        ? []
        : keptInputs(deps.inputs?.(entity.device), entity.attrs ?? {}, oldPart, newPart).filter((f) => !entering.has(f));

    const reference = to || deps.t("simulation.unnamedPart");
    const blockChanged = isDeviceBlock(entity) !== edited.deviceBlock;
    try {
      if (commands.length === 1 && commands[0].type !== "set_device_electrical") await deps.execute(commands[0]);
      else await deps.executeBatch!(commands);
      if (moves && extra.length) {
        const moved = deps.find(sheetId, entityId)?.device;
        const later = extra.map((c) => (c.type === "set_device_electrical" ? { ...c, id: moved! } : c));
        if (moved) await deps.executeBatch!(later);
      }
    } catch (e) {
      deps.log(deps.t("properties.applyFailedLog", { reference, message: String(e) }), "error");
      return;
    }
    if (blockChanged) {
      const state = deps.t(edited.deviceBlock ? "relay.deviceBlockOn" : "relay.deviceBlockOff");
      deps.log(deps.t("relay.deviceBlockChangedLog", { reference: edited.reference.trim(), state }));
    }
    applied();
    const message = ratingMessage(base, attrs, target, reference, deps.t);
    if (message) deps.log(message);
    if (keptFields.length) {
      const fields = keptFields.map((f) => fieldLabel(f, deps.t)).join(", ");
      deps.log(deps.t("properties.inputsKeptLog", { reference, fields }), "warning");
    }
  }

  let last: Promise<void> = Promise.resolve();
  /** `applied`は、反映できたとき (送る変更がないときを含む) に呼ぶ。 */
  return (sheetId: string, entityId: string, edited: SymbolEdit, extra: Command[] = [], applied: () => void = () => {}): Promise<void> => {
    last = last.then(() => run(sheetId, entityId, edited, extra, applied));
    return last;
  };
}
