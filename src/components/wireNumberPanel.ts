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

export type NumberPlan =
  | { kind: "none" }
  | { kind: "duplicate"; number: string }
  | { kind: "send"; command: Command }
  | { kind: "confirm"; from: string; to: string; wires: number; command: Command };

/** `info` は入力した番号を指定して問い合わせた答え (重複の判定に使う)。 */
export function planNumberApply(draft: NumberDraft, info: WireNumberInfo): NumberPlan {
  const text = draft.text.trim();
  const retyped = text !== draft.shown.trim();
  const restated = draft.current !== null && draft.state !== draft.current;
  if (!retyped) {
    if (!restated) return { kind: "none" };
    const ids = info.numbers.map((n) => n.id);
    return { kind: "send", command: { type: "set_wire_number_state", ids, state: draft.state } };
  }
  if (text && info.duplicate && !draft.allowDuplicate) return { kind: "duplicate", number: text };
  // 打ち込んだ番号は手動。状態も選び直したときと、確定した番号は、欄の状態のまま
  const state = restated || draft.current === "issued" ? draft.state : "manual";
  const command: Command = {
    type: "set_wire_number",
    anchors: [draft.wireId],
    text,
    ...(text ? { state } : {}),
    allow_duplicate: draft.allowDuplicate,
  };
  if (draft.current === "issued") {
    return { kind: "confirm", from: draft.shown.trim(), to: text, wires: info.net_wires, command };
  }
  return { kind: "send", command };
}

/** 1つのネットに番号が2つあるときの「そろえる」。 */
export function unifyCommand(wireId: string, info: WireNumberInfo): Command {
  const [first] = info.numbers;
  return { type: "set_wire_number", anchors: [wireId], text: first.text, state: first.state, allow_duplicate: true };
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
