// 配線の引き直しと部品の並べ直し (画面05) の入力の読み方と、結果の知らせ方。

import { isComposingKey } from "../composables/composingKey";
import type { ArrangeReply, RerouteReply } from "../ipc";

/** 日本語入力の変換を取り消すEscは、ダイアログを閉じる操作にしない (ダイアログの`@keydown`に使う)。 */
export function keepImeEscape(ev: KeyboardEvent) {
  if (ev.key === "Escape" && isComposingKey(ev)) ev.stopPropagation();
}

/** 「指定したネット」の入力を名前の並びにする (区切りは「,」「、」「，」)。同じ名前は1回。 */
export function parseNets(text: string): string[] {
  return [...new Set(text.split(/[,、，]/).map((n) => n.trim()).filter(Boolean))];
}

/** 入力した名前のうち、シートのネットに無いもの。 */
export function unknownNets(names: readonly string[], sheetNets: readonly string[]): string[] {
  return names.filter((n) => !sheetNets.includes(n));
}

/** 全角の数字と記号を半角にして読む (日本語入力のまま入力した値)。読めなければNaN。 */
export function parseWidth(text: string): number {
  const half = text.normalize("NFKC").trim();
  return /^\d+(\.\d+)?$/.test(half) ? Number(half) : NaN;
}

/** 通り道の幅の誤り (i18nの鍵)。誤りがなければ空。 */
export function widthError(text: string): "" | "number" | "multiple" | "range" {
  const value = parseWidth(text);
  if (Number.isNaN(value)) return "number";
  if (Math.abs(value / 2.5 - Math.round(value / 2.5)) > 1e-9) return "multiple";
  return value < 2.5 || value > 50 ? "range" : "";
}

/** 結果の知らせ。文言は`autoTools.result.<key>`。 */
export interface Outcome {
  kind: "ok" | "warn" | "info";
  title: string;
  body: { key: string; count?: number; total?: number }[];
}

export function rerouteOutcome(reply: RerouteReply): Outcome {
  const { target, changed } = reply.wires;
  const noRoute = reply.no_route_wires.length;
  const kept = reply.kept_wires.length;
  const counts = changed ? [{ key: "rerouteCounts", count: changed, total: target }] : [];
  if (noRoute || kept) {
    return {
      kind: "warn",
      title: "rerouteSomeTitle",
      body: [
        ...(noRoute ? [{ key: "noRoute", count: noRoute }] : []),
        ...(kept ? [{ key: "kept", count: kept }] : []),
        ...counts,
      ],
    };
  }
  if (changed) return { kind: "ok", title: "rerouteTitle", body: counts };
  return { kind: "info", title: "unchangedTitle", body: [{ key: target ? "sameRoute" : "noWires" }] };
}

export function arrangeOutcome(reply: ArrangeReply): Outcome {
  if (!reply.moved && !reply.routed.length) return { kind: "info", title: "unchangedTitle", body: [{ key: "sameLayout" }] };
  const body = [{ key: reply.moved ? "arranged" : "rerouted", count: reply.moved }];
  if (!reply.labelled.length) return { kind: "ok", title: "arrangeTitle", body };
  return { kind: "warn", title: "arrangeTitle", body: [...body, { key: "labelled", count: reply.labelled.length }] };
}
