// 作図領域の右クリックメニュー (画面01) の項目と、画面の端での位置。
import { describe, expect, it } from "vitest";
import { canvasMenuGroups, menuPosition, type CanvasMenuItem, type CanvasMenuState } from "./canvasMenu";

const ids = (state: CanvasMenuState) => canvasMenuGroups(state).map((g) => g.map((i) => i.id));
const disabled = (state: CanvasMenuState) =>
  canvasMenuGroups(state).flat().filter((i: CanvasMenuItem) => i.disabled).map((i) => i.id);
const selection = (extra: Partial<Extract<CanvasMenuState, { kind: "selection" }>> = {}): CanvasMenuState => ({
  kind: "selection",
  transform: { rotate: true, mirrorX: true, mirrorY: true },
  panelSheet: false,
  wireItems: [],
  ...extra,
});

describe("drawing area context menu", () => {
  // ja: 部品を選択中は、回転と反転、切り取りから削除、選択範囲を表示とプロパティを順に出し、削除は危険の色にする
  it("lists the items for a selection", () => {
    expect(ids(selection())).toEqual([
      ["rotate", "mirrorX", "mirrorY"],
      ["cut", "copy", "duplicate", "delete"],
      ["revealSelection", "properties"],
    ]);
    const items = canvasMenuGroups(selection()).flat();
    expect(items.map((i) => i.key)).toEqual(["R", "X", "Y", "Cmd+X", "Cmd+C", "Cmd+D", "Del", undefined, undefined]);
    expect(items.filter((i) => i.danger).map((i) => i.id)).toEqual(["delete"]);
  });

  // ja: 回転できない選択では回転を無効にし、盤レイアウトシートでは切り取り、コピー、複製を無効にする
  it("disables what cannot be done", () => {
    expect(disabled(selection({ transform: { rotate: false, mirrorX: true, mirrorY: true } }))).toEqual(["rotate"]);
    expect(disabled(selection({ panelSheet: true }))).toEqual(["cut", "copy", "duplicate"]);
  });

  // ja: 配線だけを選んでいるときは、線番と接続の項目を先に出す
  it("puts the wire number items first for wires", () => {
    const wireItems = [{ kind: "edit" as const, disabled: true, ids: [] }, { kind: "auto" as const, disabled: false, ids: [] }];
    expect(ids(selection({ wireItems }))[0]).toEqual(["edit", "auto"]);
    expect(canvasMenuGroups(selection({ wireItems }))[0][0]).toMatchObject({ label: "wireNumbers.menu.edit", key: "F2", disabled: true });
  });

  // ja: 配線の作図中は、確定、1点戻す、キャンセルだけを出す
  it("lists finish, step back and cancel while drawing", () => {
    expect(ids({ kind: "drawing" })).toEqual([["confirm", "backOne", "cancel"]]);
  });

  // ja: 何も選んでいないときは貼り付け、すべて選択、全体表示を出し、貼るものが無い図面や空の図面では無効にする
  it("disables paste and select all when there is nothing for them", () => {
    expect(ids({ kind: "empty", canPaste: true, hasEntities: true })).toEqual([["paste", "selectAll"], ["fitAll"]]);
    expect(disabled({ kind: "empty", canPaste: true, hasEntities: true })).toEqual([]);
    expect(disabled({ kind: "empty", canPaste: false, hasEntities: false })).toEqual(["paste", "selectAll"]);
  });

  // ja: 画面の右と下の端では反対側へ開き、画面より大きいメニューも左上からはみ出さない
  it("opens towards the inside at the window edges", () => {
    expect(menuPosition(100, 100, 200, 300, 1280, 800)).toEqual({ left: 100, top: 100 });
    expect(menuPosition(1270, 790, 200, 300, 1280, 800)).toEqual({ left: 1070, top: 490 });
    expect(menuPosition(150, 100, 200, 900, 300, 800)).toEqual({ left: 4, top: 4 });
  });
});
