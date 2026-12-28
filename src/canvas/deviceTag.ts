// 機能 (=) と位置 (+) を持つ参照記号の文字。エンジン (madake-base/src/device.rs、device_view.rs) と同じ規則。
import type { Entity, Project } from "../ipc";

export type TagStyle = "plain" | "aspects";
export type PrefixSet = "standard" | "japanese";
export interface Tag {
  function?: string;
  location?: string;
  product: string;
}

/** `=機能+位置-参照記号`。入力していない機能と位置は省く。 */
export function designation(tag: Tag): string {
  return `${tag.function ? `=${tag.function}` : ""}${tag.location ? `+${tag.location}` : ""}-${tag.product}`;
}

/** 図面に書く文字。 */
export function tagText(style: TagStyle | undefined, tag: Tag): string {
  return style === "aspects" ? designation(tag) : tag.product;
}

/** 参照記号の文字を、機能と位置、参照記号に分ける。指定していない機能と位置はnull。 */
export function parseTag(style: TagStyle | undefined, text: string): { aspects: { function: string; location: string } | null; product: string } {
  const trimmed = text.trim();
  const found = style === "aspects" ? /^(?:=([^=+-]*))?(?:\+([^=+-]*))?-(.+)$/.exec(trimmed) : null;
  return found
    ? { aspects: { function: found[1] ?? "", location: found[2] ?? "" }, product: found[3] }
    : { aspects: null, product: trimmed };
}

const JAPANESE: Record<string, string> = {
  contactor_3p: "MC",
  relay_coil: "CR",
  relay_contact_no: "CR",
  relay_contact_nc: "CR",
  relay_contact_co: "CR",
  breaker_1p: "MCCB",
  breaker_2p: "MCCB",
  breaker_3p: "MCCB",
  lamp: "PL",
  timer_on_coil: "TLR",
  timer_off_coil: "TLR",
  timer_on_contact_no: "TLR",
  timer_off_contact_no: "TLR",
  timer_on_contact_nc: "TLR",
  timer_off_contact_nc: "TLR",
  timer_on_contact_co: "TLR",
  timer_off_contact_co: "TLR",
  thermal_overload_3p: "THR",
  thermal_overload_contact_nc: "THR",
  thermal_overload_contact_no: "THR",
};

/** 新しく置く部品の接頭文字。`library`はシンボル定義の接頭文字。 */
export function prefixFor(set: PrefixSet | undefined, symbolId: string, library: string): string {
  return set === "japanese" ? (JAPANESE[symbolId] ?? library) : library;
}

/** 図面 (比較用のシートを除く) にシンボルのあるデバイスのid。 */
function placedIds(project: Project): Set<string> {
  const ids = new Set<string>();
  for (const sheet of project.sheets) {
    if (sheet.variant_of) continue;
    for (const e of Object.values(sheet.entities)) if (e.kind === "symbol" && e.device) ids.add(e.device);
  }
  return ids;
}

/** 参照記号だけでは区別できないデバイスの組 (機能と位置を付けた表示の一覧)。 */
export function plainCollisions(project: Project): string[][] {
  const byProduct = new Map<string, Set<string>>();
  for (const id of placedIds(project)) {
    const device = project.devices?.[id];
    if (!device || device.kind === "cable") continue;
    const list = byProduct.get(device.tag.product) ?? new Set<string>();
    byProduct.set(device.tag.product, list.add(designation(device.tag)));
  }
  return [...byProduct.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .filter(([, list]) => list.size > 1)
    .map(([, list]) => [...list].sort());
}

/** 参照記号だけの形式でも、区別できないデバイスのシンボルは`+MP1-K1`にした名前 (計算ケースやメッセージに書く)。 */
export function shownReference(project: Project | null | undefined, symbol: { reference: string; device?: string | null }): string {
  const device = symbol.device ? project?.devices?.[symbol.device] : undefined;
  if (!project || !device || project.tag_style === "aspects") return symbol.reference;
  const same = [...placedIds(project)].some((id) => {
    const other = project.devices?.[id];
    return other && other.kind !== "cable" && other.tag.product === device.tag.product && designation(other.tag) !== designation(device.tag);
  });
  return same ? designation(device.tag) : symbol.reference;
}

/**
 * 参照記号の文字でまとめる処理 (接点表、相互参照、デバイスの一覧) が読む図面。参照記号だけの形式で
 * 区別できないデバイスのシンボルだけ、参照記号を`+MP1-K1`にする。区別の要らない図面はそのまま返す。
 */
export function distinctView(project: Project): Project {
  const devices = Object.values(project.devices ?? {});
  if (project.tag_style === "aspects" || !devices.some((d) => d.tag.function || d.tag.location)) return project;
  const split = new Set(plainCollisions(project).flat());
  if (!split.size) return project;
  const full = (e: Entity): Entity => {
    const device = e.kind === "symbol" && e.device ? project.devices?.[e.device] : undefined;
    return e.kind === "symbol" && device && split.has(designation(device.tag)) ? { ...e, reference: designation(device.tag) } : e;
  };
  return {
    ...project,
    sheets: project.sheets.map((s) => ({
      ...s,
      entities: Object.fromEntries(Object.entries(s.entities).map(([id, e]) => [id, full(e)])),
    })),
  };
}
