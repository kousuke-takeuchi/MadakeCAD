// 帳票生成ダイアログ・PDF一括出力ダイアログの仕様テスト
// (docs/internal/specs/m4-industrial-core.md §5、リボン「レポート」タブ)。
import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { useUiStore } from "./ui";
import { ipc, type TerminalBlockInfo } from "../ipc";
import { REPORT_KINDS, usePdfBookStore, useReportDialogStore } from "./reports";

/** PDF一括出力が最初に選ぶ帳票。 */
const BOOK_DEFAULT = REPORT_KINDS.filter((k) => !["load-table", "protection-table", "harness", "mark-tubes", "wire-cut"].includes(k));

const tb1: TerminalBlockInfo = {
  entity_id: "tb1",
  sheet_id: "s1",
  sheet_name: "Sheet1",
  reference: "TB1",
  value: "UK 2.5N",
  terminal_count: 4,
  poles: 4,
  levels: 1,
  jumpers: "",
};

function mockBlocks(blocks: TerminalBlockInfo[] = [tb1]) {
  vi.spyOn(ipc, "listTerminalBlocks").mockResolvedValue(blocks);
}

describe("report generation dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
    mockBlocks();
  });

  // ja: 帳票の種類は From-To電線リスト・端子台チャート・端子接続図・部品表・ケーブル一覧・XRef表・PLC I/Oレポート・盤内部品配置表・盤内配線図・負荷・電圧降下一覧・保護機器一覧・ハーネス表・マークチューブデータ・電線切断リスト の14種
  it("offers the fourteen report kinds of the reports tab", () => {
    expect(REPORT_KINDS).toEqual([
      "wire-list",
      "terminal-chart",
      "terminal-diagram",
      "bom",
      "cable-list",
      "xref",
      "plc-io",
      "panel-placement",
      "panel-wiring",
      "load-table",
      "protection-table",
      "harness",
      "mark-tubes",
      "wire-cut",
    ]);
  });

  // ja: 部品表はプロジェクト全体が対象で、既定はCSV出力
  it("opens a project-wide report as a CSV export", async () => {
    const store = useReportDialogStore();
    await store.openFor("bom");
    expect(store.open).toBe(true);
    expect(store.format).toBe("csv");
    expect(store.entityId).toBeNull();
    expect(store.targets).toHaveLength(1);
    store.path = "/tmp/bom.csv";
    expect(store.request).toEqual({
      kind: "bom",
      format: "csv",
      entityId: null,
      path: "/tmp/bom.csv",
    });
  });

  // ja: 出力形式を図面シートPDFにすると、同じ帳票がPDF要求になる
  it("switches the same report to a framed drawing-sheet PDF", async () => {
    const store = useReportDialogStore();
    await store.openFor("bom");
    store.format = "pdf";
    store.path = "/tmp/bom.pdf";
    expect(store.request).toMatchObject({ kind: "bom", format: "pdf" });
  });

  // ja: 端子台チャートは「プロジェクト全体」に加えて端子台1つを対象に選べる
  it("lets the terminal chart target one terminal block as well as the whole project", async () => {
    const store = useReportDialogStore();
    await store.openFor("terminal-chart");
    expect(store.targets.map((t) => t.id)).toEqual([null, "tb1"]);
    store.entityId = "tb1";
    store.path = "/tmp/tb1.csv";
    expect(store.request).toMatchObject({ kind: "terminal-chart", entityId: "tb1" });
  });

  // ja: 端子接続図はグラフィカルな図面なのでPDFだけを選べる
  it("offers PDF only for the graphical terminal connection diagram", async () => {
    const store = useReportDialogStore();
    await store.openFor("terminal-diagram");
    expect(store.formats).toEqual(["pdf"]);
    expect(store.format).toBe("pdf");
  });

  // ja: 「帳票のシート化」から開くと図面シートPDFを選んだ状態で開く
  it("opens with the drawing-sheet PDF already chosen when asked for it", async () => {
    const store = useReportDialogStore();
    await store.openFor("bom", "pdf");
    expect(store.format).toBe("pdf");
  });

  // ja: 帳票にその出力形式が無ければ、選べる形式に読み替えて開く
  it("falls back to a format the report actually has", async () => {
    const store = useReportDialogStore();
    await store.openFor("terminal-diagram", "csv");
    expect(store.format).toBe("pdf");
  });

  // ja: ダイアログを開いたまま帳票を変えると、対象と出力形式もその帳票のものに入れ替わる
  it("swaps the targets and the formats when another report is picked in the dialog", async () => {
    const store = useReportDialogStore();
    await store.openFor("terminal-chart");
    store.entityId = "tb1";
    store.format = "pdf";
    await store.setKind("bom");
    expect(store.entityId).toBeNull();
    expect(store.targets).toHaveLength(1);
    await store.setKind("terminal-diagram");
    expect(store.format).toBe("pdf");
    expect(store.targets.map((t) => t.id)).toEqual([null, "tb1"]);
  });

  // ja: 既定のファイル名は帳票名と対象と出力形式から決まる
  it("suggests a file name from the report, the target and the format", async () => {
    const store = useReportDialogStore();
    await store.openFor("terminal-chart");
    expect(store.defaultFileName).toBe("terminal-chart.csv");
    store.entityId = "tb1";
    expect(store.defaultFileName).toBe("terminal-chart-TB1.csv");
    store.format = "pdf";
    expect(store.defaultFileName).toBe("terminal-chart-TB1.pdf");
  });

  // ja: 出力先パスが空のままでは生成できない
  it("cannot generate anything while the output path is empty", async () => {
    const store = useReportDialogStore();
    await store.openFor("bom");
    expect(store.request).toBeNull();
    const spy = vi.spyOn(ipc, "exportReport").mockResolvedValue(0);
    expect(await store.run()).toBeNull();
    expect(spy).not.toHaveBeenCalled();
  });

  // ja: 生成すると帳票を1回だけ書き出し、書き出した件数を返して閉じる
  it("writes the report once, reports how much it wrote and closes", async () => {
    const spy = vi.spyOn(ipc, "exportReport").mockResolvedValue(7);
    const store = useReportDialogStore();
    await store.openFor("bom");
    store.path = "/tmp/bom.csv";
    expect(await store.run()).toBe(7);
    expect(spy).toHaveBeenCalledWith("bom", "csv", null, "/tmp/bom.csv");
    expect(store.open).toBe(false);
  });

  // ja: 書き出しに失敗したらダイアログは開いたままエラーを表示する
  it("keeps the dialog open and shows the error when the export fails", async () => {
    vi.spyOn(ipc, "exportReport").mockRejectedValue(new Error("boom"));
    const store = useReportDialogStore();
    await store.openFor("bom");
    store.path = "/tmp/bom.csv";
    expect(await store.run()).toBeNull();
    expect(store.open).toBe(true);
    expect(store.error).toContain("boom");
  });
});

describe("PDF book dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 既定では表紙付きで、保護の確認の2帳票と製造用の3帳票を除く全ての帳票が回路図の後ろに付く
  it("includes the cover and every report but the protection reports and the manufacturing outputs by default", () => {
    const store = usePdfBookStore();
    store.openDialog();
    expect(store.cover).toBe(true);
    expect(store.selectedReports).toEqual(BOOK_DEFAULT);
  });

  // ja: 負荷・電圧降下一覧、保護機器一覧、ハーネス表、マークチューブデータ、電線切断リストは、選ぶとPDF一括出力に付く
  it("binds the protection reports and the manufacturing outputs once they are chosen", () => {
    const store = usePdfBookStore();
    store.openDialog();
    store.reports["load-table"] = true;
    store.reports["protection-table"] = true;
    store.reports.harness = true;
    store.reports["mark-tubes"] = true;
    store.reports["wire-cut"] = true;
    expect(store.selectedReports).toEqual(REPORT_KINDS);
  });

  // ja: 選んだ帳票は種類の並び順どおりに並ぶ(選んだ順ではない)
  it("keeps the chosen reports in the fixed report order", () => {
    const store = usePdfBookStore();
    store.openDialog();
    for (const kind of REPORT_KINDS) store.reports[kind] = false;
    store.reports.bom = true;
    store.reports["wire-list"] = true;
    expect(store.selectedReports).toEqual(["wire-list", "bom"]);
  });

  // ja: 表紙は外せる。帳票を1つも選ばなければ回路図だけのPDFになる
  it("can drop the cover and every report to export the schematics alone", () => {
    const store = usePdfBookStore();
    store.openDialog();
    store.cover = false;
    for (const kind of REPORT_KINDS) store.reports[kind] = false;
    store.path = "/tmp/book.pdf";
    expect(store.request).toEqual({ path: "/tmp/book.pdf", reports: [], cover: false });
  });

  // ja: 出力先パスが空のままでは出力できない
  it("cannot export while the output path is empty", async () => {
    const spy = vi.spyOn(ipc, "exportPdfBook").mockResolvedValue(0);
    const store = usePdfBookStore();
    store.openDialog();
    expect(store.request).toBeNull();
    expect(await store.run()).toBeNull();
    expect(spy).not.toHaveBeenCalled();
  });

  // ja: 出力すると1ファイルに書き出し、ページ数を返して閉じる
  it("writes one file, reports the page count and closes", async () => {
    const spy = vi.spyOn(ipc, "exportPdfBook").mockResolvedValue(9);
    const store = usePdfBookStore();
    store.openDialog();
    store.path = "/tmp/book.pdf";
    expect(await store.run()).toBe(9);
    expect(spy).toHaveBeenCalledWith("/tmp/book.pdf", BOOK_DEFAULT, true);
    expect(store.open).toBe(false);
  });
});

/** 呼んだ順に、後から好きな順で応答か失敗を返せる読み取り。 */
function deferred<T>() {
  const pending: { resolve: (value: T) => void; reject: (reason: unknown) => void }[] = [];
  return {
    call: () => new Promise<T>((resolve, reject) => pending.push({ resolve, reject })),
    pending,
  };
}

describe("report dialogs with answers that arrive late", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 帳票の種類を続けて変えたとき、前の種類のために読んだ端子台の一覧が遅れて届いても、対象の候補に混ざらない
  it("does not list the terminal blocks of a report kind that is no longer chosen", async () => {
    const answers = deferred<TerminalBlockInfo[]>();
    vi.spyOn(ipc, "listTerminalBlocks").mockImplementation(answers.call);
    const store = useReportDialogStore();
    const first = store.openFor("terminal-chart");
    await store.setKind("bom");
    answers.pending[0].resolve([tb1]);
    await first;
    expect(store.blocks).toEqual([]);
  });

  // ja: 書き出しの途中で帳票のダイアログを閉じて開き直した場合、前の書き出しが終わっても、開き直したダイアログは閉じない
  it("keeps a reopened report dialog open when the earlier export finishes", async () => {
    const answers = deferred<number>();
    vi.spyOn(ipc, "exportReport").mockImplementation(answers.call);
    const store = useReportDialogStore();
    await store.openFor("bom");
    store.path = "bom.csv";
    const running = store.run();
    store.cancel();
    await store.openFor("wire-list");
    answers.pending[0].resolve(3);
    expect(await running).toBe(3);
    expect(store.open).toBe(true);
    expect(store.running).toBe(false);
  });

  // ja: ダイアログを閉じたあとに書き出しが失敗した場合、開き直したダイアログではなく出力パネルにエラーを表示する
  it("logs the failure of an export whose dialog was already closed", async () => {
    const answers = deferred<number>();
    vi.spyOn(ipc, "exportReport").mockImplementation(answers.call);
    vi.spyOn(ipc, "exportPdfBook").mockImplementation(answers.call);
    const log = vi.spyOn(useUiStore(), "log");
    const report = useReportDialogStore();
    await report.openFor("bom");
    report.path = "bom.csv";
    const first = report.run();
    report.cancel();
    await report.openFor("wire-list");
    answers.pending[0].reject("disk full");
    expect(await first).toBeNull();
    expect(report.error).toBeNull();
    const book = usePdfBookStore();
    book.openDialog();
    book.path = "book.pdf";
    const second = book.run();
    book.cancel();
    book.openDialog();
    answers.pending[1].reject("disk full");
    expect(await second).toBeNull();
    expect(book.error).toBeNull();
    expect(log.mock.calls).toEqual([["disk full", "error"], ["disk full", "error"]]);
  });

  // ja: 書き出しの途中でPDF一括出力のダイアログを閉じて開き直した場合、前の書き出しが終わっても、開き直したダイアログは閉じない
  it("keeps a reopened PDF book dialog open when the earlier export finishes", async () => {
    const answers = deferred<number>();
    vi.spyOn(ipc, "exportPdfBook").mockImplementation(answers.call);
    const store = usePdfBookStore();
    store.openDialog();
    store.path = "book.pdf";
    const running = store.run();
    store.cancel();
    store.openDialog();
    answers.pending[0].resolve(12);
    expect(await running).toBe(12);
    expect(store.open).toBe(true);
  });
});
