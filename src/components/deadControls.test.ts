// 画面の各部の仕様: 機能のない操作部品は表示しない。
import { createPinia, type Pinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { type Component, createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore } from "../stores/wireNumbers";
import ChatContextMenu from "./chat/ChatContextMenu.vue";
import devicePanelSource from "./DevicePanel.vue?raw";
import ProjectPanel from "./ProjectPanel.vue";
import SettingsDialog from "./settings/SettingsDialog.vue";
import StatusBar from "./StatusBar.vue";
import terminalEditorSource from "./TerminalEditorDialog.vue?raw";
import TitleBar from "./TitleBar.vue";
import WireNumberDialog from "./WireNumberDialog.vue";

let pinia: Pinia;

function render(component: Component): Promise<string> {
  const app = createSSRApp(component).use(pinia).use(i18n);
  app.provide("controller", {
    snapEnabled: true,
    orthoEnabled: false,
    cursorWorld: { x: 0, y: 0 },
    vp: { scale: 4 },
    requestRedraw() {},
  });
  return renderToString(app);
}

/** ツールチップ(title属性)の一覧。アイコンだけのボタンはこれが表示名になる。 */
const titles = (html: string) => [...html.matchAll(/title="([^"]*)"/g)].map((m) => m[1]);

describe("controls without a function", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });
  beforeEach(() => {
    pinia = createPinia();
    setActivePinia(pinia);
  });

  // ja: プロジェクトマネージャーのツールバーは「シートを追加」と「プロジェクトを開く」だけを表示する
  it("shows only add sheet and open in the project manager toolbar", async () => {
    expect(titles(await render(ProjectPanel))).toEqual(["シートを追加", "プロジェクトを開く"]);
  });

  // ja: タイトルバーに印刷ボタンは表示しない
  it("shows no print button in the title bar", async () => {
    const shown = titles(await render(TitleBar));
    expect(shown).not.toContain("印刷");
    expect(shown).toContain("設定");
  });

  // ja: ステータスバーのボタンは、グリッド表示・グリッドスナップ・直交モード・メッセージを表示の切り替えと、ズームの全体表示・選択範囲を表示・縮小・拡大になる
  it("shows only the grid, snap, ortho and message list toggles and the zoom buttons in the status bar", async () => {
    // 5件目はメッセージの文の全文のツールチップ
    expect(titles(await render(StatusBar))).toEqual([
      "グリッド表示",
      "グリッドスナップ",
      "直交モード",
      "メッセージを表示",
      i18n.global.t("ui.welcome"),
      "全体表示",
      "選択範囲を表示",
      "縮小",
      "拡大",
    ]);
  });

  // ja: ステータスバーに固定表示の「MCP 9310」「モデル」「▾」は出さない
  it("shows no fixed MCP port, model label or dropdown mark in the status bar", async () => {
    const html = await render(StatusBar);
    for (const fixed of ["MCP", "9310", "モデル", "▾"]) expect(html).not.toContain(fixed);
  });

  // ja: 設定ダイアログのカテゴリは「一般」と「エージェント」の2つだけになる
  it("lists only the General and Agent categories in the settings dialog", async () => {
    useUiStore().settingsOpen = true;
    const html = await render(SettingsDialog);
    const tree = [...html.matchAll(/<button class="[^"]*tree-item[^"]*"[^>]*>([^<]*)</g)];
    expect(tree.map((m) => m[1].trim())).toEqual(["一般", "エージェント"]);
  });

  // ja: デバイスの右クリックメニューに「未配置をまとめて配置」は表示しない
  it("has no place-all entry in the device context menu", () => {
    expect(devicePanelSource).not.toContain("placeAll");
  });

  // ja: チャットの「コンテキストに追加」メニューは添付と図面からの追加だけを表示する
  it("offers only attachments and the drawing in the chat context menu", async () => {
    const html = await render(ChatContextMenu);
    expect(html.match(/<button/g)).toHaveLength(2);
    expect(html).not.toContain("部品DB");
    expect(html).not.toContain("規格");
  });

  // ja: 線番の自動採番ダイアログに、選べない「ゾーン基準」は表示しない
  it("does not list the zone-based scheme in the wire numbering dialog", async () => {
    useWireNumbersStore().$patch({ open: true });
    const html = await render(WireNumberDialog);
    expect(html).toContain("連番");
    expect(html).not.toContain("ゾーン基準");
  });

  // ja: 線番の書式は、選択ボタンを付けずに値として表示する
  it("shows the number format as plain text instead of a single radio button", async () => {
    useWireNumbersStore().$patch({ open: true });
    const html = await render(WireNumberDialog);
    expect(html).toContain("線番の書式");
    expect(html).not.toContain('value="sequential"');
  });

  // ja: 線番の自動採番は、選んでいる配線が無ければ「選択した配線」を選べず、すべて振り直すときは手動の件数を警告する
  it("disables the selected-wires target without a selection and warns about manual numbers", async () => {
    const counts = { unnumbered: 0, auto: 1, manual: 5, issued: 0, changes: false };
    useWireNumbersStore().$patch({ open: true, sheetId: "s1", mode: "renumber", counts });
    const html = await render(WireNumberDialog);
    expect(html).toContain("手動の線番 5 件も、新しい番号に置き換えます。");
    expect(html).toMatch(/value="selection"[^>]*disabled/);
  });

  // ja: 未採番の配線が無いときは、付け直す方式を案内して「採番」を押せなくする
  it("explains what to choose and disables numbering when nothing is unnumbered", async () => {
    const counts = { unnumbered: 0, auto: 1, manual: 0, issued: 0, changes: false };
    useWireNumbersStore().$patch({ open: true, sheetId: "s1", counts });
    const html = await render(WireNumberDialog);
    expect(html).toContain("未採番の配線はありません。");
    expect(html).toMatch(/<button class="btn primary" disabled/);
  });

  // ja: 未採番の配線が無いときの案内は、付け直せる線番がある方式だけを示す (手動だけなら「すべて」、確定だけなら示さない)
  it("suggests only a method that can change the numbers on the drawing", async () => {
    const counts = { unnumbered: 0, auto: 0, manual: 6, issued: 0, changes: false };
    useWireNumbersStore().$patch({ open: true, sheetId: "s1", counts });
    expect(await render(WireNumberDialog)).toContain("番号を付け直すときは「すべて」を選択してください。");
    useWireNumbersStore().$patch({ counts: { ...counts, manual: 0, issued: 6 } });
    expect(await render(WireNumberDialog)).not.toContain("番号を付け直すときは");
  });

  // ja: 端子番号の振り直しに、選べない「選択行」の指定は表示しない
  it("has no selected-rows choice when renumbering terminals", () => {
    expect(terminalEditorSource).not.toContain("targetSelected");
  });
});
