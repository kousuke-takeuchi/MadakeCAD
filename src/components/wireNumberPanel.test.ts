// 線番のプロパティ欄 (画面33) が送るコマンドと確認の仕様テスト。
import { describe, expect, it } from "vitest";
import { commonValue, planNumberApply, sharedCommand, unifyCommand, type NumberDraft } from "./wireNumberPanel";
import type { WireNumberInfo } from "../ipc";

const entry = (id: string, text: string, state: "auto" | "manual" | "issued" = "auto") => ({ id, text, state, seq: 1 });
const info = (over: Partial<WireNumberInfo> = {}): WireNumberInfo => ({
  numbers: [entry("n1", "101")],
  net_wires: 5,
  shared_nets: 1,
  duplicate: false,
  supply_name: null,
  ...over,
});
const draft = (over: Partial<NumberDraft> = {}): NumberDraft => ({
  wireId: "w1",
  text: "101",
  shown: "101",
  state: "auto",
  current: "auto",
  allowDuplicate: false,
  ...over,
});

describe("planNumberApply", () => {
  // ja: 番号も状態も変えていなければ何も送らない
  it("sends nothing when neither the number nor the state changes", () => {
    expect(planNumberApply(draft(), info())).toEqual({ kind: "none" });
  });

  // ja: 番号を打ち替えると、手動の番号としてネットに付ける
  it("sets a typed number as a manual number", () => {
    expect(planNumberApply(draft({ text: " 110 " }), info())).toEqual({
      kind: "send",
      command: { type: "set_wire_number", anchors: ["w1"], text: "110", state: "manual", allow_duplicate: false },
    });
  });

  // ja: 番号と状態を一緒に変えると、選んだ状態で付ける
  it("uses the chosen state when the number and the state both change", () => {
    const plan = planNumberApply(draft({ text: "110", state: "issued" }), info());
    expect(plan).toMatchObject({ kind: "send", command: { state: "issued" } });
  });

  // ja: ほかのネットで使っている番号は、重複を許可するまで送らない
  it("holds a duplicate number until duplicates are allowed", () => {
    const used = info({ duplicate: true });
    expect(planNumberApply(draft({ text: "102" }), used)).toEqual({ kind: "duplicate", number: "102" });
    expect(planNumberApply(draft({ text: "102", allowDuplicate: true }), used)).toMatchObject({
      kind: "send",
      command: { allow_duplicate: true },
    });
  });

  // ja: 確定した番号の変更は確認を求め、状態は確定のまま
  it("asks before changing an issued number and keeps it issued", () => {
    const plan = planNumberApply(draft({ text: "110", state: "issued", current: "issued" }), info());
    expect(plan).toEqual({
      kind: "confirm",
      from: "101",
      to: "110",
      wires: 5,
      command: { type: "set_wire_number", anchors: ["w1"], text: "110", state: "issued", allow_duplicate: false },
    });
  });

  // ja: 状態だけを変えると、ネットの番号すべての状態を変える
  it("changes only the state of every number on the net", () => {
    const two = info({ numbers: [entry("n1", "101"), entry("n2", "108")] });
    expect(planNumberApply(draft({ state: "issued" }), two)).toEqual({
      kind: "send",
      command: { type: "set_wire_number_state", ids: ["n1", "n2"], state: "issued" },
    });
  });

  // ja: 番号を空にすると、ネットの番号を消す
  it("clears the number when the field is emptied", () => {
    expect(planNumberApply(draft({ text: "" }), info())).toEqual({
      kind: "send",
      command: { type: "set_wire_number", anchors: ["w1"], text: "", allow_duplicate: false },
    });
  });
});

describe("unifyCommand", () => {
  // ja: 「そろえる」は、表示している番号とその状態をネット全体に付ける
  it("puts the shown number and its state on the whole net", () => {
    const two = info({ numbers: [entry("n1", "102", "manual"), entry("n2", "108")] });
    expect(unifyCommand("w1", two)).toEqual({
      type: "set_wire_number",
      anchors: ["w1"],
      text: "102",
      state: "manual",
      allow_duplicate: true,
    });
  });
});

describe("sharedCommand", () => {
  // ja: 「新しい線番を付ける」は選んだ配線のネットだけを採番し、手動の番号は置き換える方式で送る
  it("renumbers only the chosen net, replacing a manual number", () => {
    expect(sharedCommand("s1", "w1", "auto")).toEqual({ type: "renumber_wires", sheet_id: "s1", wires: ["w1"], mode: "except_manual" });
    expect(sharedCommand("s1", "w1", "manual")).toMatchObject({ mode: "renumber" });
  });

  // ja: 確定した番号には「新しい線番を付ける」を出さない
  it("is not offered for an issued number", () => {
    expect(sharedCommand("s1", "w1", "issued")).toBeNull();
  });
});

describe("commonValue", () => {
  // ja: 複数選択の値がそろっていればその値、違えば「複数」になる
  it("returns the shared value of a selection, or null when they differ", () => {
    expect(commonValue(["1", "1"])).toBe("1");
    expect(commonValue(["1", "2"])).toBeNull();
    expect(commonValue([])).toBeNull();
  });
});
