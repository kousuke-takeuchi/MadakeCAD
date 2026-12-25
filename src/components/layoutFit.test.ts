// 画面の収まりの仕様: 幅が足りないときも、操作部品や図が欠けない。
import { describe, expect, it } from "vitest";
import addSheetHost from "./RibbonBar.vue?raw";
import preview from "./FrameTemplatePreview.vue?raw";
import picker from "./SymbolPickerDialog.vue?raw";
import coordBar from "./SymbolEditorCanvas.vue?raw";

/** スタイルの1規則の中身。 */
const rule = (source: string, selector: string) =>
  new RegExp(`\\n${selector.replace(/\./g, "\\.")} \\{([^}]*)\\}`).exec(source)?.[1] ?? "";

describe("layout at narrow widths", () => {
  // ja: ウィンドウが狭いときは、リボンはどのグループも縮めずに横へスクロールする
  it("scrolls the ribbon sideways instead of clipping any group", () => {
    expect(rule(addSheetHost, ".ribbon-body")).toContain("overflow-x: auto");
    expect(rule(addSheetHost, ".ribbon-group")).toContain("flex: none");
  });

  // ja: リボンから開くシート追加のメニューは、スクロールするリボン本体に切り取られない位置に表示する
  it("places the add-sheet menu outside the clipping of the ribbon body", () => {
    expect(rule(addSheetHost, ".ribbon-pop")).toContain("position: fixed");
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

  // ja: 部品の挿入ダイアログの影と角丸は、デザインの決まりの値を使う
  it("uses the shared shadow and radius values in the symbol picker", () => {
    expect(picker).not.toMatch(/rgba\(|border-radius: (3|6|9)px/);
  });
});
