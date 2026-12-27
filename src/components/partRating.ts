// 部品DBの部品から図面の部品へ写す定格。部品の配置と、型番の手入力の両方が同じ規則を使う。

import { CONTACT_CONFIG_ATTR } from "../canvas/relayXref";
import { effectiveRole } from "../canvas/simCaseView";
import type { Part, SymbolDef } from "../ipc";

/** 部品の端子の定義を写す属性 (Rust側 device_function::TEMPLATE_ATTR)。 */
export const FUNCTION_TEMPLATE_ATTR = "function_template";

/** 部品の型付きの定格を写す属性 (Rust側 electrical::PART_RATINGS_ATTR)。 */
export const PART_RATINGS_ATTR = "part_ratings";

/** 定格を写す先の種類。ヒューズだけ、定格電流を入れる属性が違う。 */
export type RatingTarget = "fuse" | "other";

export function ratingTarget(def: SymbolDef | undefined): RatingTarget {
  return def && effectiveRole(def) === "fuse" ? "fuse" : "other";
}

/** 定格電流を入れる属性 (検証とシミュレーションは、ヒューズの定格を rating_a から読む)。 */
export function currentAttr(target: RatingTarget): "rating_a" | "current_a" {
  return target === "fuse" ? "rating_a" : "current_a";
}

/** 部品の定格を図面の属性にしたもの (値の無い項目は入れない)。 */
export function partAttrs(part: Part, target: RatingTarget): Record<string, string> {
  const attrs: Record<string, string> = {};
  // 型付きの定格があれば、そのまま写す (出所が「部品DB」になる)。ない部品は定格電流だけを写す
  if (part.ratings && Object.keys(part.ratings).length) attrs[PART_RATINGS_ATTR] = JSON.stringify(part.ratings);
  else if (part.rated_current_a != null) attrs[currentAttr(target)] = String(part.rated_current_a);
  // 接点構成はコイル⇔接点XRefの接点数検証に使う (図面はDBのスナップショット)
  if (part.contact_config) attrs[CONTACT_CONFIG_ATTR] = part.contact_config;
  // 端子の定義は端子番号に使う
  if (part.functions) attrs[FUNCTION_TEMPLATE_ATTR] = part.functions;
  // 端子に接続できる本数と線径 (Rust側 connection_data の検証が読む)
  if (part.terminal_max_wires != null) attrs.terminal_max_wires = String(part.terminal_max_wires);
  if (part.terminal_max_sq != null) attrs.terminal_max_sq = String(part.terminal_max_sq);
  return attrs;
}

/** 値の欄の文字と型番が一致する部品。ちょうど1件のときだけ返す (調べられないときも null)。 */
export async function lookupPart(value: string, search: (query: string) => Promise<Part[]>): Promise<Part | null> {
  const partNo = value.trim();
  if (!partNo) return null;
  try {
    const matches = (await search(partNo)).filter((p) => p.part_no.trim().toLowerCase() === partNo.toLowerCase());
    return matches.length === 1 ? matches[0] : null;
  } catch {
    return null;
  }
}

/**
 * 型番を変えた後の属性。前の部品から入ったままの定格を削除してから、新しい部品の定格を入れる。
 * 前の部品の値と異なる属性は別の方法で入れたものなので、新しい部品が上書きしない限り残す。
 */
export function attrsForPartChange(
  current: Record<string, string>,
  oldPart: Part | null,
  newPart: Part | null,
  target: RatingTarget,
  partChanged = !!oldPart,
): Record<string, string> {
  const attrs = { ...current };
  for (const [key, value] of Object.entries(oldPart ? partAttrs(oldPart, target) : {})) {
    if (attrs[key] === value) delete attrs[key];
  }
  // 以前の版が部品から属性へ写した定格電流も、前の部品の値として削除する
  const written = oldPart?.rated_current_a;
  if (written != null && current[PART_RATINGS_ATTR] === undefined && attrs[currentAttr(target)] === String(written)) {
    delete attrs[currentAttr(target)];
  }
  // 型番を変えたら、前の部品の定格は残さない (前の部品が部品DBに無いときも)
  if (partChanged) delete attrs[PART_RATINGS_ATTR];
  return { ...attrs, ...(newPart ? partAttrs(newPart, target) : {}) };
}
