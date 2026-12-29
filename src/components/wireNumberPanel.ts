// 線番のプロパティ欄 (画面33) の判断: 入力した内容から送るコマンドを決める。
import type { Command, WireNumberEntry, WireNumberInfo } from "../ipc";

export type NumberState = WireNumberEntry["state"];

/** 入力欄の内容。 */
export interface NumberDraft {
  wireId: string;
  /** 入力欄の番号。 */
  text: string;
  /** 入力欄に最初に出した番号。 */
  shown: string;
  /** 状態の欄で選んでいる値。 */
  state: NumberState;
  /** いまの状態 (番号が無ければ null)。 */
  current: NumberState | null;
  allowDuplicate: boolean;
}

/** 入力欄の番号と状態、最初に出していた値。 */
export interface NumberFields {
  text: string;
  shown: string;
  state: NumberState;
  shownState: NumberState;
}

/** 図面が変わったときの欄の内容。入力した番号と選び直した状態は、適用するまで残す。 */
export function refreshed(fields: NumberFields, entry: Pick<WireNumberEntry, "text" | "state"> | null): NumberFields {
  const shown = entry?.text ?? "";
  const shownState = entry?.state ?? "auto";
  return {
    text: fields.text === fields.shown ? shown : fields.text,
    shown,
    state: fields.state === fields.shownState ? shownState : fields.state,
    shownState,
  };
}

/** 確定した番号の変更の確認に出す内容。`state` は変更のあとの状態 (番号を削除するときは null)。 */
export interface NumberConfirm {
  from: string;
  to: string;
  wires: number;
  state: NumberState | null;
  command: Command;
}

export type NumberPlan =
  | { kind: "none" }
  | { kind: "duplicate"; number: string }
  | { kind: "send"; command: Command }
  | ({ kind: "confirm" } & NumberConfirm);

/** ネットに番号を1つ付けるコマンド。確定した番号が変わる・無くなるときは確認を求める。 */
function planSet(wireId: string, text: string, state: NumberState, allowDuplicate: boolean, info: WireNumberInfo): NumberPlan {
  // 続けて押した2回目など、もう図面がその番号と状態になっていれば送らない
  const done = text ? info.numbers.length === 1 && info.numbers[0].text === text && info.numbers[0].state === state : !info.numbers.length;
  if (done) return { kind: "none" };
  const command = {
    type: "set_wire_number" as const,
    anchors: [wireId],
    text,
    ...(text ? { state } : {}),
    allow_duplicate: allowDuplicate,
  };
  const lost = info.numbers.filter((n) => n.state === "issued" && n.text !== text).map((n) => n.text);
  if (!lost.length) return { kind: "send", command };
  return {
    kind: "confirm",
    from: lost.join(", "),
    to: text,
    wires: info.net_wires,
    state: text ? state : null,
    command: { ...command, change_issued: true },
  };
}

/** `info` は入力した番号を指定して問い合わせた答え (重複の判定に使う)。 */
export function planNumberApply(draft: NumberDraft, info: WireNumberInfo): NumberPlan {
  const text = draft.text.trim();
  const retyped = text !== draft.shown.trim();
  const restated = draft.current !== null && draft.state !== draft.current;
  if (!retyped) {
    if (!restated) return { kind: "none" };
    const ids = info.numbers.filter((n) => n.state !== draft.state).map((n) => n.id);
    if (!ids.length) return { kind: "none" };
    return { kind: "send", command: { type: "set_wire_number_state", ids, state: draft.state } };
  }
  if (text && info.duplicate && !draft.allowDuplicate) return { kind: "duplicate", number: text };
  // 打ち込んだ番号は手動。状態も選び直したときと、確定した番号は、欄の状態のまま
  const state = restated || draft.current === "issued" ? draft.state : "manual";
  return planSet(draft.wireId, text, state, draft.allowDuplicate, info);
}

/** 1つのネットに番号が2つあるときの「そろえる」。無くなる番号も確定しているときは確認を求める。 */
export function planUnify(wireId: string, info: WireNumberInfo): NumberPlan {
  const [first] = info.numbers;
  return planSet(wireId, first.text, first.state, true, info);
}

/** 1つの番号が2つのネットにあるときの「新しい線番を付ける」。確定した番号は変えられない。 */
export function sharedCommand(sheetId: string, wireId: string, state: NumberState): Command | null {
  if (state === "issued") return null;
  const mode = state === "manual" ? "renumber" : "except_manual";
  return { type: "renumber_wires", sheet_id: sheetId, wires: [wireId], mode };
}

/** 選んだものの値がそろっていればその値。違う・無いときは null。 */
export function commonValue<T>(values: readonly T[]): T | null {
  return values.length && values.every((v) => v === values[0]) ? values[0] : null;
}
