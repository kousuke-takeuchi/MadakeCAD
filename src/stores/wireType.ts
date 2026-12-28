// 次に引く配線の線色と線径 (画面01「現在の電線種別」)。利用者ごとの設定で、左パネルの幅などと同じく
// このPCの localStorage に残す。プロジェクトファイルには書かない。

import { defineStore } from "pinia";
import { colorKeyOf } from "./wireParts";

/** 選べる線径 (sq)。画面01の並び。 */
export const WIRE_SQ_CHOICES = [0.3, 0.5, 0.75, 1.25, 2, 3.5, 5.5, 8, 14, 22, 38, 60, 100] as const;
/** 選べる線色。画面01の並びの後ろに、プロパティで選べる残りの2色を置く。 */
export const WIRE_COLOR_CHOICES = [
  "black", "white", "red", "green", "yellow", "blue", "brown", "orange", "gray", "purple", "pink", "light_blue",
] as const;
/** 「最近使った電線」に残す件数。 */
export const RECENT_WIRE_TYPES = 3;
/** localStorage の保存キー。 */
export const WIRE_TYPE_KEY = "madake.wireType";

export interface WireType {
  color: string;
  sq: number;
}

const DEFAULT_TYPE: WireType = { color: "red", sq: 0.75 };

const isWireType = (v: unknown): v is WireType => {
  const w = v as WireType | null;
  return !!w && typeof w.color === "string" && w.color !== "" && typeof w.sq === "number" && Number.isFinite(w.sq) && w.sq > 0;
};

/** 保存した内容を読む。読めない・壊れている部分は既定値にする。 */
function load(): WireType & { recent: WireType[] } {
  let saved: unknown = null;
  try {
    saved = JSON.parse(globalThis.localStorage?.getItem(WIRE_TYPE_KEY) ?? "null");
  } catch {
    saved = null;
  }
  const current = isWireType(saved) ? saved : DEFAULT_TYPE;
  const list = (saved as { recent?: unknown } | null)?.recent;
  const recent = Array.isArray(list) ? list.filter(isWireType).slice(0, RECENT_WIRE_TYPES) : [];
  return { color: current.color, sq: current.sq, recent: recent.map((r) => ({ color: r.color, sq: r.sq })) };
}

export const useWireTypeStore = defineStore("wireType", {
  state: load,
  actions: {
    save() {
      try {
        globalThis.localStorage?.setItem(WIRE_TYPE_KEY, JSON.stringify(this.$state));
      } catch {
        // 保存できない環境では、この起動の間だけ覚える
      }
    },
    /** 次に引く配線の線色と線径を変える。指定しない方は今のまま。 */
    choose(type: Partial<WireType>) {
      if (type.color) this.color = type.color;
      if (type.sq !== undefined && type.sq > 0) this.sq = type.sq;
      this.save();
    },
    /** 図面の配線の線色と線径を取得する。色名は一覧のキーへそろえ、未指定の項目は今のまま。 */
    takeFrom(wire: { color?: string; sq?: number }) {
      const color = wire.color?.trim();
      this.choose({ color: color ? (colorKeyOf(color) ?? color) : undefined, sq: wire.sq });
    },
    /** 引いた配線の種類を「最近使った電線」の先頭へ置く。反映を待つ間に今の種類が変わっても、引いた種類を残す。 */
    used(type?: WireType) {
      const now = { color: type?.color ?? this.color, sq: type?.sq ?? this.sq };
      this.recent = [now, ...this.recent.filter((r) => r.color !== now.color || r.sq !== now.sq)].slice(0, RECENT_WIRE_TYPES);
      this.save();
    },
  },
});
