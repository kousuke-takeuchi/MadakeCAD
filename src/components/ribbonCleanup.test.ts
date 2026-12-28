// リボンの仕様: 押して機能するボタンだけを並べ、表示名は実際の動作と一致させる。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { useUiStore, type RibbonTab } from "../stores/ui";
import RibbonBar from "./RibbonBar.vue";
import { RIBBON_SMALL_ROWS } from "./ribbonLayout";

const TABS: RibbonTab[] = ["home", "project", "schematic", "panel", "report", "io", "view", "admin"];

/** 指定タブのリボンを描画して、本体のHTMLを返す。 */
async function ribbonBody(tab: RibbonTab): Promise<string> {
  const pinia = createPinia();
  setActivePinia(pinia);
  useUiStore().setRibbonTab(tab);
  const app = createSSRApp(RibbonBar).use(pinia).use(i18n);
  app.provide("controller", { tool: "select", setTool() {}, deleteSelection() {} });
  const html = await renderToString(app);
  return html.slice(html.indexOf('class="ribbon-body"'));
}

/** 指定タブのグループ名を並び順で返す。 */
async function groupNames(tab: RibbonTab): Promise<string[]> {
  const body = await ribbonBody(tab);
  return [...body.matchAll(/class="ribbon-group-label"[^>]*>([^<]*)</g)].map((m) => m[1].trim());
}

/** 指定タブのボタンの表示名を並び順で返す。 */
async function buttonLabels(tab: RibbonTab): Promise<string[]> {
  const body = await ribbonBody(tab);
  return [...body.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) =>
    m[1].replace(/<svg[\s\S]*?<\/svg>/g, "").replace(/<!--[\s\S]*?-->|<[^>]+>/g, "").trim(),
  );
}

async function allLabels(): Promise<string[]> {
  const labels: string[] = [];
  for (const tab of TABS) labels.push(...(await buttonLabels(tab)));
  return labels;
}

describe("ribbon", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 「管理」タブのライブラリには、ユーザーのマクロを置くフォルダを開く「マクロのフォルダ」がある
  it("offers a button that opens the user macro folder in the library group of the Manage tab", async () => {
    expect(await buttonLabels("admin")).toContain("マクロのフォルダ");
  });

  // ja: 機能のない操作(部品DB管理・表題欄の編集・型番から挿入・複数母線・トリムなど)はリボンに表示しない
  it("does not show any button without a working function", async () => {
    const labels = await allLabels();
    for (const removed of [
      "部品DB管理", "マクロ管理", "表題欄の編集", "型番から挿入", "ルックアップ編集", "レール整列",
      "複数母線", "信号矢印", "トリム", "移動", "端子台", "帳票のシート化", "CSV書き出し", "出力対象の選択",
    ]) {
      expect(labels, removed).not.toContain(removed);
    }
  });

  // ja: 選択ツールに切り替える大ボタンの表示名は「選択」になる
  it("labels the button that switches to the select tool as Select", async () => {
    const labels = await buttonLabels("schematic");
    expect(labels).toContain("選択");
    expect(labels).not.toContain("編集");
  });

  // ja: どのタブを開いても、押せるボタンが少なくとも1つ表示される
  it("has at least one button on every tab", async () => {
    for (const tab of TABS) expect((await buttonLabels(tab)).length, tab).toBeGreaterThan(0);
  });

  // ja: どのタブでも、小ボタンの1列は4個までで、リボンの下端からはみ出すボタンはない
  it("never stacks more small buttons in a column than the ribbon can show", async () => {
    for (const tab of TABS) {
      for (const column of (await ribbonBody(tab)).split('class="ribbon-smalls"').slice(1)) {
        const rows = column.split("</div>")[0].match(/<button/g)?.length ?? 0;
        expect(rows, tab).toBeLessThanOrEqual(RIBBON_SMALL_ROWS);
      }
    }
  });

  // ja: 「回路図」タブは、部品を挿入、配線、線番とラベル、編集、図形、検証の順にグループを並べる
  it("orders the schematic tab groups by the drawing workflow", async () => {
    expect(await groupNames("schematic")).toEqual([
      "部品を挿入", "配線", "線番とラベル", "編集", "図形", "検証",
    ]);
  });

  // ja: 「回路図」タブには、各グループの操作を決まった順に表示する
  it("shows the schematic tab buttons in group order", async () => {
    expect(await buttonLabels("schematic")).toEqual([
      "部品挿入", "回路テンプレート", "マクロとして保存",
      "配線", "赤 0.75sq ▼", "接続点", "ケーブル", "配線の引き直し", "ハーネス",
      "線番", "ネットラベル", "文字", "電線品番凡例", "線番の状態の変更", "線番の書式", "電線品番表...", "端末処理のルール...", "電位の一覧",
      "選択", "回転", "左右反転", "上下反転", "削除", "参照記号の振り直し", "部品の並べ直し",
      "矩形", "線", "円", "折れ線",
      "検証", "シミュレーション",
    ]);
  });

  // ja: 「プロジェクト」タブは、プロジェクト、シート、作図の開始の順にグループを並べる
  it("orders the project tab groups as project, sheet and start", async () => {
    expect(await groupNames("project")).toEqual(["プロジェクト", "シート", "作図の開始"]);
  });

  // ja: プロジェクト情報、参照記号の形式、電気の設定、シートの追加、用紙、改訂欄は「プロジェクト」タブにある
  it("places project information, the reference format, the electrical settings and the sheet actions on the project tab", async () => {
    expect(await buttonLabels("project")).toEqual([
      "プロジェクト情報", "参照記号の形式", "電気の設定...", "シートを追加", "シートのプロパティ", "シートを複製", "シートの並べ替え", "用紙", "改訂欄",
      "回路テンプレート", "図枠テンプレート", "機能シートの下書き...", "テンプレートのフォルダ",
    ]);
  });

  // ja: 部品表、電線リスト、SVG、PDFの書き出しは「回路図」タブに重複して表示しない
  it("keeps the export buttons off the schematic tab", async () => {
    const schematic = await buttonLabels("schematic");
    for (const label of ["部品表", "電線リスト", "SVG出力", "PDF出力"]) expect(schematic).not.toContain(label);
    const report = (await buttonLabels("report")).join();
    expect(report).toContain("部品表");
    expect(report).toContain("電線リスト");
    expect((await buttonLabels("io")).join()).toContain("SVG");
  });
});
