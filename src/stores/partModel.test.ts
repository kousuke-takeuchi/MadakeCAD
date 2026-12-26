// 部品の3Dモデルの行とダイアログの状態の仕様テスト (画面29)。
import { setActivePinia, createPinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Part } from "../ipc";
import { usePartModelStore } from "./partModel";

/** 型番 RLY-24V だけが登録されている部品DB。 */
function fakeDb(model_3d = "", exists = true) {
  const db = { model_3d };
  vi.spyOn(ipc, "getPart").mockImplementation(async (partNo) =>
    partNo === "RLY-24V" ? ({ part_no: partNo, model_3d: db.model_3d } as Part) : null,
  );
  vi.spyOn(ipc, "partModelExists").mockResolvedValue(exists);
  const set = vi.spyOn(ipc, "setPartModel3d").mockImplementation(async (_partNo, path) => {
    db.model_3d = path;
  });
  return set;
}

describe("3D model of a part", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 型番が部品DBにあれば、行はその3Dモデルのパスを持つ
  it("gives the row the model path of a registered part", async () => {
    fakeDb("/m/RLY-24V.step");
    const store = usePartModelStore();
    await store.loadRow("RLY-24V");
    expect(store.row).toEqual({ partNo: "RLY-24V", registered: true, path: "/m/RLY-24V.step", missing: false });
  });

  // ja: 部品DBにない型番は、登録なしの行になる
  it("marks a part number that is not in the parts database", async () => {
    fakeDb();
    const store = usePartModelStore();
    await store.loadRow("ABC-1");
    expect(store.row).toMatchObject({ partNo: "ABC-1", registered: false });
  });

  // ja: 型番が空なら行はない
  it("has no row without a part number", async () => {
    fakeDb();
    const store = usePartModelStore();
    await store.loadRow("RLY-24V");
    await store.loadRow("");
    expect(store.row).toBeNull();
  });

  // ja: 部品DBを読めないときは行を出さない
  it("has no row when the parts database cannot be read", async () => {
    vi.spyOn(ipc, "getPart").mockRejectedValue(new Error("offline"));
    const store = usePartModelStore();
    await store.loadRow("RLY-24V");
    expect(store.row).toBeNull();
  });

  // ja: 読んでいる間に選択が変わったら、古い読み込みの結果は捨てる
  it("drops the result of an outdated load", async () => {
    let release!: (part: Part | null) => void;
    fakeDb();
    vi.mocked(ipc.getPart).mockImplementationOnce(() => new Promise((r) => (release = r)));
    const store = usePartModelStore();
    const first = store.loadRow("OLD");
    await store.loadRow("RLY-24V");
    release(null);
    await first;
    expect(store.row?.partNo).toBe("RLY-24V");
  });

  // ja: 登録したファイルがないときは、行に見つからない印が付く
  it("flags a registered file that does not exist", async () => {
    fakeDb("/m/old.step", false);
    const store = usePartModelStore();
    await store.loadRow("RLY-24V");
    expect(store.row?.missing).toBe(true);
  });

  // ja: ダイアログは登録済みのパスを入れて開き、変更するまで保存できない
  it("opens with the registered path and cannot save it unchanged", async () => {
    fakeDb("/m/a.step");
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    expect(store.open).toBe(true);
    expect(store.path).toBe("/m/a.step");
    expect(store.canSave).toBe(false);
  });

  // ja: 未登録の型番で欄が空のままなら保存できない
  it("cannot save an initially empty field", async () => {
    fakeDb();
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    expect(store.canSave).toBe(false);
  });

  // ja: 部品DBにない型番ではダイアログを開かない
  it("does not open for an unregistered part number", async () => {
    fakeDb();
    const store = usePartModelStore();
    await store.openFor("ABC-1");
    expect(store.open).toBe(false);
  });

  // ja: 対応していない形式のパスは保存できない
  it("cannot save an unsupported format", async () => {
    const set = fakeDb();
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    await store.setPath("/m/a.stl");
    expect(store.pathError).toBe("format");
    expect(store.canSave).toBe(false);
    expect(await store.save()).toBe(false);
    expect(set).not.toHaveBeenCalled();
  });

  // ja: ファイルがないパスは注意を出すが、保存はできる
  it("warns about a missing file but still allows saving", async () => {
    fakeDb("", false);
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    await store.setPath("/m/old/a.step");
    expect(store.missing).toBe(true);
    expect(store.canSave).toBe(true);
  });

  // ja: 保存すると前後の空白を除いたパスを書き込み、ダイアログを閉じて行を読み直す
  it("saves the trimmed path, closes and reloads the row", async () => {
    const set = fakeDb();
    const store = usePartModelStore();
    await store.loadRow("RLY-24V");
    await store.openFor("RLY-24V");
    await store.setPath("  /m/a.step ");
    expect(await store.save()).toBe(true);
    expect(set).toHaveBeenCalledWith("RLY-24V", "/m/a.step");
    expect(store.open).toBe(false);
    expect(store.row?.path).toBe("/m/a.step");
  });

  // ja: クリアして保存すると登録を解除する
  it("unregisters the model when a cleared field is saved", async () => {
    const set = fakeDb("/m/a.step");
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    await store.setPath("");
    expect(store.canSave).toBe(true);
    await store.save();
    expect(set).toHaveBeenCalledWith("RLY-24V", "");
  });

  // ja: キャンセルすると何も書き込まない
  it("writes nothing on cancel", async () => {
    const set = fakeDb();
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    await store.setPath("/m/a.step");
    store.cancel();
    expect(store.open).toBe(false);
    expect(set).not.toHaveBeenCalled();
  });

  // ja: 保存に失敗したら、ダイアログを開いたまま誤りを保持する
  it("stays open with the error when saving fails", async () => {
    const set = fakeDb();
    set.mockRejectedValue(new Error("disk full"));
    const store = usePartModelStore();
    await store.openFor("RLY-24V");
    await store.setPath("/m/a.step");
    expect(await store.save()).toBe(false);
    expect(store.open).toBe(true);
    expect(store.error).toContain("disk full");
  });
});
