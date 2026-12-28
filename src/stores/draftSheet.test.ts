// 機能シートの下書きの仕様。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { addDevice, movePick, removeDevice } from "../components/draftSheet";
import { i18n } from "../i18n";
import { ipc, type DraftCheckResult, type DraftSourceInfo } from "../ipc";
import { useDocumentStore } from "./document";
import { useDraftSheetStore } from "./draftSheet";
import { useToastsStore } from "./toasts";
import { useVerificationStore } from "./verification";

const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

const source: DraftSourceInfo = {
  path: "/sample/source.mdkproj",
  is_open_file: false,
  devices: [
    { reference: "K1", pins: 4, placeable: true },
    { reference: "K2", pins: 4, placeable: true },
    { reference: "TB1", pins: 0, placeable: false },
  ],
  nets: ["P24", "N24"],
  marked_nets: ["N24", "P24"],
};
const passed: DraftCheckResult = { ok: true, source_nets: 2, matched: 2, missing_pins: [], extra_pins: [], split: [], merged: [] };

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
  const doc = useDocumentStore();
  doc.project = {
    sheets: [
      { id: "s1", name: "既存", entities: {} },
      { id: "new", name: "非常停止回路", entities: { e1: { kind: "symbol", reference: "K1" } } },
    ],
  } as never;
  doc.activeSheetId = "s1";
});

/** 元の図を読み込んで、作成できる入力にする。 */
async function ready() {
  vi.spyOn(ipc, "draftSource").mockResolvedValue(source);
  const draft = useDraftSheetStore();
  draft.openDialog();
  await draft.load("~/source.mdkproj");
  draft.name = "非常停止回路2";
  draft.choose("K1");
  draft.add();
  return draft;
}

describe("draft columns", () => {
  // ja: 機器は選んでいる列の下に足し、同じ機器は2回載せない
  it("adds a device to the chosen column once", () => {
    const one = addDevice([["K1"], []], 1, "K2");
    expect(one).toEqual([["K1"], ["K2"]]);
    expect(addDevice(one, 0, "K2")).toBe(one);
  });

  // ja: 機器を外し、空の列を選んで外すと列を削除する
  it("removes a device and then an empty column", () => {
    expect(removeDevice([["K1", "K2"]], { column: 0, reference: "K1" })).toEqual([["K2"]]);
    expect(removeDevice([["K1"], []], { column: 1, reference: null })).toEqual([["K1"]]);
    expect(removeDevice([[]], { column: 0, reference: null })).toEqual([[]]);
  });

  // ja: 機器を選んでいれば列の中で、列を選んでいれば列の順を入れ替え、端では何もしない
  it("moves the chosen device or column", () => {
    expect(movePick([["K1", "K2"]], { column: 0, reference: "K2" }, -1).columns).toEqual([["K2", "K1"]]);
    expect(movePick([["K1"], ["K2"]], { column: 0, reference: null }, 1)).toEqual({
      columns: [["K2"], ["K1"]], pick: { column: 1, reference: null },
    });
    expect(movePick([["K1"]], { column: 0, reference: null }, -1).columns).toEqual([["K1"]]);
  });
});

describe("draft dialog", () => {
  // ja: 元の図を指定するまで作成できず、指定と名前と機器がそろうと作成できる
  it("needs a source, a name and a device", async () => {
    expect(useDraftSheetStore().canCreate).toBe(false);
    const draft = await ready();
    expect(draft.problems).toEqual([]);
    expect(draft.autoGround).toEqual(["N24", "P24"]);
    draft.powerText = "P24";
    expect(draft.autoGround).toEqual(["N24"]);
  });

  // ja: ピンの情報がない機器は列に載せられず、理由を表示する
  it("refuses a device that cannot be placed", async () => {
    const draft = await ready();
    draft.choose("TB1");
    expect(draft.picked).toBeNull();
    expect([draft.refused, draft.refusedKey]).toEqual(["TB1", "refused"]);
  });

  // ja: リレーのように複数の図記号で描いた機器は、そのことを理由として表示する
  it("tells that a device is drawn with several symbols", async () => {
    const draft = await ready();
    draft.source = { ...source, devices: [{ reference: "K3", pins: 6, placeable: false }] };
    draft.choose("K3");
    expect([draft.refused, draft.refusedKey]).toEqual(["K3", "refusedSeveral"]);
  });

  // ja: 配線の途中に描いたコネクタの接点は、接続だけが残ることを理由として表示する
  it("tells that a connector contact is part of a wire", async () => {
    const draft = await ready();
    draft.source = { ...source, devices: [{ reference: "J7", pins: 2, placeable: false, reason: "contact" }] };
    draft.choose("J7");
    expect(draft.picked).toBeNull();
    expect([draft.refused, draft.refusedKey]).toEqual(["J7", "refusedContact"]);
  });

  // ja: 変更の通知が返事よりあとに届いても、作ったシートを表示する
  it("shows the new sheet even when the change arrives after the reply", async () => {
    const draft = await ready();
    const doc = useDocumentStore();
    const added = doc.project!.sheets.pop()!;
    vi.spyOn(ipc, "draftFunctionSheet").mockResolvedValue({ sheet_id: "new", units: 1, labelled: [], skipped_pins: [], revision: 1 });
    vi.spyOn(ipc, "checkDraftSheet").mockResolvedValue({ units: 1, check: passed });
    const created = draft.create();
    await new Promise((r) => setTimeout(r));
    expect(doc.activeSheetId).toBe("s1");
    doc.project!.sheets.push(added);
    await created;
    expect(doc.activeSheetId).toBe("new");
  });

  // ja: 場所を消すと、読み込みの途中でも「読み込み中」のままにならない
  it("stops loading when the path is cleared", async () => {
    vi.spyOn(ipc, "draftSource").mockReturnValue(new Promise(() => {}));
    const draft = useDraftSheetStore();
    draft.openDialog();
    void draft.load("/x");
    expect(draft.loading).toBe(true);
    await draft.load("");
    expect(draft.loading).toBe(false);
  });

  // ja: 作成できなかった理由は、機器と列の名前を使った文で表示する
  it.each([
    ["Column 2 is 12.5 mm taller than the drawing area: move a unit to another sheet", "2 列目が用紙に収まりません。"],
    ["Column 3 does not fit the width: the columns need 4.0 mm more", "列が用紙の幅に収まりません。"],
    ["The pin K1.13 is a port with contacts, which a function sheet cannot draw", "K1.13 は接点を持つポート"],
    ["The net 'P24' of the pin K1.1 runs through the cable core W1.2, which a function sheet cannot draw", "K1.1 はケーブルの芯"],
    ["The pin K1.1 is already shown by a view on the sheet 'A' of the open project", "K1.1 は、シート「A」にすでにあります。"],
    ["The library symbol K1 is already on the sheet 'A' of the open project, and may appear on one function sheet only", "K1 は、シート「A」にすでにあります。"],
    ["No pin is left to draw: every pin of the listed units is unused or not connected", "接続のあるピンがない"],
    ["cannot read the source file /x: No such file or directory (os error 2)", "ファイルが見つかりません。"],
    ["計算中に別の図面へ置き換わったため、何も変更しませんでした。", "別の図面へ置き換わった"],
  ])("explains why the draft failed: %s", async (raw, text) => {
    const draft = await ready();
    vi.spyOn(ipc, "draftFunctionSheet").mockRejectedValue(raw);
    await draft.create();
    expect(useToastsStore().items[0].body).toContain(text);
  });

  // ja: 同じ名前、元の図にないネット、開いている図面を元の図にすると作成できない
  it("lists what keeps the draft from being created", async () => {
    const draft = await ready();
    draft.name = "既存";
    draft.powerText = "P48";
    draft.source = { ...source, is_open_file: true };
    expect(draft.problems.map((p) => p.key)).toEqual(["openFile", "nameTaken", "nets"]);
  });

  // ja: 読めないファイルは、原因ごとの文を表示する
  it.each([
    ["cannot read the source file /x: No such file or directory (os error 2)", "notFound"],
    ["cannot read the source file /x: serialization error: expected value", "invalid"],
    ["cannot read the source file /x: the file uses project format 999", "newerFormat"],
  ])("names the reason a source cannot be read: %s", async (message, key) => {
    vi.spyOn(ipc, "draftSource").mockRejectedValue(message);
    const draft = useDraftSheetStore();
    draft.openDialog();
    await draft.load("/x");
    expect(draft.sourceError).toBe(key);
    expect(draft.canCreate).toBe(false);
  });

  // ja: 作成すると空の列を除いて依頼し、作ったシートを表示して、一致を知らせる
  it("creates the sheet, shows it and reports a matching check", async () => {
    const draft = await ready();
    draft.addColumn();
    const create = vi.spyOn(ipc, "draftFunctionSheet").mockResolvedValue({ sheet_id: "new", units: 1, labelled: [], skipped_pins: [], revision: 1 });
    vi.spyOn(ipc, "checkDraftSheet").mockResolvedValue({ units: 1, check: passed });
    await draft.create();
    expect(create.mock.calls[0]).toEqual([source.path, {
      name: "非常停止回路2", columns: [["K1"]], power_nets: [], paper: "A3", pitch_mm: 5,
    }]);
    expect(useDocumentStore().activeSheetId).toBe("new");
    expect(useToastsStore().items[0].body).toBe("元の図と接続が一致しました (機器 1 個、ネット 2 本)。");
    expect(draft.open).toBe(false);
  });

  // ja: 一致しないときは本数を知らせ、検証結果パネルに行を表示できる
  it("shows a mismatch as findings", async () => {
    const draft = await ready();
    vi.spyOn(ipc, "draftFunctionSheet").mockResolvedValue({ sheet_id: "new", units: 1, labelled: [], skipped_pins: [], revision: 1 });
    vi.spyOn(ipc, "checkDraftSheet").mockResolvedValue({
      units: 1,
      check: { ...passed, ok: false, split: [{ source_net: "P24", parts: [["K1:1"], ["K2:1"]] }] },
    });
    await draft.create();
    const error = useToastsStore().items[useToastsStore().items.length - 1];
    expect(error.kind).toBe("err");
    expect(error.body).toContain("1 本");
    error.actions![0].run();
    const [finding] = useVerificationStore().diagnostics;
    expect(finding).toMatchObject({ code: "draft.split", sheet_id: "new", entity_ids: ["e1"] });
    expect(useVerificationStore().panelOpen).toBe(true);
  });

  // ja: 照合を外すと照合せず、照合できなかったときは警告にする
  it("skips the check when unticked and warns when it fails", async () => {
    vi.spyOn(ipc, "draftFunctionSheet").mockResolvedValue({ sheet_id: "new", units: 1, labelled: ["N24"], skipped_pins: [], revision: 1 });
    const check = vi.spyOn(ipc, "checkDraftSheet").mockRejectedValue("gone");
    let draft = await ready();
    draft.check = false;
    await draft.create();
    expect(check).not.toHaveBeenCalled();
    draft = await ready();
    await draft.create();
    expect(useToastsStore().items[useToastsStore().items.length - 1]).toMatchObject({ kind: "warn" });
  });

  // ja: 作成に失敗すると知らせて、入力を残す
  it("keeps the input when creating fails", async () => {
    const draft = await ready();
    vi.spyOn(ipc, "draftFunctionSheet").mockRejectedValue("refused");
    await draft.create();
    expect(useToastsStore().items[0].title).toBe("下書きを作成できませんでした");
    expect(draft.open).toBe(true);
    expect(draft.name).toBe("非常停止回路2");
  });
});
