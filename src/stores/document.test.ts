import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { useDocumentStore } from "./document";
import { ipc, type FrameTemplate, type Project, type Sheet } from "../ipc";
import { DEFAULT_FRAME_TEMPLATE } from "../canvas/frameTemplate";
import { useToastsStore } from "./toasts";
import { useWirePartTableStore } from "./wireParts";
import { setLocale } from "../i18n";

function testProject(): Project {
  const sheet: Sheet = {
    id: "s1",
    name: "Sheet1",
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: {},
  };
  return { format_version: 2, name: "t", wire_parts: [], plc_assignments: [], sheets: [sheet] };
}

describe("document store", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 自動注記 (シート間XRef・リレー注記・デバイス単位XRef) はドキュメントが変わったときだけ計算し直す (描画のたびに全プロジェクトを走査しない)
  it("recomputes the sheet annotations only when the document changes", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.activeSheetId = "s1";
    const first = store.sheetAnnotations;
    expect(first).not.toBeNull();
    // 同じドキュメントなら計算し直さない (getterのキャッシュがそのまま返る)
    expect(store.sheetAnnotations).toBe(first);
    store.applyPatch({
      revision: 1,
      ops: [
        {
          op: "entity_upserted",
          sheet_id: "s1",
          entity: {
            kind: "symbol",
            id: "k1",
            symbol_id: "relay_coil",
            at: { x: 20, y: 20 },
            rotation: 0,
            mirror: false,
            reference: "K1",
            value: "",
            attrs: {},
          },
        },
      ],
    });
    // 図面が変わったら計算し直す
    expect(store.sheetAnnotations).not.toBe(first);
  });

  // ja: entity_upserted / entity_removed パッチがミラーのシートを更新する
  it("entity_upserted / entity_removed patches update the mirrored sheet", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.applyPatch({
      revision: 1,
      ops: [
        {
          op: "entity_upserted",
          sheet_id: "s1",
          entity: { kind: "junction", id: "e1", at: { x: 1, y: 2 } },
        },
      ],
    });
    expect(store.revision).toBe(1);
    expect(store.project!.sheets[0].entities["e1"]).toBeTruthy();
    store.applyPatch({
      revision: 2,
      ops: [{ op: "entity_removed", sheet_id: "s1", id: "e1" }],
    });
    expect(store.project!.sheets[0].entities["e1"]).toBeUndefined();
  });

  // ja: project_replacedでミラーのプロジェクト全体が置き換わる
  it("project_replaced swaps the whole mirrored project", () => {
    const store = useDocumentStore();
    store.applyPatch({
      revision: 5,
      ops: [
        {
          op: "project_replaced",
          project: { format_version: 2, name: "new", wire_parts: [], plc_assignments: [], sheets: [] },
        },
      ],
    });
    expect(store.project!.name).toBe("new");
    expect(store.revision).toBe(5);
  });

  // ja: シート追加・削除のパッチは並び順を保つ
  it("sheet add/remove patches keep sheet order", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const s2: Sheet = { ...testProject().sheets[0], id: "s2", name: "TB2" };
    store.applyPatch({ revision: 3, ops: [{ op: "sheet_added", index: 1, sheet: s2 }] });
    expect(store.project!.sheets.map((s) => s.id)).toEqual(["s1", "s2"]);
    store.applyPatch({ revision: 4, ops: [{ op: "sheet_removed", sheet_id: "s1" }] });
    expect(store.project!.sheets.map((s) => s.id)).toEqual(["s2"]);
  });

  // ja: シート移動のパッチは並び順だけを変え、表示中のシートと選択はそのままにする
  it("a sheet_moved patch reorders the sheets and keeps the active sheet and selection", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const base = testProject().sheets[0];
    store.project.sheets.push({ ...base, id: "s2" }, { ...base, id: "s3" });
    store.activeSheetId = "s2";
    store.selection = new Set(["e1"]);
    store.applyPatch({ revision: 3, ops: [{ op: "sheet_moved", sheet_id: "s1", index: 2 }] });
    expect(store.project!.sheets.map((s) => s.id)).toEqual(["s2", "s3", "s1"]);
    expect(store.activeSheetId).toBe("s2");
    expect([...store.selection]).toEqual(["e1"]);
  });

  // ja: シートメタ更新のパッチはエンティティに触れない
  it("sheet-meta patches never touch the entities", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.project.sheets[0].entities["e1"] = {
      kind: "junction",
      id: "e1",
      at: { x: 0, y: 0 },
    };
    const meta: Sheet = { ...testProject().sheets[0], name: "改名", entities: {} };
    store.applyPatch({ revision: 6, ops: [{ op: "sheet_meta_updated", sheet: meta }] });
    expect(store.project!.sheets[0].name).toBe("改名");
    expect(store.project!.sheets[0].entities["e1"]).toBeTruthy();
  });

  // ja: シートメタ更新のパッチに無い項目は消える。配線の太さと配線注記の非表示を元に戻すと、キャンバスも既定へ戻る
  it("sheet-meta patches drop the settings that are no longer set", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const base = testProject().sheets[0];
    const styled = { ...base, wire_weight_mm: 0.7, hide_wire_notes: true, entities: {} } as Sheet;
    store.applyPatch({ revision: 6, ops: [{ op: "sheet_meta_updated", sheet: styled }] });
    expect(store.project!.sheets[0].wire_weight_mm).toBe(0.7);
    expect(store.project!.sheets[0].hide_wire_notes).toBe(true);
    // 元に戻したあとのパッチ: 未設定の項目は書き出されないので現れない
    const reset: Sheet = { ...base, entities: {} };
    store.applyPatch({ revision: 7, ops: [{ op: "sheet_meta_updated", sheet: reset }] });
    expect("wire_weight_mm" in store.project!.sheets[0]).toBe(false);
    expect("hide_wire_notes" in store.project!.sheets[0]).toBe(false);
    expect(store.project!.sheets[0].id).toBe(base.id);
  });

  // ja: 古いrevisionのパッチは破棄される(二重配信しても安全)
  it("patches with an older revision are discarded (duplicate delivery is safe)", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.applyPatch({
      revision: 10,
      ops: [
        {
          op: "entity_upserted",
          sheet_id: "s1",
          entity: { kind: "junction", id: "e1", at: { x: 0, y: 0 } },
        },
      ],
    });
    store.applyPatch({ revision: 9, ops: [{ op: "entity_removed", sheet_id: "s1", id: "e1" }] });
    expect(store.project!.sheets[0].entities["e1"]).toBeTruthy();
    expect(store.revision).toBe(10);
  });

  // ja: mech_links_replaced パッチでFreeCAD対応付けの一覧が置き換わる
  it("a mech_links_replaced patch replaces the FreeCAD link list", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.applyPatch({
      revision: 1,
      ops: [
        {
          op: "mech_links_replaced",
          mech_links: [
            {
              entity_id: "e1",
              fcstd_path: "/work/panel.FCStd",
              object_name: "Relay001",
              synced_at: "2026-09-27T10:00:00Z",
            },
          ],
        },
      ],
    });
    expect(store.project?.mech_links?.map((l) => l.object_name)).toEqual(["Relay001"]);
  });

  // ja: 接続のデータと端末処理ルールのパッチで、図面の一覧が置き換わり、空なら項目ごと消える
  it("connection data and termination rule patches replace the lists of the mirror", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const key = { a: { entity: "e1", pin: "1" }, b: { entity: "e2", pin: "1" } };
    const rule = { treatment: { kind: "ferrule" as const } };
    store.applyPatch({
      revision: 1,
      ops: [
        { op: "connection_data_replaced", entries: [{ key, data: { length_m: 1 } }] },
        { op: "termination_rules_replaced", rules: [rule] },
      ],
    });
    expect(store.project?.connection_data).toEqual([{ key, data: { length_m: 1 } }]);
    expect(store.project?.termination_rules).toEqual([rule]);
    store.applyPatch({
      revision: 2,
      ops: [
        { op: "connection_data_replaced", entries: [] },
        { op: "termination_rules_replaced", rules: [] },
      ],
    });
    expect("connection_data" in store.project!).toBe(false);
    expect("termination_rules" in store.project!).toBe(false);
  });

  // ja: device_upserted と device_removed のパッチで機器表が更新される
  it("device patches update the device table of the mirror", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const device = { id: "d1", tag: { product: "K1" }, kind: "relay" as const };
    store.applyPatch({ revision: 1, ops: [{ op: "device_upserted", device }] });
    expect(store.project?.devices).toEqual({ d1: device });
    store.applyPatch({ revision: 2, ops: [{ op: "device_removed", id: "d1" }] });
    expect(store.project?.devices).toEqual({});
  });

  // ja: 図枠テンプレートを差し替えるパッチはミラーへ反映され、undoでも即座に元へ戻る
  it("frame_template_changed patches update the mirror both ways (switch and undo)", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.applyPatch({
      revision: 1,
      ops: [{ op: "frame_template_changed", frame_template: "jis-a4-portrait" }],
    });
    expect(store.project!.frame_template).toBe("jis-a4-portrait");
    store.applyPatch({
      revision: 2,
      ops: [{ op: "frame_template_changed", frame_template: null }],
    });
    expect(store.project!.frame_template).toBeNull();
  });

  // ja: text_font_changed のパッチで、プロジェクトの書体の設定が切り替わり、undoで元へ戻る
  it("text_font_changed patches update the mirror both ways (switch and undo)", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.applyPatch({
      revision: 1,
      ops: [{ op: "text_font_changed", text_font: { id: "kst32b", latin: "full" } }],
    });
    expect(store.project!.text_font).toEqual({ id: "kst32b", latin: "full" });
    store.applyPatch({
      revision: 2,
      ops: [{ op: "text_font_changed", text_font: null }],
    });
    expect(store.project!.text_font).toBeNull();
  });
});

/** 一覧に並ぶ図枠テンプレート (中身はレイアウトに関係しない最小限)。 */
function frameTemplate(id: string, overrides: Partial<FrameTemplate> = {}): FrameTemplate {
  return { ...DEFAULT_FRAME_TEMPLATE, id, name: id, name_ja: id, builtin: true, ...overrides };
}

describe("document store: 図枠テンプレートの解決", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 起動時に図枠テンプレートの一覧を読み込み、以降の描画はその定義で行う
  it("loads the frame template catalogue on bootstrap", async () => {
    const store = useDocumentStore();
    vi.spyOn(ipc, "getProject").mockResolvedValue({
      project: testProject(),
      revision: 0,
      can_undo: false,
      can_redo: false,
    });
    vi.spyOn(ipc, "listSymbols").mockResolvedValue([]);
    vi.spyOn(ipc, "onPatch").mockResolvedValue(() => {});
    const list = vi
      .spyOn(ipc, "listFrameTemplates")
      .mockResolvedValue({ templates: [frameTemplate("jis-a3")], issues: [] });
    await store.bootstrap();
    expect(list).toHaveBeenCalledOnce();
    expect(store.frameTemplates.map((t) => t.id)).toEqual(["jis-a3"]);
  });

  // ja: シートが自分の図枠テンプレートを持てば、そのシートを開いている間はその図枠で描く。持たないシートはプロジェクトの図枠に従う
  it("uses the active sheet's own frame template before the project's", () => {
    const store = useDocumentStore();
    store.frameTemplates = [frameTemplate("jis-a3"), frameTemplate("plain"), frameTemplate("jis-a4-portrait")];
    const project = testProject();
    project.frame_template = "jis-a4-portrait";
    const own = { ...project.sheets[0], id: "own", frame_template: "plain" };
    project.sheets = [project.sheets[0], own];
    store.project = project;
    store.activeSheetId = project.sheets[0].id;
    expect(store.frameTemplate.id).toBe("jis-a4-portrait");
    store.activeSheetId = "own";
    expect(store.frameTemplate.id).toBe("plain");
  });

  // ja: 図枠テンプレートの一覧が読めなくても図面は開ける(同梱のjis-a3で描く)
  it("still opens the drawing when the frame template catalogue cannot be read", async () => {
    const store = useDocumentStore();
    vi.spyOn(ipc, "getProject").mockResolvedValue({
      project: testProject(),
      revision: 0,
      can_undo: false,
      can_redo: false,
    });
    vi.spyOn(ipc, "listSymbols").mockResolvedValue([]);
    vi.spyOn(ipc, "onPatch").mockResolvedValue(() => {});
    vi.spyOn(ipc, "listFrameTemplates").mockRejectedValue(new Error("no backend"));
    await store.bootstrap();
    expect(store.frameTemplates).toEqual([]);
    expect(store.frameTemplate.id).toBe("jis-a3");
  });

  // ja: 図枠テンプレートの一覧が読めなかったときは、標準の図枠で表示することを警告のトーストで伝える
  it("warns with a toast when the frame template catalogue cannot be read", async () => {
    setLocale("en");
    const store = useDocumentStore();
    vi.spyOn(ipc, "listFrameTemplates").mockRejectedValue(new Error("permission denied"));
    await store.loadFrameTemplates();
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("warn");
    expect(toast.title).toBe("The frame templates could not be loaded");
    expect(toast.body).toContain("JIS A3");
    expect(toast.body).not.toContain("permission denied");
  });

  // ja: 図枠テンプレートの一覧が読めたときは、トーストを出さない
  it("shows no toast when the frame template catalogue loads", async () => {
    const store = useDocumentStore();
    vi.spyOn(ipc, "listFrameTemplates").mockResolvedValue({ templates: [frameTemplate("jis-a3")], issues: [] });
    await store.loadFrameTemplates();
    expect(useToastsStore().items).toEqual([]);
  });

  // ja: シンボルの一覧が読めなかったときは、失敗をトーストで伝え、今の一覧のまま続ける
  it("reports a failed symbol reload with a toast and keeps the current list", async () => {
    setLocale("en");
    const store = useDocumentStore();
    store.symbols = [{ id: "res" } as import("../ipc").SymbolDef];
    vi.spyOn(ipc, "listSymbols").mockRejectedValue(new Error("No such file or directory (os error 2)"));
    const symbols = await store.reloadSymbols();
    expect(symbols.map((d) => d.id)).toEqual(["res"]);
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("err");
    expect(toast.title).toBe("The symbol list could not be loaded");
    expect(toast.body).not.toContain("os error");
  });

  // ja: 一覧の読み込みに失敗したトーストは、元のエラーをメッセージの一覧用に持つ
  it("keeps the original error of a failed list for the message list", async () => {
    const store = useDocumentStore();
    vi.spyOn(ipc, "listSymbols").mockRejectedValue(new Error("bad symbol file"));
    vi.spyOn(ipc, "listFrameTemplates").mockRejectedValue(new Error("bad frame file"));
    await store.reloadSymbols();
    await store.loadFrameTemplates();
    expect(useToastsStore().items.map((t) => t.detail)).toEqual(["Error: bad symbol file", "Error: bad frame file"]);
  });

  // ja: シンボルの一覧を読み直せたときは、新しい一覧に替わり、トーストは出ない
  it("replaces the symbol list without a toast when the reload succeeds", async () => {
    const store = useDocumentStore();
    vi.spyOn(ipc, "listSymbols").mockResolvedValue([{ id: "coil" } as import("../ipc").SymbolDef]);
    await store.reloadSymbols();
    expect(store.symbols.map((d) => d.id)).toEqual(["coil"]);
    expect(useToastsStore().items).toEqual([]);
  });

  // ja: プロジェクトが選んでいる図枠テンプレートの定義が、図面の描画に使われる
  it("resolves the frame template the project has chosen", () => {
    const store = useDocumentStore();
    store.project = { ...testProject(), frame_template: "jis-a4-portrait" };
    store.frameTemplates = [frameTemplate("jis-a3"), frameTemplate("jis-a4-portrait")];
    expect(store.frameTemplate.id).toBe("jis-a4-portrait");
  });

  // ja: 図枠テンプレートが未指定なら同梱のjis-a3で描く(従来どおりの見た目)
  it("falls back to the bundled JIS A3 frame when the project names none", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.frameTemplates = [frameTemplate("jis-a3"), frameTemplate("jis-a4-portrait")];
    expect(store.frameTemplate.id).toBe("jis-a3");
  });

  // ja: 他所で作った図面が知らない図枠idを持っていても、jis-a3で開けて図面は失われない
  it("falls back to JIS A3 for a frame id this installation does not know", () => {
    const store = useDocumentStore();
    store.project = { ...testProject(), frame_template: "acme-custom" };
    store.frameTemplates = [frameTemplate("jis-a3")];
    expect(store.frameTemplate.id).toBe("jis-a3");
  });

  // ja: 図枠を差し替えるとキャンバスへ渡す図枠定義もその場で入れ替わる(全シートに効く)
  it("swaps the frame handed to the canvas as soon as the project's frame changes", () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.frameTemplates = [
      frameTemplate("jis-a3"),
      frameTemplate("jis-a4-portrait", { title_block: { ...DEFAULT_FRAME_TEMPLATE.title_block, w: 110 } }),
    ];
    expect(store.frameOptions!.frame.title_block.w).toBe(120);
    store.applyPatch({
      revision: 1,
      ops: [{ op: "frame_template_changed", frame_template: "jis-a4-portrait" }],
    });
    expect(store.frameOptions!.frame.title_block.w).toBe(110);
  });

  // ja: 表題欄のバインドはプロジェクト文脈で解決される(「3枚中2枚目」がシートごとに入る)
  it("binds the title block against the project, so each sheet knows its own number out of the total", () => {
    const store = useDocumentStore();
    const project = testProject();
    project.sheets = [
      project.sheets[0],
      { ...project.sheets[0], id: "s2", name: "動力" },
      { ...project.sheets[0], id: "s3", name: "制御" },
    ];
    store.project = project;
    store.activeSheetId = "s2";
    expect(store.frameOptions!.bind).toMatchObject({
      projectName: "t",
      sheetNo: 2,
      sheetTotal: 3,
      sheetName: "動力",
    });
  });

  // ja: シートが1枚も無ければ図枠の描画情報は無い(空の図面でも落ちない)
  it("has no frame options at all when the project holds no sheet", () => {
    const store = useDocumentStore();
    store.project = { ...testProject(), sheets: [] };
    expect(store.frameOptions).toBeNull();
  });
});

describe("document store: 版番号の抜けと履歴の状態", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  const flush = async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  };

  function backendAt(revision: number, project: Project, canUndo = true, canRedo = false) {
    const getProject = vi
      .spyOn(ipc, "getProject")
      .mockResolvedValue({ revision, project, can_undo: canUndo, can_redo: canRedo });
    const historyState = vi
      .spyOn(ipc, "historyState")
      .mockResolvedValue({ revision, can_undo: canUndo, can_redo: canRedo });
    return { getProject, historyState };
  }

  // ja: 変更の通知が1つ抜けて届いたら、図面全体を読み直して画面を実際の図面に合わせる
  it("reloads the whole drawing when a change notice was skipped, so the screen matches the real drawing", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    const real = { ...testProject(), name: "real" };
    const { getProject } = backendAt(4, real);
    store.applyPatch({ revision: 3, ops: [] });
    await flush();
    expect(getProject).toHaveBeenCalledTimes(1);
    expect(store.project?.name).toBe("real");
    expect(store.revision).toBe(4);
  });

  // ja: 読み直している間に次の変更が届いて、読んだ内容のほうが古くなったら、もう一度読み直す (抜けた変更を取りこぼしたままにしない)
  it("reloads again when a newer change arrives while the first reload is still on its way", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 4, can_undo: true, can_redo: false });
    let release: (() => void) | null = null;
    const stale = { revision: 3, project: { ...testProject(), name: "stale" }, can_undo: true, can_redo: false };
    const fresh = { revision: 4, project: { ...testProject(), name: "fresh" }, can_undo: true, can_redo: false };
    const getProject = vi
      .spyOn(ipc, "getProject")
      .mockImplementationOnce(() => new Promise((resolve) => (release = () => resolve(stale))))
      .mockResolvedValue(fresh);
    store.applyPatch({ revision: 3, ops: [] });
    await flush();
    store.applyPatch({ revision: 4, ops: [] });
    release!();
    await flush();
    await flush();
    expect(getProject).toHaveBeenCalledTimes(2);
    expect(store.project?.name).toBe("fresh");
    expect(store.revision).toBe(4);
  });

  // ja: 変更の通知が順番どおりに届いている間は、図面を読み直さない
  it("does not reload the drawing while change notices arrive in order", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    const { getProject } = backendAt(2, testProject());
    store.applyPatch({ revision: 2, ops: [] });
    await flush();
    expect(getProject).not.toHaveBeenCalled();
    expect(store.revision).toBe(2);
  });

  // ja: 図面を丸ごと差し替える通知 (図面を開いたとき) は、番号が飛んでいても読み直さない
  it("does not reload after a notice that replaces the whole drawing, even when its number jumps", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    const { getProject } = backendAt(9, testProject());
    store.applyPatch({ revision: 9, ops: [{ op: "project_replaced", project: { ...testProject(), name: "opened" } }] });
    await flush();
    expect(getProject).not.toHaveBeenCalled();
    expect(store.project?.name).toBe("opened");
  });

  // ja: 読み直したあとも、表示中のシートが残っていればそのシートを表示し続け、消えた要素は選択から外す
  it("keeps showing the same sheet after a reload when it still exists, and drops vanished items from the selection", async () => {
    const store = useDocumentStore();
    const project = testProject();
    project.sheets.push({ ...project.sheets[0], id: "s2", name: "Sheet2" });
    store.project = project;
    store.revision = 1;
    store.activeSheetId = "s2";
    store.selection = new Set(["gone"]);
    const real = testProject();
    real.sheets.push({ ...real.sheets[0], id: "s2", name: "Sheet2" });
    backendAt(5, real);
    store.applyPatch({ revision: 4, ops: [] });
    await flush();
    expect(store.activeSheetId).toBe("s2");
    expect(store.selection.size).toBe(0);
  });

  // ja: 読み直しの途中に届いた古い通知は、読み直した図面へ重ねて当てない
  it("does not apply an older notice on top of the reloaded drawing", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    backendAt(6, { ...testProject(), name: "real" });
    store.applyPatch({ revision: 3, ops: [] });
    await flush();
    store.applyPatch({ revision: 5, ops: [{ op: "project_meta_changed", name: "stale", no: null }] });
    expect(store.project?.name).toBe("real");
    expect(store.revision).toBe(6);
  });

  // ja: AIや外部ツールの編集が届いたら「元に戻す」が使えるようになる (可否は図面の側から受け取る)
  it("enables undo after an edit made by the AI or an outside tool arrives", async () => {
    const store = useDocumentStore();
    let handler: ((p: import("../ipc").Patch) => void) | null = null;
    vi.spyOn(ipc, "getProject").mockResolvedValue({ revision: 0, project: testProject(), can_undo: false, can_redo: false });
    vi.spyOn(ipc, "listSymbols").mockResolvedValue([]);
    vi.spyOn(ipc, "listFrameTemplates").mockResolvedValue({ templates: [], issues: [] });
    vi.spyOn(ipc, "onPatch").mockImplementation(async (h) => {
      handler = h;
      return () => {};
    });
    await store.bootstrap();
    expect(store.canUndo).toBe(false);
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 1, can_undo: true, can_redo: false });
    handler!({ revision: 1, ops: [] });
    await flush();
    expect(store.canUndo).toBe(true);
  });

  /** 起動して、外からの変更通知を流し込む口を返す。 */
  async function bootstrapped(store: ReturnType<typeof useDocumentStore>, canUndo = false, canRedo = false) {
    let handler: ((p: import("../ipc").Patch) => void) | null = null;
    vi.spyOn(ipc, "getProject").mockResolvedValue({
      revision: 0,
      project: testProject(),
      can_undo: canUndo,
      can_redo: canRedo,
    });
    vi.spyOn(ipc, "listSymbols").mockResolvedValue([]);
    vi.spyOn(ipc, "listFrameTemplates").mockResolvedValue({ templates: [], issues: [] });
    vi.spyOn(ipc, "onPatch").mockImplementation(async (h) => {
      handler = h;
      return () => {};
    });
    await store.bootstrap();
    return (patch: import("../ipc").Patch) => handler!(patch);
  }

  // ja: 画面の外からプロジェクトが入れ替わると、前のプロジェクトの表を開いている電線品番表のダイアログは閉じる
  it("closes the wire part table when the project is replaced from outside", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store);
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 2, can_undo: false, can_redo: false });
    const table = useWirePartTableStore();
    table.openDialog();
    notify({ revision: 1, ops: [] });
    expect(table.open).toBe(true);
    notify({ revision: 2, ops: [{ op: "project_replaced", project: { ...testProject(), name: "opened" } }] });
    expect(table.open).toBe(false);
  });

  // ja: AIや外部ツールが編集すると、やり直しの履歴は消えるので「やり直し」は使えなくなる
  it("disables redo after an outside edit clears the redo history", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store, true, true);
    expect(store.canRedo).toBe(true);
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 1, can_undo: true, can_redo: false });
    notify({ revision: 1, ops: [] });
    await flush();
    expect(store.canRedo).toBe(false);
  });

  // ja: AIや外部ツールが「元に戻す」を実行して履歴が空になると、「元に戻す」は使えなくなり「やり直し」が使える
  it("follows an undo made by an outside tool", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store, true, false);
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 1, can_undo: false, can_redo: true });
    notify({ revision: 1, ops: [] });
    await flush();
    expect(store.canUndo).toBe(false);
    expect(store.canRedo).toBe(true);
  });

  // ja: すでに適用した変更通知がもう一度届いても、履歴の状態は問い合わせない
  it("does not ask for the history again when a notice it already applied arrives twice", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store);
    const history = vi
      .spyOn(ipc, "historyState")
      .mockResolvedValue({ revision: 1, can_undo: true, can_redo: false });
    notify({ revision: 1, ops: [] });
    notify({ revision: 1, ops: [] });
    await flush();
    expect(history).toHaveBeenCalledTimes(1);
  });

  // ja: 外からの編集が続けて届いたときは、最後に問い合わせた履歴の状態を表示する (古い答えが後から届いても戻らない)
  it("keeps the newest history state when an older answer arrives late", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store);
    let answerFirst: (s: import("../ipc").HistoryState) => void = () => {};
    vi.spyOn(ipc, "historyState")
      .mockImplementationOnce(() => new Promise((resolve) => (answerFirst = resolve)))
      .mockResolvedValueOnce({ revision: 2, can_undo: true, can_redo: false });
    notify({ revision: 1, ops: [] });
    notify({ revision: 2, ops: [] });
    await flush();
    expect(store.canUndo).toBe(true);
    answerFirst({ revision: 1, can_undo: false, can_redo: true });
    await flush();
    expect(store.canUndo).toBe(true);
    expect(store.canRedo).toBe(false);
  });

  // ja: 履歴の状態を問い合わせている間に自分で編集したときは、編集後の状態を表示する (問い合わせの古い答えで上書きしない)
  it("keeps the state of the user's own edit when an earlier history answer arrives late", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store);
    let answer: (s: import("../ipc").HistoryState) => void = () => {};
    vi.spyOn(ipc, "historyState").mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    notify({ revision: 1, ops: [] });
    store.applyEdit({ revision: 2, ops: [] });
    answer({ revision: 1, can_undo: false, can_redo: true });
    await flush();
    expect(store.canUndo).toBe(true);
    expect(store.canRedo).toBe(false);
  });

  // ja: 履歴の状態を取得できなかったときは、今の表示のまま続ける
  it("keeps the current undo state when the history cannot be read", async () => {
    const store = useDocumentStore();
    const notify = await bootstrapped(store, true, false);
    vi.spyOn(ipc, "historyState").mockRejectedValue(new Error("offline"));
    notify({ revision: 1, ops: [] });
    await flush();
    expect(store.canUndo).toBe(true);
  });

  // ja: 元に戻したあとの「元に戻す」「やり直し」の可否は、図面の側の履歴から受け取る
  it("takes whether undo and redo are possible from the drawing's own history after an undo", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    store.revision = 1;
    store.canUndo = true;
    vi.spyOn(ipc, "undo").mockResolvedValue({ revision: 2, ops: [] });
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 2, can_undo: false, can_redo: true });
    await store.undo();
    expect(store.canUndo).toBe(false);
    expect(store.canRedo).toBe(true);
  });

  // ja: 元に戻せなくなったときは、それより前の編集も戻せないことと図面が変わっていないことを通知し、ボタンの可否も更新する
  it("tells the user when older edits can no longer be undone and updates the buttons", async () => {
    setLocale("ja");
    try {
      const store = useDocumentStore();
      store.project = testProject();
      store.revision = 3;
      store.canUndo = true;
      vi.spyOn(ipc, "undo").mockRejectedValue(
        "undo history is broken; earlier edits can no longer be undone: entity not found: 0000",
      );
      vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 3, can_undo: false, can_redo: true });
      await store.undo();
      const [toast] = useToastsStore().items;
      expect(toast.kind).toBe("err");
      expect(toast.title).toBe("元に戻せませんでした");
      expect(toast.body).toBe(
        "この編集と、それより前の編集は、元に戻せなくなりました。図面の内容は変わっていません。",
      );
      expect(store.revision).toBe(3);
      expect(store.canUndo).toBe(false);
      expect(store.canRedo).toBe(true);
    } finally {
      setLocale("en");
    }
  });

  // ja: やり直しに失敗したときも通知し、内部の理由は画面の通知に含めない
  it("tells the user when a redo fails without showing the internal reason", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    vi.spyOn(ipc, "redo").mockRejectedValue(new Error("entity not found: 0000"));
    vi.spyOn(ipc, "historyState").mockResolvedValue({ revision: 0, can_undo: false, can_redo: true });
    await store.redo();
    const [toast] = useToastsStore().items;
    expect(toast.title).toBe("The edit could not be redone");
    expect(toast.body).toBe("The operation could not be completed.");
  });

  // ja: 複数のコマンドをまとめて実行すると、1回の編集として図面へ送られる (元に戻す1回で全体が戻る)
  it("sends several commands as one edit, so one undo takes all of them back", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    const batch = vi.spyOn(ipc, "executeBatch").mockResolvedValue({ revision: 1, ops: [] });
    const single = vi.spyOn(ipc, "executeCommand");
    await store.executeBatch([
      { type: "delete_entities", sheet_id: "s1", ids: ["a"] },
      { type: "delete_entities", sheet_id: "s1", ids: ["b"] },
    ]);
    expect(batch).toHaveBeenCalledTimes(1);
    expect(single).not.toHaveBeenCalled();
    expect(store.canUndo).toBe(true);
  });

  // ja: まとめて実行するコマンドが1つも無ければ、図面には何も送らない
  it("sends nothing when the list of commands is empty", async () => {
    const store = useDocumentStore();
    store.project = testProject();
    const batch = vi.spyOn(ipc, "executeBatch");
    await store.executeBatch([]);
    expect(batch).not.toHaveBeenCalled();
    expect(store.canUndo).toBe(false);
  });
});

describe("useDocumentStore wire number table", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 線番の表の差分で、表の1件が追加・更新・削除される
  it("applies the changes of the wire number table", () => {
    const store = useDocumentStore();
    store.project = testProject();
    const number = { id: "n1", text: "5", state: "manual" as const, seq: 1 };
    store.applyPatch({ revision: 1, ops: [{ op: "wire_number_upserted", number }] });
    expect(store.project.wire_numbers).toEqual({ n1: number });
    store.applyPatch({ revision: 2, ops: [{ op: "wire_number_removed", id: "n1" }] });
    expect(store.project.wire_numbers).toEqual({});
  });
});
