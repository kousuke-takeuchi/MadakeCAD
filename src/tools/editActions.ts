// リボン、右クリックメニュー、ステータスバーから使う編集と表示の操作の、状態を持たない判定 (画面01、02)。
import type { Entity, Sheet } from "../ipc";
import { transformEntity, type Transform } from "./connectedTransform";

/** 1つだけ選んだときは、自分の位置を中心に位置だけを変えるため、回転も反転も見た目が変わらない種類。 */
const FIXED_ALONE: ReadonlySet<Entity["kind"]> = new Set(["text", "junction", "panel_legend", "wire_legend", "nameplate"]);

export type TransformKind = "rotate" | "mirror_x" | "mirror_y";

/**
 * いまのツールと選択で、回転・反転ができるか。配置の途中は、置くものの向きが変わる。
 * 選択ツールでは、変換を受け付ける要素が1つ以上あればできる (DINレールの回転などはできない)。
 */
export function canTransform(tool: string, sheet: Sheet | null, selection: ReadonlySet<string>, kind: TransformKind): boolean {
  if (tool === "place" || tool === "macro") return true;
  if (tool === "footprint") return kind === "rotate";
  if (tool !== "select" || !sheet) return false;
  const picked = [...selection].flatMap((id) => sheet.entities[id] ?? []);
  if (picked.length === 1 && FIXED_ALONE.has(picked[0].kind)) return false;
  const together = new Set(selection);
  const t: Transform = { kind, pivot: { x: 0, y: 0 } };
  return picked.some((e) => transformEntity(e, t, undefined, together) !== null);
}

/** 倍率100%のときの 1mm あたりの px 数。 */
const PX_PER_MM_AT_100 = 4;

/** ステータスバーに出す倍率 (%)。盤レイアウトは用紙に対する倍率 (尺度の分母を掛ける)。 */
export function zoomPercentOf(scale: number, sheetScale: number): number {
  return Math.round(((scale * sheetScale) / PX_PER_MM_AT_100) * 100);
}

/** 指定の倍率 (%) にするための 1mm あたりの px 数。 */
export function scaleOfPercent(percent: number, sheetScale: number): number {
  return (percent / 100) * (PX_PER_MM_AT_100 / sheetScale);
}

/** 倍率メニューに出す倍率。 */
export const ZOOM_PRESETS = [50, 100, 200, 400] as const;
