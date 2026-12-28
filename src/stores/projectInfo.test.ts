// プロジェクト情報ダイアログの仕様テスト (G16)。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Project } from "../ipc";
import { useDocumentStore } from "./document";
import { useProjectInfoStore } from "./projectInfo";

function project(): Project {
  return {
    format_version: 10,
    name: "旧プロジェクト",
    no: "OLD-1",
    sheets: [
      {
        id: "s1",
        name: "Sheet1",
        size: "A3",
        orientation: "Landscape",
        zone_cols: 4,
        zone_rows: 6,
        title_block: { company: "旧会社", drawing_no: "OLD-DWG", title: "旧表題" },
        revisions: [],
        entities: {},
      },
    ],
    wire_parts: [],
    plc_assignments: [],
  };
}

function spyCommands(): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  return sent;
}

describe("project info dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 開くと、プロジェクト名・番号と現在のシートの表題欄が下書きへ複製される
  it("opens with the project's name/number and the active sheet's title block", () => {
    const doc = useDocumentStore();
    doc.project = project();
    doc.activeSheetId = "s1";
    const info = useProjectInfoStore();
    info.openDialog();
    expect(info.draft).toEqual({
      name: "旧プロジェクト",
      no: "OLD-1",
      company: "旧会社",
      drawingNo: "OLD-DWG",
      title: "旧表題",
    });
    expect(info.dirty).toBe(false);
  });

  /** 図番だけが違うシートを並べたプロジェクトで、`active`番目のシートを表示してダイアログを開く。 */
  function openWithDrawingNumbers(numbers: string[], active: number) {
    const doc = useDocumentStore();
    const p = project();
    const [base] = p.sheets;
    p.sheets = numbers.map((drawing_no, i) => ({
      ...base,
      id: `s${i + 1}`,
      title_block: { ...base.title_block, drawing_no },
    }));
    doc.project = p;
    doc.activeSheetId = `s${active + 1}`;
    const info = useProjectInfoStore();
    info.openDialog();
    return info;
  }

  // ja: 図番には表示中のシートの図番ではなく、最も多くのシートで使われている共通の図番が入る
  it("shows the drawing number shared by the most sheets, not the one of the active sheet", () => {
    expect(openWithDrawingNumbers(["A-1", "A-1", "B-9"], 2).draft.drawingNo).toBe("A-1");
    expect(openWithDrawingNumbers(["B-9", "", "A-1", "A-1"], 0).draft.drawingNo).toBe("A-1");
  });

  // ja: 同じ枚数で使われている図番が2つあれば、前のシートの図番が入る
  it("shows the drawing number of the earlier sheet when two are used equally often", () => {
    expect(openWithDrawingNumbers(["", "B-9", "A-1", "A-1", "B-9"], 2).draft.drawingNo).toBe("B-9");
  });

  // ja: 整えの案が元のシートと同じ図番を持っていても、共通の図番とは数えない
  it("does not count the variants of a sheet when it looks for the shared drawing number", () => {
    const doc = useDocumentStore();
    const p = project();
    const [first] = p.sheets;
    p.sheets.push({ ...first, id: "s2", name: "Sheet2", title_block: { ...first.title_block, drawing_no: "NO-2" } });
    p.sheets.push({ ...first, id: "v1", name: "案1", variant_of: "s1" });
    doc.project = p;
    doc.activeSheetId = "s1";
    const info = useProjectInfoStore();
    info.openDialog();
    expect(info.draft.drawingNo).toBe("");
  });

  // ja: どのシートの図番も違うか空なら、共通の図番は無いので図番は空になる
  it("leaves the drawing number empty when no two sheets share one", () => {
    expect(openWithDrawingNumbers(["A-1", "A-2", ""], 0).draft.drawingNo).toBe("");
    expect(openWithDrawingNumbers(["", ""], 0).draft.drawingNo).toBe("");
  });

  // ja: 何も変えずに保存してもコマンドは送られない
  it("sends no command when nothing changed", async () => {
    const doc = useDocumentStore();
    doc.project = project();
    doc.activeSheetId = "s1";
    const sent = spyCommands();
    const info = useProjectInfoStore();
    info.openDialog();
    const result = await info.save();
    expect(result).toBe(false);
    expect(sent).toHaveLength(0);
    expect(info.open).toBe(false);
  });

  // ja: 変えた欄だけがset_project_metaコマンドに載り、他の欄はundefinedのまま(触っていないシートの値を壊さない)
  it("sends only the changed fields, leaving the rest undefined", async () => {
    const doc = useDocumentStore();
    doc.project = project();
    doc.activeSheetId = "s1";
    const sent = spyCommands();
    const info = useProjectInfoStore();
    info.openDialog();
    info.draft.no = "MDK-2026-001";
    const result = await info.save();
    expect(result).toBe(true);
    expect(sent).toEqual([
      {
        type: "set_project_meta",
        name: undefined,
        no: "MDK-2026-001",
        company: undefined,
        drawing_no: undefined,
        title: undefined,
      },
    ]);
  });

  // ja: 名前・会社名・図番・表題をすべて変えれば、すべての欄がコマンドに載る
  it("sends every field when every field is changed", async () => {
    const doc = useDocumentStore();
    doc.project = project();
    doc.activeSheetId = "s1";
    const sent = spyCommands();
    const info = useProjectInfoStore();
    info.openDialog();
    info.draft.name = "まだけ制御盤";
    info.draft.no = "MDK-2026-001";
    info.draft.company = "まだけ電機";
    info.draft.drawingNo = "MDK-100";
    info.draft.title = "主回路";
    await info.save();
    expect(sent).toEqual([
      {
        type: "set_project_meta",
        name: "まだけ制御盤",
        no: "MDK-2026-001",
        company: "まだけ電機",
        drawing_no: "MDK-100",
        title: "主回路",
      },
    ]);
  });

  // ja: プロジェクト番号を空にして保存すると、空文字ではなくnullを送って番号を未設定へ戻す
  it("clears the project number with null when the field is emptied", async () => {
    const doc = useDocumentStore();
    const p = project();
    p.no = "MDK-2026-001";
    doc.project = p;
    doc.activeSheetId = "s1";
    const sent = spyCommands();
    const info = useProjectInfoStore();
    info.openDialog();
    info.draft.no = "";
    await info.save();
    expect(sent[0]).toMatchObject({ type: "set_project_meta", no: null });
  });

  // ja: キャンセルすると下書きが捨てられ、コマンドは送られない
  it("discards the draft and sends nothing on cancel", () => {
    const doc = useDocumentStore();
    doc.project = project();
    doc.activeSheetId = "s1";
    const sent = spyCommands();
    const info = useProjectInfoStore();
    info.openDialog();
    info.draft.name = "変更";
    info.cancel();
    expect(info.open).toBe(false);
    expect(sent).toHaveLength(0);
  });
});
