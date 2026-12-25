// タイトルバーの保存状態と文書名の仕様テスト。
import { describe, expect, it } from "vitest";
import { documentName, saveStateOf } from "./saveState";

describe("title bar save state", () => {
  // ja: ファイルを開いていて変更が無ければ「保存済み」になる
  it("is saved when a file is open and unchanged", () => {
    expect(saveStateOf("/work/a.mdkproj", false)).toBe("saved");
  });

  // ja: 変更があれば、保存先が未定でも「未保存」になる
  it("is unsaved when there are changes, even without a file", () => {
    expect(saveStateOf("/work/a.mdkproj", true)).toBe("unsaved");
    expect(saveStateOf(null, true)).toBe("unsaved");
  });

  // ja: 一度も保存していない変更の無い図面には、状態を表示しない
  it("shows nothing for a new drawing that has no changes", () => {
    expect(saveStateOf(null, false)).toBeNull();
  });

  // ja: 文書名は開いているファイル名で、無ければプロジェクト名に拡張子を付ける
  it("uses the file name, or the project name with the extension", () => {
    expect(documentName("a.mdkproj", "panel", "Untitled")).toBe("a.mdkproj");
    expect(documentName(null, "panel", "Untitled")).toBe("panel.mdkproj");
    expect(documentName(null, "", "Untitled")).toBe("Untitled.mdkproj");
  });

  // ja: 変更のあとに自動保存できていれば「自動保存済み」になる
  it("shows autosaved when the unsaved changes are already autosaved", () => {
    expect(saveStateOf("/work/a.mdkproj", true, { autosaved: true })).toBe("autosaved");
    expect(saveStateOf(null, true, { autosaved: true })).toBe("autosaved");
  });

  // ja: 未保存の変更があるときに保存に失敗すると、「自動保存済み」より先に「保存できませんでした」になる
  it("shows the failure first while there are unsaved changes", () => {
    expect(saveStateOf("/work/a.mdkproj", true, { failed: true, autosaved: true })).toBe("failed");
  });

  // ja: 保存に失敗しても、未保存の変更が無ければ「保存できませんでした」にはならない
  it("does not show the failure when nothing is unsaved", () => {
    expect(saveStateOf("/work/a.mdkproj", false, { failed: true })).toBe("saved");
    expect(saveStateOf(null, false, { failed: true })).toBeNull();
  });
});
