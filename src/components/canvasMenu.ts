// 作図領域の右クリックメニュー (画面01) の項目の組み立て。状態は呼び出し側が渡す。
import type { WireMenuItem } from "./wireNumberStates";

export type CanvasMenuId =
  | "rotate"
  | "mirrorX"
  | "mirrorY"
  | "cut"
  | "copy"
  | "duplicate"
  | "delete"
  | "revealSelection"
  | "properties"
  | "confirm"
  | "backOne"
  | "cancel"
  | "paste"
  | "selectAll"
  | "fitAll";

export interface CanvasMenuItem {
  /** 選んだときに呼び出し側が見る値。線番の項目 (画面33) は`wire`を持つ。 */
  id: CanvasMenuId | WireMenuItem["kind"];
  /** 表示名のi18nキー。 */
  label: string;
  /** ショートカット表記 (カタログと同じ`Cmd+`の形)。 */
  key?: string;
  disabled?: boolean;
  danger?: boolean;
  wire?: WireMenuItem;
}

export type CanvasMenuState =
  /** 配線を描いている途中。 */
  | { kind: "drawing" }
  /** 何か選んでいる。 */
  | {
      kind: "selection";
      /** 回転、左右反転、上下反転ができるか。 */
      transform: { rotate: boolean; mirrorX: boolean; mirrorY: boolean };
      /** 盤レイアウトシート (貼り付けができないので、切り取り・コピー・複製を無効にする)。 */
      panelSheet: boolean;
      /** 選択が配線だけのときの、線番と接続の項目 (画面33)。 */
      wireItems: WireMenuItem[];
    }
  /** 何も選んでいない。 */
  | { kind: "empty"; canPaste: boolean; hasEntities: boolean };

const item = (id: CanvasMenuId, rest: Omit<CanvasMenuItem, "id" | "label"> = {}): CanvasMenuItem => ({
  id,
  label: `editTools.${id}`,
  ...rest,
});

/** メニューの項目。区切り線で分ける組ごとの配列で返す。 */
export function canvasMenuGroups(state: CanvasMenuState): CanvasMenuItem[][] {
  if (state.kind === "drawing") {
    return [[item("confirm", { key: "Enter" }), item("backOne", { key: "Backspace" }), item("cancel", { key: "Esc" })]];
  }
  if (state.kind === "empty") {
    return [
      [item("paste", { key: "Cmd+V", disabled: !state.canPaste }), item("selectAll", { key: "Cmd+A", disabled: !state.hasEntities })],
      [item("fitAll", { key: "F" })],
    ];
  }
  const { transform, panelSheet } = state;
  const groups: CanvasMenuItem[][] = [];
  if (state.wireItems.length) {
    groups.push(
      state.wireItems.map((w) => ({
        id: w.kind,
        label: `wireNumbers.menu.${w.kind}`,
        key: w.kind === "edit" ? "F2" : undefined,
        disabled: w.disabled,
        wire: w,
      })),
    );
  }
  groups.push(
    [
      item("rotate", { key: "R", disabled: !transform.rotate }),
      item("mirrorX", { key: "X", disabled: !transform.mirrorX }),
      item("mirrorY", { key: "Y", disabled: !transform.mirrorY }),
    ],
    [
      item("cut", { key: "Cmd+X", disabled: panelSheet }),
      item("copy", { key: "Cmd+C", disabled: panelSheet }),
      item("duplicate", { key: "Cmd+D", disabled: panelSheet }),
      item("delete", { key: "Del", danger: true }),
    ],
    [item("revealSelection"), item("properties")],
  );
  return groups;
}

/** メニューが画面の外へ出ないように、左上の位置をずらす (右と下は反対側へ開く)。 */
export function menuPosition(
  x: number,
  y: number,
  width: number,
  height: number,
  viewWidth: number,
  viewHeight: number,
  margin = 4,
): { left: number; top: number } {
  const place = (at: number, size: number, view: number) => {
    const forward = at + size <= view - margin ? at : at - size;
    return Math.max(margin, Math.min(forward, view - size - margin));
  };
  return { left: place(x, width, viewWidth), top: place(y, height, viewHeight) };
}
