// 未保存の変更の確認 (ダイアログの開閉と答え) の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it } from "vitest";
import { useUnsavedConfirmStore } from "./unsavedConfirm";

describe("unsaved changes confirmation", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 確認を求めると、文書名を持ってダイアログが開き、選んだ答えが返る
  it("opens with the document name and resolves with the chosen answer", async () => {
    const confirm = useUnsavedConfirmStore();
    const answer = confirm.ask("panel.mdkproj");
    expect(confirm.name).toBe("panel.mdkproj");
    confirm.answer("discard");
    expect(await answer).toBe("discard");
    expect(confirm.name).toBeNull();
  });

  // ja: 確認の表示中に重ねて求められた確認は、キャンセルになる
  it("answers a second request with cancel while one is pending", async () => {
    const confirm = useUnsavedConfirmStore();
    const first = confirm.ask("a.mdkproj");
    expect(await confirm.ask("b.mdkproj")).toBe("cancel");
    expect(confirm.name).toBe("a.mdkproj");
    confirm.answer("save");
    expect(await first).toBe("save");
  });
});
