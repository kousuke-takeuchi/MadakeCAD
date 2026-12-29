// ファイルメニュー(新規/開く/保存/名前を付けて保存/最近使ったファイル)の仕様テスト。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  ask: vi.fn(),
  message: vi.fn(),
  open: vi.fn(),
  save: vi.fn(),
}));
import { ipc, type Patch, type Project } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useProjectFileStore, type RecentStorage } from "../stores/projectFile";
import { useTextEntryStore } from "../stores/textEntry";
import { useConversionStore } from "../stores/conversion";
import { useToastsStore } from "../stores/toasts";
import { useUiStore } from "../stores/ui";
import { useMessagesStore } from "../stores/messages";
import type { UnsavedChoice } from "../stores/unsavedConfirm";
import { isMissingFileError, useFileActions, type FileDialogs } from "./fileActions";

function project(name = "panel"): Project {
  return { format_version: 2, name, wire_parts: [], plc_assignments: [], sheets: [] };
}

function replaced(revision: number, name = "panel"): Patch {
  return { revision, ops: [{ op: "project_replaced", project: project(name) }] };
}

function edit(revision: number) {
  useDocumentStore().applyPatch({ revision, ops: [{ op: "wire_parts_replaced", wire_parts: [] }] });
}

const memory: RecentStorage = { get: () => [], set() {} };

/** ダイアログの応答を決め打ちにし、呼ばれたかを記録する。 */
function fakeDialogs(answers: { open?: string | null; save?: string | null; unsaved?: UnsavedChoice }) {
  const dialogs: FileDialogs = {
    pickOpen: vi.fn(async () => answers.open ?? null),
    pickSave: vi.fn(async () => answers.save ?? null),
    confirmUnsaved: vi.fn(async () => answers.unsaved ?? "discard"),
  };
  return dialogs;
}

/** 一覧の最後の行 (表示する文と、コピーに含める元のエラー文字列)。 */
function lastRecord(): string {
  const last = useMessagesStore().items.slice(-1)[0];
  return `${last?.text} ${last?.detail}`;
}

describe("file menu: 保存", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = project();
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
    vi.spyOn(ipc, "saveProject").mockResolvedValue();
  });

  // ja: 保存先が決まっていれば「保存」はダイアログを出さずに上書きする
  it("save overwrites the current file without showing a dialog", async () => {
    const file = useProjectFileStore();
    file.path = "/work/panel.mdkproj";
    edit(2);
    const dialogs = fakeDialogs({});
    expect(await useFileActions(dialogs).saveProject()).toBe(true);
    expect(dialogs.pickSave).not.toHaveBeenCalled();
    expect(ipc.saveProject).toHaveBeenCalledWith("/work/panel.mdkproj");
    expect(file.dirty).toBe(false);
    expect(useUiStore().lastMessage).toContain("/work/panel.mdkproj");
  });

  // ja: 保存先が未定なら「保存」は保存ダイアログを出す (名前を付けて保存と同じ)
  it("save asks for a path when the project has none yet", async () => {
    const dialogs = fakeDialogs({ save: "/work/new.mdkproj" });
    expect(await useFileActions(dialogs).saveProject()).toBe(true);
    expect(dialogs.pickSave).toHaveBeenCalledWith("panel.mdkproj", [
      { name: "MadakeCAD project", extensions: ["mdkproj"] },
    ]);
    expect(ipc.saveProject).toHaveBeenCalledWith("/work/new.mdkproj");
    expect(useProjectFileStore().path).toBe("/work/new.mdkproj");
  });

  // ja: 閉じる前の確認は、アプリ側の最新の状態で判断する (保存時と同じ内容なら確認しない)
  it("the close confirmation asks the app for the latest state", async () => {
    const file = useProjectFileStore();
    file.apply({ recovery_id: "d1", serial: 0, revision: 1, path: "/work/panel.mdkproj", unsaved: false });
    edit(2);
    vi.spyOn(ipc, "fileState").mockResolvedValue({
      recovery_id: "d1",
      serial: 1,
      revision: 2,
      path: "/work/panel.mdkproj",
      unsaved: false,
    });
    const dialogs = fakeDialogs({});
    expect(await useFileActions(dialogs).confirmClose()).toBe(true);
    expect(dialogs.confirmUnsaved).not.toHaveBeenCalled();
    expect(file.dirty).toBe(false);
  });

  // ja: 保存先を選んでいる間に図面が置き換わったら、選び始めたときの図面のidで保存を頼む (アプリ側が断り、別の図面を書かない)
  it("save-as names the drawing it was started for, even if another one replaces it while the dialog is open", async () => {
    const file = useProjectFileStore();
    const state = { recovery_id: "d1", serial: 1, revision: 1, path: "/work/a.mdkproj", unsaved: false };
    file.apply(state);
    vi.spyOn(ipc, "fileState").mockResolvedValue(state);
    vi.spyOn(ipc, "saveProject").mockRejectedValue("図面が別のものに置き換わったため、保存しませんでした。");
    const dialogs = fakeDialogs({});
    dialogs.pickSave = vi.fn(async () => {
      const next = { recovery_id: "d2", serial: 2, revision: 3, path: null, unsaved: true };
      vi.mocked(ipc.fileState).mockResolvedValue(next);
      file.apply(next);
      return "/work/a.mdkproj";
    });
    expect(await useFileActions(dialogs).saveProjectAs()).toBe(false);
    expect(ipc.saveProject).toHaveBeenCalledWith("/work/a.mdkproj", "d1");
    expect(file.path).toBeNull();
    expect(file.document).toBe("d2");
  });

  // ja: 「保存しない」を選んだ後に、画面にまだ届いていない編集がアプリ側にあれば、もう一度確認する
  it("asks again when the app has edits, not yet shown in the window, made after Don't save was chosen", async () => {
    const file = useProjectFileStore();
    const state = { recovery_id: "d1", serial: 1, revision: 2, path: "/work/a.mdkproj", unsaved: true };
    edit(2);
    file.apply(state);
    vi.spyOn(ipc, "fileState").mockResolvedValue(state);
    const dialogs = fakeDialogs({ unsaved: "discard" });
    vi.mocked(dialogs.confirmUnsaved).mockImplementationOnce(async () => {
      vi.mocked(ipc.fileState).mockResolvedValue({ ...state, revision: 3 });
      return "discard";
    });
    expect(await useFileActions(dialogs).confirmClose()).toBe(true);
    expect(dialogs.confirmUnsaved).toHaveBeenCalledTimes(2);
  });

  // ja: 保存ダイアログをキャンセルすると何も書かない
  it("cancelling the save dialog writes nothing", async () => {
    const dialogs = fakeDialogs({ save: null });
    expect(await useFileActions(dialogs).saveProjectAs()).toBe(false);
    expect(ipc.saveProject).not.toHaveBeenCalled();
  });

  // ja: 「名前を付けて保存」は開いているファイルのパスを既定にする
  it("save-as defaults to the currently open file's path", async () => {
    useProjectFileStore().path = "/work/panel.mdkproj";
    const dialogs = fakeDialogs({ save: "/work/copy.mdkproj" });
    await useFileActions(dialogs).saveProjectAs();
    expect(dialogs.pickSave).toHaveBeenCalledWith("/work/panel.mdkproj", expect.anything());
    expect(useProjectFileStore().path).toBe("/work/copy.mdkproj");
  });

  // ja: 上書き保存に失敗したら、書こうとしたパスと理由をログに出し、未保存のまま残る
  it("a failed overwrite logs the path it tried and the drawing stays unsaved", async () => {
    vi.spyOn(ipc, "saveProject").mockRejectedValue(new Error("disk full"));
    const file = useProjectFileStore();
    file.path = "/work/panel.mdkproj";
    edit(2);
    expect(await useFileActions(fakeDialogs({})).saveProject()).toBe(false);
    expect(file.path).toBe("/work/panel.mdkproj");
    expect(file.dirty).toBe(true);
    const log = lastRecord();
    expect(log).toContain("panel.mdkproj");
    expect(log).toContain("/work/panel.mdkproj");
    expect(log).toContain("disk full");
  });

  // ja: 保存に失敗したら理由をログに出し、保存先は変えない
  it("a failed save is logged and the save target stays unchanged", async () => {
    vi.spyOn(ipc, "saveProject").mockRejectedValue(new Error("disk full"));
    const dialogs = fakeDialogs({ save: "/work/new.mdkproj" });
    expect(await useFileActions(dialogs).saveProjectAs()).toBe(false);
    expect(useProjectFileStore().path).toBeNull();
    expect(lastRecord()).toContain("disk full");
  });
});

describe("file menu: 新規と開く", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = project();
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
    vi.spyOn(ipc, "newProject").mockResolvedValue(replaced(10, "Untitled"));
    vi.spyOn(ipc, "loadProject").mockResolvedValue(replaced(10, "loaded"));
  });

  // ja: 「新規」は無題のプロジェクトを作り、保存先は空になる
  it("new creates an untitled project with no save target", async () => {
    useProjectFileStore().path = "/work/panel.mdkproj";
    expect(await useFileActions(fakeDialogs({})).newProject()).toBe(true);
    expect(ipc.newProject).toHaveBeenCalledWith("Untitled");
    expect(useProjectFileStore().path).toBeNull();
    expect(useDocumentStore().project?.name).toBe("Untitled");
  });

  // ja: 未保存の編集があるときの「新規」は確認し、キャンセルすると図面はそのまま
  it("new asks before discarding unsaved changes, and cancel keeps the drawing", async () => {
    edit(2);
    const dialogs = fakeDialogs({ unsaved: "cancel" });
    expect(await useFileActions(dialogs).newProject()).toBe(false);
    expect(dialogs.confirmUnsaved).toHaveBeenCalled();
    expect(ipc.newProject).not.toHaveBeenCalled();
    expect(useDocumentStore().project?.name).toBe("panel");
  });

  // ja: 新規に失敗したら理由をログに出し、図面はそのまま
  it("a failed new-project is logged and the drawing stays", async () => {
    vi.spyOn(ipc, "newProject").mockRejectedValue(new Error("not supported"));
    expect(await useFileActions(fakeDialogs({})).newProject()).toBe(false);
    expect(lastRecord()).toContain("not supported");
    expect(useDocumentStore().project?.name).toBe("panel");
  });

  // ja: 未保存の編集が無ければ確認なしで新規・開くへ進む
  it("new and open skip the confirmation when nothing is unsaved", async () => {
    const dialogs = fakeDialogs({ open: "/work/other.mdkproj" });
    await useFileActions(dialogs).newProject();
    await useFileActions(dialogs).openProject();
    expect(dialogs.confirmUnsaved).not.toHaveBeenCalled();
  });

  // ja: 「開く」はダイアログで選んだ.mdkprojを読み込み、そのパスが保存先になる
  it("open loads the chosen .mdkproj and makes it the save target", async () => {
    const dialogs = fakeDialogs({ open: "/work/other.mdkproj" });
    expect(await useFileActions(dialogs).openProject()).toBe(true);
    expect(dialogs.pickOpen).toHaveBeenCalledWith([
      { name: "MadakeCAD project", extensions: ["mdkproj"] },
      { name: "KiCad schematic", extensions: ["kicad_sch"] },
      { name: "DXF drawing (AutoCAD Electrical / EPLAN)", extensions: ["dxf"] },
    ]);
    expect(ipc.loadProject).toHaveBeenCalledWith("/work/other.mdkproj");
    expect(useProjectFileStore().path).toBe("/work/other.mdkproj");
    expect(useProjectFileStore().recent[0]).toBe("/work/other.mdkproj");
  });

  // ja: 開くダイアログをキャンセルすると何も読み込まない
  it("cancelling the open dialog loads nothing", async () => {
    expect(await useFileActions(fakeDialogs({ open: null })).openProject()).toBe(false);
    expect(ipc.loadProject).not.toHaveBeenCalled();
  });

  // ja: 未保存の編集があるときの「開く」は確認し、キャンセルするとダイアログも出ない
  it("open asks before discarding unsaved changes; cancel shows no file dialog", async () => {
    edit(2);
    const dialogs = fakeDialogs({ open: "/work/other.mdkproj", unsaved: "cancel" });
    expect(await useFileActions(dialogs).openProject()).toBe(false);
    expect(dialogs.pickOpen).not.toHaveBeenCalled();
  });

  // ja: .kicad_schを選ぶとKiCad回路図として読み込み、件数をログに出す
  it("choosing a .kicad_sch imports it as a KiCad schematic and logs the counts", async () => {
    vi.spyOn(ipc, "importKicad").mockResolvedValue({
      patch: replaced(10, "board"),
      report: { symbols: 4, wires: 6, junctions: 1, labels: 2, texts: 0, skipped: ["x", "y"], warnings: [] },
    });
    const dialogs = fakeDialogs({ open: "/work/board.kicad_sch" });
    expect(await useFileActions(dialogs).openProject()).toBe(true);
    expect(ipc.loadProject).not.toHaveBeenCalled();
    expect(useProjectFileStore().path).toBeNull();
    const log = useUiStore().lastMessage;
    expect(log).toContain("4 symbols");
    expect(log).toContain("2 kinds skipped");
  });

  // ja: 読み込みの結果は、件数の情報と、読み込まなかった種類と注意の警告を1行ずつ一覧に残し、トーストの行は重ねない
  it("lists an import as one summary row plus one warning row per kind of problem", async () => {
    vi.spyOn(ipc, "importDxf").mockResolvedValue({
      patch: replaced(10, "panel"),
      report: { symbols: 1, wires: 4, junctions: 0, labels: 0, texts: 0, skipped: ["HATCH 4"], warnings: ["unit was inches"] },
    });
    await useFileActions(fakeDialogs({ open: "/work/panel.dxf" })).openProject();
    const rows = useMessagesStore().items;
    expect(rows.map((m) => m.severity)).toEqual(["warning", "info", "warning"]);
    expect(rows[0].text).toContain("HATCH 4");
    expect(rows[2].text).toContain("unit was inches");
  });

  // ja: .dxfを選ぶとDXF図面として読み込み、件数と警告をログに出す
  it("choosing a .dxf imports it as a DXF drawing and logs the counts and warnings", async () => {
    vi.spyOn(ipc, "importDxf").mockResolvedValue({
      patch: replaced(10, "panel"),
      report: { symbols: 1, wires: 4, junctions: 0, labels: 0, texts: 0, skipped: [], warnings: ["unit was inches"] },
    });
    const dialogs = fakeDialogs({ open: "/work/panel.dxf" });
    expect(await useFileActions(dialogs).openProject()).toBe(true);
    expect(ipc.importDxf).toHaveBeenCalledWith("/work/panel.dxf", undefined);
    expect(dialogs.pickOpen).toHaveBeenCalledWith([
      { name: "MadakeCAD project", extensions: ["mdkproj"] },
      { name: "KiCad schematic", extensions: ["kicad_sch"] },
      { name: "DXF drawing (AutoCAD Electrical / EPLAN)", extensions: ["dxf"] },
    ]);
    const log = useMessagesStore().items.map((m) => m.text).join("\n");
    expect(log).toContain("Imported the DXF drawing: 1 symbols, 4 wires");
    expect(log).toContain("unit was inches");
    expect(useProjectFileStore().path).toBeNull();
  });

  // ja: 「読み込み」ボタンは選んだ形式のフィルタだけで開くダイアログを出し、未保存の編集があれば先に確認する
  it("the import buttons open the dialog with that format's filter only and confirm unsaved changes first", async () => {
    vi.spyOn(ipc, "importDxf").mockResolvedValue({
      patch: replaced(10, "panel"),
      report: { symbols: 0, wires: 0, junctions: 0, labels: 0, texts: 0, skipped: [], warnings: [] },
    });
    const dialogs = fakeDialogs({ open: "/work/panel.dxf" });
    expect(await useFileActions(dialogs).importFile("dxf")).toBe(true);
    expect(dialogs.pickOpen).toHaveBeenCalledWith([
      { name: "DXF drawing (AutoCAD Electrical / EPLAN)", extensions: ["dxf"] },
    ]);
    edit(11);
    const cancel = fakeDialogs({ open: "/work/x.kicad_sch", unsaved: "cancel" });
    expect(await useFileActions(cancel).importFile("kicad")).toBe(false);
    expect(cancel.pickOpen).not.toHaveBeenCalled();
  });

  // ja: 古い形式の図面を開くと、変換の一覧を表示し、同じ内容をメッセージの一覧にも残す
  it("shows the conversion list after opening an older drawing and keeps it in the message list", async () => {
    vi.mocked(ipc.loadProject).mockResolvedValueOnce({
      ...replaced(20, "old"),
      notes: ["K3 moved", "K1 has no number"],
      conversion: { note_kinds: ["changed", "needs_check"], kept_copy: "old.v36.mdkproj.bak" },
    });
    expect(await useFileActions(fakeDialogs({})).openRecent("/work/old.mdkproj")).toBe(true);
    const shown = useConversionStore();
    expect(shown.fileName).toBe("old.mdkproj");
    expect(shown.keptCopy).toBe("old.v36.mdkproj.bak");
    expect(shown.items.map((x) => x.message)).toEqual(["K1 has no number", "K3 moved"]);
    // 一覧は新しい順に表示するので、要確認が変更より上になる
    const rows = useMessagesStore().rows.map((m) => [m.severity, m.text]);
    expect(rows.findIndex(([, text]) => text === "K1 has no number")).toBeLessThan(rows.findIndex(([, text]) => text === "K3 moved"));
    expect(rows).toContainEqual(["warning", "K1 has no number"]);
    expect(rows).toContainEqual(["info", "K3 moved"]);
    expect(useToastsStore().items).toEqual([]);
  });

  // ja: 変換して一覧に表示する項目がないときは、ダイアログを出さず、情報の通知だけを表示する
  it("only shows a notice when the conversion has nothing to list", async () => {
    vi.mocked(ipc.loadProject).mockResolvedValueOnce({ ...replaced(20, "old"), conversion: { note_kinds: [] } });
    expect(await useFileActions(fakeDialogs({})).openRecent("/work/old.mdkproj")).toBe(true);
    expect(useConversionStore().fileName).toBeNull();
    expect(useToastsStore().items.map((x) => [x.kind, x.title, x.body])).toEqual([
      ["info", "The file was converted to the new format.", "Saving writes it in the new format."],
    ]);
  });

  // ja: 最近使ったファイルはダイアログ無しで開く
  it("a recent file opens without a dialog", async () => {
    const dialogs = fakeDialogs({});
    expect(await useFileActions(dialogs).openRecent("/work/recent.mdkproj")).toBe(true);
    expect(dialogs.pickOpen).not.toHaveBeenCalled();
    expect(ipc.loadProject).toHaveBeenCalledWith("/work/recent.mdkproj");
  });

  // ja: 無くなっていた最近使ったファイルは一覧から外し、理由をログに出す
  it("a recent file that no longer exists is dropped from the list with the reason logged", async () => {
    vi.spyOn(ipc, "loadProject").mockRejectedValue(new Error("no such file"));
    const file = useProjectFileStore();
    file.addRecent("/work/gone.mdkproj");
    expect(await useFileActions(fakeDialogs({})).openRecent("/work/gone.mdkproj")).toBe(false);
    expect(file.recent).not.toContain("/work/gone.mdkproj");
    expect(lastRecord()).toContain("no such file");
    expect(useDocumentStore().project?.name).toBe("panel");
  });

  // ja: 一時的に開けなかっただけ (権限・共有ドライブ未マウント) のファイルは一覧に残す
  it("a recent file that failed for a temporary reason stays in the list", async () => {
    vi.spyOn(ipc, "loadProject").mockRejectedValue(new Error("permission denied"));
    const file = useProjectFileStore();
    file.addRecent("/work/locked.mdkproj");
    expect(await useFileActions(fakeDialogs({})).openRecent("/work/locked.mdkproj")).toBe(false);
    expect(file.recent).toContain("/work/locked.mdkproj");
    expect(lastRecord()).toContain("permission denied");
  });
});

describe("fileActions helpers", () => {
  // ja: 「ファイルが無い」という失敗だけを見分ける (最近使ったファイルから外すかの判断に使う)
  it("only a missing-file failure is recognised as the file being gone", () => {
    expect(isMissingFileError("No such file or directory (os error 2)")).toBe(true);
    expect(isMissingFileError("NotFound")).toBe(true);
    expect(isMissingFileError("ファイルが見つかりません")).toBe(true);
    expect(isMissingFileError("permission denied")).toBe(false);
    expect(isMissingFileError("invalid JSON at line 3")).toBe(false);
  });

  // ja: ディスクの空き容量不足や、ドライブが未接続のときの失敗は、「ファイルが無い」とは扱わない
  it("a full disk or a disconnected drive is not taken for a missing file", () => {
    expect(isMissingFileError("No space left on device (os error 28)")).toBe(false);
    expect(isMissingFileError("The system cannot find the path specified. (os error 3)")).toBe(false);
  });
});

describe("file menu: シートの書き出し", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    const doc = useDocumentStore();
    doc.project = project();
    doc.project.sheets = [
      { id: "s1", name: "Sheet1", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6, title_block: {}, revisions: [], entities: {} },
    ];
    doc.activeSheetId = "s1";
    doc.revision = 1;
    useProjectFileStore().attach(memory);
  });

  // ja: DXF書き出しは「<シート名>.dxf」を既定にDXFフィルタで保存先を聞き、表示中のシートを書き出す
  it("exporting DXF asks for a path defaulting to <sheet>.dxf and writes the active sheet", async () => {
    vi.spyOn(ipc, "exportDxf").mockResolvedValue({ counts: {}, skipped: [] });
    const dialogs = fakeDialogs({ save: "/out/panel.dxf" });
    expect(await useFileActions(dialogs).exportSheet("dxf")).toBe(true);
    expect(dialogs.pickSave).toHaveBeenCalledWith("Sheet1.dxf", [
      { name: "DXF drawing (AutoCAD Electrical / EPLAN)", extensions: ["dxf"] },
    ]);
    expect(ipc.exportDxf).toHaveBeenCalledWith("s1", "/out/panel.dxf");
    expect(useUiStore().lastMessage).toContain("/out/panel.dxf");
  });

  // ja: KiCad書き出しは「<シート名>.kicad_sch」を既定にし、SVG/PDFは従来どおり拡張子のフィルタで保存する
  it("exporting KiCad defaults to <sheet>.kicad_sch, and SVG/PDF keep their extension filters", async () => {
    vi.spyOn(ipc, "exportKicad").mockResolvedValue({ counts: {}, skipped: [] });
    vi.spyOn(ipc, "exportSvg").mockResolvedValue();
    vi.spyOn(ipc, "exportPdf").mockResolvedValue();
    const dialogs = fakeDialogs({ save: "/out/x" });
    const files = useFileActions(dialogs);
    await files.exportSheet("kicad");
    expect(dialogs.pickSave).toHaveBeenLastCalledWith("Sheet1.kicad_sch", [
      { name: "KiCad schematic", extensions: ["kicad_sch"] },
    ]);
    expect(ipc.exportKicad).toHaveBeenCalledWith("s1", "/out/x");
    await files.exportSvg();
    expect(dialogs.pickSave).toHaveBeenLastCalledWith("Sheet1.svg", [{ name: "SVG", extensions: ["svg"] }]);
    expect(ipc.exportSvg).toHaveBeenCalledWith("s1", "/out/x");
    await files.exportPdf();
    expect(ipc.exportPdf).toHaveBeenCalledWith("s1", "/out/x");
  });

  // ja: 保存ダイアログをキャンセルすると何も書き出さない
  it("cancelling the save dialog exports nothing", async () => {
    vi.spyOn(ipc, "exportDxf").mockResolvedValue({ counts: {}, skipped: [] });
    expect(await useFileActions(fakeDialogs({ save: null })).exportSheet("dxf")).toBe(false);
    expect(ipc.exportDxf).not.toHaveBeenCalled();
  });

  // ja: シートが無ければダイアログを出さずにログで案内する
  it("without an open sheet the export logs a hint and shows no dialog", async () => {
    useDocumentStore().project!.sheets = [];
    const dialogs = fakeDialogs({ save: "/out/x.dxf" });
    expect(await useFileActions(dialogs).exportSheet("dxf")).toBe(false);
    expect(dialogs.pickSave).not.toHaveBeenCalled();
    expect(useUiStore().lastMessage).toContain("No sheet");
  });

  // ja: 書き出しに失敗したら理由をログに出す
  it("a failed export is logged with its reason", async () => {
    vi.spyOn(ipc, "exportKicad").mockRejectedValue(new Error("permission denied"));
    expect(await useFileActions(fakeDialogs({ save: "/out/x.kicad_sch" })).exportSheet("kicad")).toBe(false);
    expect(lastRecord()).toContain("permission denied");
  });

  // ja: DXF / KiCad書き出しは「何を何件書いたか」と「書けなかったもの」を、画面と同じ言語でコマンドログに出す
  it("a DXF or KiCad export logs what it wrote per kind and what it could not write, in the language of the screen", async () => {
    vi.spyOn(ipc, "exportKicad").mockResolvedValue({
      counts: { wire: 3, symbol: 2 },
      skipped: ["panel_outline x1: no equivalent in a KiCad schematic"],
    });
    expect(await useFileActions(fakeDialogs({ save: "/out/x.kicad_sch" })).exportSheet("kicad")).toBe(
      true,
    );
    const log = useMessagesStore().items.map((m) => m.text).join("\n");
    expect(log).toContain("Wire 3");
    expect(log).toContain("Symbol 2");
    expect(log).toContain("no equivalent in a KiCad schematic");
  });

  // ja: 書き出せなかった要素は、トーストと同じ内容の行を重ねて追加せず、警告の行として一覧に残す
  it("lists what an export could not write once, as warning rows", async () => {
    vi.spyOn(ipc, "exportKicad").mockResolvedValue({ counts: { wire: 3 }, skipped: ["panel_outline x1"] });
    await useFileActions(fakeDialogs({ save: "/out/x.kicad_sch" })).exportSheet("kicad");
    const rows = useMessagesStore().items;
    expect(rows.filter((m) => m.text.includes("panel_outline x1")).map((m) => m.severity)).toEqual(["warning"]);
    expect(useToastsStore().items).toHaveLength(1);
  });

  // ja: DXFやKiCadへの書き出しで書き出せなかった要素があると、警告のトーストで内容を表示する
  it("an export that could not write everything shows what was left out in a warning toast", async () => {
    vi.spyOn(ipc, "exportKicad").mockResolvedValue({
      counts: { wire: 3 },
      skipped: ["panel_outline x1: no equivalent in a KiCad schematic"],
    });
    await useFileActions(fakeDialogs({ save: "/out/x.kicad_sch" })).exportSheet("kicad");
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("warn");
    expect(toast.title).toBe("Some items were not written");
    expect(toast.body).toBe("x.kicad_sch: Not written: panel_outline x1: no equivalent in a KiCad schematic");
  });

  // ja: すべて書き出せたときは、トーストを表示しない
  it("an export that wrote everything shows no toast", async () => {
    vi.spyOn(ipc, "exportDxf").mockResolvedValue({ counts: { wire: 3 }, skipped: [] });
    await useFileActions(fakeDialogs({ save: "/out/x.dxf" })).exportSheet("dxf");
    expect(useToastsStore().items).toEqual([]);
  });
});

describe("file menu: DXFの配線レイヤ", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = project();
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
  });

  /** 配線レイヤが決まらなかったDXF読み込みの応答。 */
  function noWireLayer() {
    return {
      patch: replaced(10, "panel"),
      report: {
        symbols: 0,
        wires: 2,
        junctions: 0,
        labels: 0,
        texts: 0,
        skipped: [],
        warnings: ["no wire layer found"],
        layers: ["0", "SYMS"],
      },
    };
  }

  // ja: 配線レイヤが決まらなかったDXF読み込みは、候補のレイヤ名をログで知らせて覚えておく
  it("a DXF import with no wire layer logs the candidate layers and remembers them", async () => {
    vi.spyOn(ipc, "importDxf").mockResolvedValue(noWireLayer());
    expect(await useFileActions(fakeDialogs({ open: "/work/a.dxf" })).importFile("dxf")).toBe(true);
    const log = useMessagesStore().items.map((m) => m.text).join("\n");
    expect(log).toContain("0, SYMS");
    expect(useProjectFileStore().lastDxf).toEqual({ path: "/work/a.dxf", layers: ["0", "SYMS"] });
  });

  // ja: 選んだレイヤで読み直すと、同じファイルをそのレイヤだけを配線として読み込む
  it("re-importing with a chosen wire layer reads the same file with only that layer as wires", async () => {
    const importDxf = vi.spyOn(ipc, "importDxf").mockResolvedValue(noWireLayer());
    const files = useFileActions(fakeDialogs({ open: "/work/a.dxf" }));
    await files.importFile("dxf");
    importDxf.mockResolvedValue({
      patch: replaced(11, "panel"),
      report: {
        symbols: 0,
        wires: 1,
        junctions: 0,
        labels: 0,
        texts: 0,
        skipped: [],
        warnings: [],
        layers: [],
      },
    });
    expect(await files.reimportDxfWithWireLayer("SYMS")).toBe(true);
    expect(importDxf).toHaveBeenLastCalledWith("/work/a.dxf", ["SYMS"]);
    // 配線レイヤが決まったので候補は消える (リボンのグループも消える)
    expect(useProjectFileStore().lastDxf).toBeNull();
  });

  // ja: 直前のDXF読み込みが無ければ読み直しは何もしない
  it("re-importing does nothing when no DXF import is remembered", async () => {
    const importDxf = vi.spyOn(ipc, "importDxf");
    expect(await useFileActions(fakeDialogs({})).reimportDxfWithWireLayer("WIRES")).toBe(false);
    expect(importDxf).not.toHaveBeenCalled();
  });
});

describe("file menu: 未保存の変更の確認", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = project();
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
    useProjectFileStore().path = "/work/panel.mdkproj";
    vi.spyOn(ipc, "newProject").mockResolvedValue(replaced(10, "Untitled"));
    vi.spyOn(ipc, "saveProject").mockResolvedValue();
    edit(2);
  });

  // ja: 確認には、開いているファイルの名前を表示する
  it("names the open file in the confirmation", async () => {
    const dialogs = fakeDialogs({ unsaved: "cancel" });
    await useFileActions(dialogs).confirmClose();
    expect(dialogs.confirmUnsaved).toHaveBeenCalledWith("panel.mdkproj");
  });

  // ja: 「保存」を選ぶと、保存してから操作を続ける
  it("Save writes the file and then continues", async () => {
    expect(await useFileActions(fakeDialogs({ unsaved: "save" })).newProject()).toBe(true);
    expect(ipc.saveProject).toHaveBeenCalledWith("/work/panel.mdkproj");
    expect(ipc.newProject).toHaveBeenCalled();
  });

  // ja: 「保存」で保存に失敗したら、操作を中止する
  it("a failed save aborts the pending operation", async () => {
    vi.spyOn(ipc, "saveProject").mockRejectedValue(new Error("disk full"));
    expect(await useFileActions(fakeDialogs({ unsaved: "save" })).newProject()).toBe(false);
    expect(ipc.newProject).not.toHaveBeenCalled();
  });

  // ja: 「保存」で保存先の選択をキャンセルしたら、操作を中止する
  it("cancelling the save location aborts the pending operation", async () => {
    useProjectFileStore().path = null;
    const dialogs = fakeDialogs({ unsaved: "save", save: null });
    expect(await useFileActions(dialogs).newProject()).toBe(false);
    expect(ipc.newProject).not.toHaveBeenCalled();
  });

  // ja: 「保存しない」を選ぶと、保存せずに操作を続ける
  it("Don't save continues without writing the file", async () => {
    expect(await useFileActions(fakeDialogs({ unsaved: "discard" })).newProject()).toBe(true);
    expect(ipc.saveProject).not.toHaveBeenCalled();
    expect(ipc.newProject).toHaveBeenCalled();
  });

  // ja: 「キャンセル」を選ぶと、保存も操作もしない
  it("Cancel neither saves nor continues", async () => {
    expect(await useFileActions(fakeDialogs({ unsaved: "cancel" })).newProject()).toBe(false);
    expect(ipc.saveProject).not.toHaveBeenCalled();
    expect(ipc.newProject).not.toHaveBeenCalled();
  });

  // ja: 保存中に新しい編集が届いて未保存のまま残ったら、もう一度確認する
  it("asks again when an edit arrives while the file is being saved", async () => {
    vi.spyOn(ipc, "saveProject").mockImplementationOnce(async () => edit(3));
    const dialogs = fakeDialogs({ unsaved: "save" });
    expect(await useFileActions(dialogs).newProject()).toBe(true);
    expect(dialogs.confirmUnsaved).toHaveBeenCalledTimes(2);
    expect(ipc.saveProject).toHaveBeenCalledTimes(2);
  });

  // ja: 保存中に届いた編集の確認でキャンセルすると、操作を中止する
  it("cancelling the second confirmation aborts the pending operation", async () => {
    vi.spyOn(ipc, "saveProject").mockImplementationOnce(async () => edit(3));
    const dialogs = fakeDialogs({ unsaved: "cancel" });
    vi.mocked(dialogs.confirmUnsaved).mockResolvedValueOnce("save");
    expect(await useFileActions(dialogs).newProject()).toBe(false);
    expect(ipc.newProject).not.toHaveBeenCalled();
  });

  // ja: 「保存しない」を選んだあと図面が変わっていなければ、ファイルを選んだあとに再び確認しない
  it("does not ask twice when nothing changed while the file was being chosen", async () => {
    vi.spyOn(ipc, "loadProject").mockResolvedValue(replaced(10, "loaded"));
    const dialogs = fakeDialogs({ open: "/work/other.mdkproj", unsaved: "discard" });
    expect(await useFileActions(dialogs).openProject()).toBe(true);
    expect(dialogs.confirmUnsaved).toHaveBeenCalledTimes(1);
  });

  // ja: ファイルを選んでいるあいだに編集が届いたら、読み込む前にもう一度確認する
  it("asks again before loading when an edit arrives while the file is being chosen", async () => {
    const load = vi.spyOn(ipc, "loadProject").mockResolvedValue(replaced(10, "loaded"));
    const dialogs = fakeDialogs({ unsaved: "cancel" });
    vi.mocked(dialogs.confirmUnsaved).mockResolvedValueOnce("discard");
    vi.mocked(dialogs.pickOpen).mockImplementation(async () => {
      edit(3);
      return "/work/other.mdkproj";
    });
    expect(await useFileActions(dialogs).openProject()).toBe(false);
    expect(dialogs.confirmUnsaved).toHaveBeenCalledTimes(2);
    expect(load).not.toHaveBeenCalled();
  });
});

describe("file menu: 失敗のトースト", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = project();
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
  });

  // ja: 保存に失敗すると、理由と「名前を付けて保存」の操作を持つエラーのトーストを表示する
  it("a failed save raises an error toast that offers Save As", async () => {
    vi.spyOn(ipc, "saveProject").mockRejectedValue(new Error("disk full"));
    useProjectFileStore().path = "/work/panel.mdkproj";
    await useFileActions(fakeDialogs({})).saveProject();
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("err");
    expect(toast.body).toBe(
      "panel.mdkproj: The disk is full. Free up some space or choose another location.",
    );
    expect(toast.actions.map((a) => a.label)).toEqual(["Save As...", "Show messages"]);
    expect(useMessagesStore().items).toHaveLength(1);
  });

  // ja: トーストには内部のエラー文字列を表示せず、ログにだけ残す
  it("keeps the internal error text out of the toast and in the log", async () => {
    vi.spyOn(ipc, "saveProject").mockRejectedValue("io error: strange (os error 99)");
    useProjectFileStore().path = "/work/panel.mdkproj";
    await useFileActions(fakeDialogs({})).saveProject();
    expect(useToastsStore().items[0].body).not.toContain("os error");
    expect(lastRecord()).toContain("os error 99");
  });

  // ja: ファイルを開けなかったときは、エラーのトーストを表示する
  it("a failed open raises an error toast", async () => {
    vi.spyOn(ipc, "loadProject").mockRejectedValue(new Error("broken"));
    await useFileActions(fakeDialogs({})).openRecent("/work/x.mdkproj");
    expect(useToastsStore().items.map((t) => t.kind)).toEqual(["err"]);
  });

  // ja: KiCadやDXFの読み込みが終わると、読み込んだ件数をトーストで表示する
  it("an import shows the imported counts in a toast", async () => {
    vi.spyOn(ipc, "importDxf").mockResolvedValue({
      patch: replaced(10, "panel"),
      report: { symbols: 1, wires: 4, junctions: 0, labels: 2, texts: 0, skipped: [], warnings: [] },
    });
    await useFileActions(fakeDialogs({ open: "/work/panel.dxf" })).openProject();
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("info");
    expect(toast.title).toBe("File imported");
    expect(toast.body).toBe("panel.dxf: Imported 1 symbols, 4 wires and 2 labels.");
  });

  // ja: 読み込まなかった種類や注意があるときは、閉じるまで残る警告のトーストで内容を表示する
  it("an import that skipped something shows what was skipped in a warning toast", async () => {
    vi.spyOn(ipc, "importKicad").mockResolvedValue({
      patch: replaced(10, "board"),
      report: {
        symbols: 4, wires: 6, junctions: 1, labels: 2, texts: 0,
        skipped: ["bus", "hierarchical sheet"],
        warnings: ["unit was inches"],
      },
    });
    await useFileActions(fakeDialogs({ open: "/work/board.kicad_sch" })).openProject();
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("warn");
    expect(toast.body).toContain("2 kinds were not imported: bus, hierarchical sheet");
    expect(toast.body).toContain("Note: unit was inches");
  });

  // ja: 読み込まなかった種類が多いときは、先頭の3件と残りの件数を表示する
  it("lists the first three skipped kinds and counts the rest", async () => {
    vi.spyOn(ipc, "importKicad").mockResolvedValue({
      patch: replaced(10, "board"),
      report: { symbols: 0, wires: 0, junctions: 0, labels: 0, texts: 0, skipped: ["a", "b", "c", "d", "e"], warnings: [] },
    });
    await useFileActions(fakeDialogs({ open: "/work/board.kicad_sch" })).openProject();
    expect(useToastsStore().items[0].body).toContain("5 kinds were not imported: a, b, c, and 2 more");
  });

  // ja: 部品表の書き出しに失敗したときは、エラーのトーストを表示する
  it("a failed BOM export raises an error toast", async () => {
    vi.spyOn(ipc, "exportBom").mockRejectedValue(new Error("denied"));
    await useFileActions(fakeDialogs({ save: "/out/bom.csv" })).exportBom();
    expect(useToastsStore().items.map((t) => t.kind)).toEqual(["err"]);
  });
});

describe("file menu: 図面に文字を入力している間", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    useDocumentStore().project = { ...project(), sheets: [{ id: "s1", entities: {} } as unknown as Project["sheets"][number]] };
    useDocumentStore().revision = 1;
    useProjectFileStore().attach(memory);
    vi.spyOn(ipc, "executeCommand").mockResolvedValue({ revision: 2, ops: [] });
    vi.spyOn(ipc, "newProject").mockResolvedValue(replaced(3));
  });

  for (const action of ["openProject", "newProject"] as const) {
    // ja: 文字の入力中に開く・新規を実行すると、先に入力を図面に確定してから、未保存の確認を出す
    it(`commits the typed text and asks about unsaved changes before ${action}`, async () => {
      const entry = useTextEntryStore();
      entry.openNew("text", "s1", { x: 0, y: 0 });
      entry.value = "運転";
      const dialogs = fakeDialogs({ unsaved: "cancel" });
      expect(await useFileActions(dialogs)[action]()).toBe(false);
      expect(ipc.executeCommand).toHaveBeenCalledWith(expect.objectContaining({ type: "add_entity" }));
      expect(dialogs.confirmUnsaved).toHaveBeenCalled();
      expect(dialogs.pickOpen).not.toHaveBeenCalled();
      expect(ipc.newProject).not.toHaveBeenCalled();
    });
  }
});
