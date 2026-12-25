// 部品DBの部品から図面の部品へ写す定格。部品の配置と、型番の手入力の両方が同じ規則を使う。

import { CONTACT_CONFIG_ATTR } from "../canvas/relayXref";
import type { Part } from "../ipc";

/** 部品の定格を図面の属性にしたもの (値の無い項目は入れない)。 */
export function partAttrs(part: Part): Record<string, string> {
  const attrs: Record<string, string> = {};
  if (part.rated_current_a != null) attrs.current_a = String(part.rated_current_a);
  // 接点構成はコイル⇔接点XRefの接点数検証に使う (図面はDBのスナップショット)
  if (part.contact_config) attrs[CONTACT_CONFIG_ATTR] = part.contact_config;
  return attrs;
}

/**
 * 型番を手で変えたときに足す属性。型番が一致する部品がちょうど1件のときだけ返す。
 * 一致しない・複数ある・調べられないときは空 (値の変更はそのまま適用し、属性は消さない)。
 */
export async function ratingFromPartNumber(
  value: string,
  previous: string,
  search: (query: string) => Promise<Part[]>,
): Promise<Record<string, string>> {
  const partNo = value.trim();
  if (!partNo || partNo === previous.trim()) return {};
  try {
    const matches = (await search(partNo)).filter((p) => p.part_no.trim().toLowerCase() === partNo.toLowerCase());
    return matches.length === 1 ? partAttrs(matches[0]) : {};
  } catch {
    return {};
  }
}
