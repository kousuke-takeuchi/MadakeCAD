// 「文字」のプロパティの変更の仕様テスト。
import { describe, expect, it } from "vitest";
import type { Entity } from "../ipc";
import { textEdit } from "./textEdit";

const text = { kind: "text", id: "t1", at: { x: 1, y: 2 }, text: "A", height: 3.5, rotation: 0 } as Extract<Entity, { kind: "text" }>;

describe("text property edits", () => {
  // ja: 文字高や回転の変更は、1回の更新になる
  it("turns a changed field into one update", () => {
    expect(textEdit("s1", text, { rotation: 90 })).toEqual({ type: "update_entity", sheet_id: "s1", entity: { ...text, rotation: 90 } });
  });

  // ja: 値が変わらなければ、編集しない
  it("makes no edit when nothing changes", () => {
    expect(textEdit("s1", text, { height: 3.5, bold: false, anchor: "start" })).toBeNull();
    expect(textEdit("s1", text, { color: "default" })).toBeNull();
  });

  // ja: 色を標準に戻すと、色の指定なしで保存する
  it("stores the default colour as no colour", () => {
    const command = textEdit("s1", { ...text, color: "accent" }, { color: "default" });
    expect(command).toMatchObject({ entity: { color: null } });
  });
});
