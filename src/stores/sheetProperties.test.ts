// シートのプロパティの状態の仕様。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { i18n } from "../i18n";
import { useDocumentStore } from "./document";
import { useSheetPropertiesStore } from "./sheetProperties";

const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

const sheet = (id: string, name: string) => ({
  id, name, size: "A3", orientation: "Landscape", title_block: { title: "制御盤" }, entities: {},
});

beforeEach(() => {
  setActivePinia(createPinia());
  useDocumentStore().project = { sheets: [sheet("s1", "電源回路"), sheet("s2", "制御回路")] } as never;
});

function open() {
  const batch = vi.fn().mockResolvedValue(undefined);
  useDocumentStore().executeBatch = batch;
  const props = useSheetPropertiesStore();
  props.openFor("s2");
  return { props, batch };
}

describe("sheet properties store", () => {
  // ja: 適用は変えた項目を1回の編集として実行し、ダイアログを開いたままにする
  it("applies the changes as one edit and stays open", async () => {
    const { props, batch } = open();
    props.set("name", "操作回路");
    props.set("tb.drawn", "試験");
    expect(await props.apply()).toBe(true);
    expect(batch).toHaveBeenCalledTimes(1);
    expect(batch.mock.calls[0][0]).toHaveLength(2);
    expect(props.open).toBe(true);
  });

  // ja: OKは反映して閉じ、閉じる (キャンセル) は何も送らない
  it("closes after OK and sends nothing on cancel", async () => {
    const { props, batch } = open();
    props.set("name", "操作回路");
    props.close();
    expect(batch).not.toHaveBeenCalled();
    props.openFor("s2");
    expect(props.value("name")).toBe("制御回路");
    props.set("name", "操作回路");
    await props.ok();
    expect(batch).toHaveBeenCalledTimes(1);
    expect(props.open).toBe(false);
  });

  // ja: 空の名前と、ほかのシートと同じ名前は、理由を表示して反映しない
  it("refuses an empty or duplicate name", async () => {
    const { props, batch } = open();
    props.set("name", "  ");
    expect(props.nameError).toBe("シート名を入力してください。");
    props.set("name", " 電源回路 ");
    expect(props.nameError).toBe("同じ名前のシートがあります。");
    expect(await props.apply()).toBe(false);
    expect(batch).not.toHaveBeenCalled();
  });

  // ja: 開いている間にほかの利用側が名前を変えると、触っていない欄は新しい値を表示し、上書きしない
  it("follows a rename made elsewhere for an untouched field", async () => {
    const { props, batch } = open();
    useDocumentStore().project!.sheets[1].name = "エージェントの名前";
    expect(props.value("name")).toBe("エージェントの名前");
    props.set("tb.drawn", "試験");
    await props.apply();
    expect(batch.mock.calls[0][0].map((c: { type: string }) => c.type)).toEqual(["set_title_block"]);
  });

  // ja: 開いている間にシートが削除されると、OKと適用は使えない
  it("cannot apply after the sheet is deleted", async () => {
    const { props, batch } = open();
    props.set("name", "操作回路");
    useDocumentStore().project!.sheets.splice(1, 1);
    expect(props.sheet).toBeNull();
    expect(props.canApply).toBe(false);
    await props.ok();
    expect(batch).not.toHaveBeenCalled();
    expect(props.open).toBe(true);
  });

  // ja: 反映している間に入力した内容は、反映が終わっても残り、OKでも閉じない
  it("keeps what is typed while the changes are being saved", async () => {
    const { props, batch } = open();
    let finish!: () => void;
    batch.mockReturnValue(new Promise<void>((r) => (finish = r)));
    props.set("name", "操作回路");
    props.set("tb.drawn", "試験");
    const saved = props.ok();
    props.set("tb.drawn", "試験2");
    finish();
    await saved;
    expect(props.edits).toEqual({ "tb.drawn": "試験2" });
    expect(props.open).toBe(true);
  });

  // ja: 反映している間に閉じて別のシートで開き直すと、前の結果は新しいダイアログに影響しない
  it("does not let an earlier save touch a dialog opened for another sheet", async () => {
    const { props, batch } = open();
    let fail!: (e: string) => void;
    batch.mockReturnValue(new Promise<void>((_, r) => (fail = r)));
    props.set("name", "操作回路");
    const saved = props.ok();
    props.close();
    props.openFor("s1");
    props.set("tb.drawn", "試験");
    fail("refused");
    await saved;
    expect([props.sheetId, props.error, props.value("tb.drawn")]).toEqual(["s1", "", "試験"]);
    expect(props.canApply).toBe(true);
  });

  // ja: 断られた理由は日本語の文で表示し、内部の英語の文は表示しない
  it.each([
    ["invalid command: 同じ名前のシートがあります。", "同じ名前のシートがあります。"],
    ["sheet not found: 1234", i18n.global.t("failure.generic", {}, { locale: "ja" })],
  ])("shows a reason the user can read: %s", async (raw, shown) => {
    const { props, batch } = open();
    batch.mockRejectedValue(raw);
    props.set("name", "操作回路");
    await props.apply();
    expect(props.error).toBe(shown);
  });

  // ja: 断られた編集は理由を表示し、入力を残して開いたままにする
  it("keeps the input and shows the reason when the edit is refused", async () => {
    const { props, batch } = open();
    batch.mockRejectedValue("refused");
    props.set("name", "操作回路");
    await props.ok();
    expect(props.error).toBe(i18n.global.t("failure.generic"));
    expect(props.open).toBe(true);
    expect(props.value("name")).toBe("操作回路");
  });
});
