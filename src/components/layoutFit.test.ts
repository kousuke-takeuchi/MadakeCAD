// 画面の収まりの仕様: 幅が足りないときも、操作部品や図が欠けない。
import { describe, expect, it } from "vitest";
import addSheetHost from "./RibbonBar.vue?raw";
import canvas from "./CanvasView.vue?raw";
import leftPanel from "./LeftPanel.vue?raw";
import settingsDialog from "./settings/SettingsDialog.vue?raw";
import preview from "./FrameTemplatePreview.vue?raw";
import coordBar from "./SymbolEditorCanvas.vue?raw";
import editorLayout from "./EditorLayout.vue?raw";
import simulationPanel from "./SimulationPanel.vue?raw";
import verificationPanel from "./VerificationPanel.vue?raw";

/** スタイルの1規則の中身。 */
const rule = (source: string, selector: string) =>
  new RegExp(`\\n${selector.replace(/[.()]/g, "\\$&")} \\{([^}]*)\\}`).exec(source)?.[1] ?? "";

/** スタイルに書かれた重なりの順 (z-index) の一覧。 */
const layers = (style: string) => [...style.matchAll(/z-index: (\d+)/g)].map((m) => Number(m[1]));

describe("layout at narrow widths", () => {
  // ja: ウィンドウが狭いときは、リボンはどのグループも縮めずに横へスクロールする
  it("scrolls the ribbon sideways instead of clipping any group", () => {
    expect(rule(addSheetHost, ".ribbon-body")).toContain("overflow-x: auto");
    expect(rule(addSheetHost, ".ribbon-group")).toContain("flex: none");
  });

  // ja: リボンから開くシート追加のメニューは、左パネルと作図キャンバスより手前に表示する
  it("shows the add-sheet menu in front of the left panel and the canvas", () => {
    const [menu] = layers(rule(addSheetHost, ".ribbon-pop"));
    expect(menu).toBeGreaterThan(Math.max(...layers(leftPanel), ...layers(canvas)));
  });

  // ja: リボンから開くシート追加のメニューは、ダイアログより奥に表示する
  it("keeps the add-sheet menu behind the dialogs", () => {
    const [menu] = layers(rule(addSheetHost, ".ribbon-pop"));
    expect(menu).toBeLessThan(Math.min(...layers(settingsDialog)));
  });

  // ja: 図枠のプレビューは、列が狭いときは縦横比を保って縮む
  it("shrinks the frame preview to its column", () => {
    expect(preview).toContain("max-width: 100%");
    expect(preview).toContain("height: auto");
  });

  // ja: シンボルエディタの座標の行は、折り返さず1行で表示する
  it("keeps the symbol editor coordinate bar on one line", () => {
    expect(rule(coordBar, ".coord-bar")).toContain("white-space: nowrap");
  });

  // ja: シミュレーションのパネルは、指摘の一覧の高さを3行分より小さくしない
  it("keeps at least three rows of simulation findings", () => {
    const height = /min-height: (\d+)px/.exec(rule(simulationPanel, ".body:not(.all)"))?.[1];
    expect(Number(height)).toBeGreaterThanOrEqual(88);
  });

  // ja: 下部のパネルを2つ以上開いたときは、シミュレーションのパネルを縮めず、下部の領域をスクロールする
  it("does not shrink the simulation panel next to another bottom panel, so the stack scrolls", () => {
    expect(simulationPanel).toContain('class="panel simulation"');
    expect(rule(editorLayout, ".bottom-panels > .panel.simulation:not(:only-child)")).toContain("flex-shrink: 0");
    expect(rule(editorLayout, ".bottom-panels")).toContain("overflow-y: auto");
  });

  // ja: 検証結果のパネルも、ほかの下部のパネルと並ぶときは縮めないので、一覧の行が見える
  it("does not shrink the verification panel next to another bottom panel, so its rows stay visible", () => {
    expect(verificationPanel).toContain('class="panel verification"');
    expect(editorLayout).toContain(".bottom-panels > .panel.verification:not(:only-child),\n.bottom-panels > .panel.simulation:not(:only-child) {");
  });

  // ja: シミュレーションの表は自分の中でスクロールし、列の見出しは上に残る
  it("scrolls the simulation table inside its own area so that the column heads stay", () => {
    expect(rule(simulationPanel, ".col.results")).toContain("overflow: auto");
    expect(rule(simulationPanel, ".tbl th")).toContain("position: sticky");
  });
});
