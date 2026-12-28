// シートのプロパティと自動の作図のダイアログの表示の仕様。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { useAutoToolsStore } from "../stores/autoTools";
import { useDocumentStore } from "../stores/document";
import { useDraftSheetStore } from "../stores/draftSheet";
import { useSheetPropertiesStore } from "../stores/sheetProperties";
import ArrangeDialog from "./ArrangeDialog.vue";
import DraftSheetDialog from "./DraftSheetDialog.vue";
import RerouteDialog from "./RerouteDialog.vue";
import SheetPropertiesDialog from "./SheetPropertiesDialog.vue";

let pinia: Pinia;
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
  const doc = useDocumentStore();
  doc.project = {
    sheets: [
      { id: "s1", name: "制御回路", size: "A3", orientation: "Landscape", title_block: { title: "制御盤" }, entities: {} },
      { id: "p1", name: "盤", kind: "panel", size: "A3", orientation: "Landscape", scale: 5, title_block: {}, entities: {} },
    ],
  } as never;
  doc.activeSheetId = "s1";
});

const render = (component: Component) => renderToString(createSSRApp(component).use(pinia).use(i18n));

describe("sheet properties dialog", () => {
  // ja: シート名、種別、用紙、図枠、このシートの表題欄を表示し、追加の欄のない図枠ではその枠を出さない
  it("shows the sheet and its title block", async () => {
    useSheetPropertiesStore().openFor("s1");
    const html = await render(SheetPropertiesDialog);
    for (const text of ["シートのプロパティ: 制御回路", "種別", "このシートの表題欄", "品名", "会社名", "改訂欄を編集...", "適用"]) {
      expect(html).toContain(text);
    }
    expect(html).not.toContain("図枠テンプレートの追加の欄");
  });

  // ja: 盤レイアウトシートの尺度は、一覧から選ぶ
  it("offers the scale of a panel layout sheet as a list", async () => {
    useSheetPropertiesStore().openFor("p1");
    expect(await render(SheetPropertiesDialog)).toContain("1:20");
  });

  // ja: 削除されたシートでは、知らせを表示してOKと適用を使えなくする
  it("says that the sheet was deleted", async () => {
    useSheetPropertiesStore().openFor("s1");
    useDocumentStore().project!.sheets.splice(0, 1);
    const html = await render(SheetPropertiesDialog);
    expect(html).toContain("このシートは削除されました。");
    expect(html).toMatch(/class="btn primary" disabled/);
  });
});

describe("auto tool dialogs", () => {
  // ja: 引き直しのダイアログは3つの対象を表示し、配線がなければ「選択した配線」を使えない
  it("shows the reroute targets", async () => {
    useAutoToolsStore().openReroute();
    const html = await render(RerouteDialog);
    for (const text of ["選択した配線 (0 本)", "現在のシート", "指定したネット", "引き直す"]) expect(html).toContain(text);
    expect(html).toMatch(/value="selected"[^>]*disabled/);
  });

  // ja: 並べ直しのダイアログは回路図シートだけを一覧に出し、通り道の幅の初期値は10
  it("lists only schematic sheets for arranging", async () => {
    useAutoToolsStore().openArrange();
    const html = await render(ArrangeDialog);
    expect(html).toContain("制御回路 (現在のシート)");
    expect(html).not.toContain('value="p1"');
    expect(html).toContain('value="10"');
  });

  // ja: 下書きのダイアログは、開いた直後は作成ボタンを使えない
  it("opens the draft dialog with the create button disabled", async () => {
    useDraftSheetStore().openDialog();
    const html = await render(DraftSheetDialog);
    for (const text of ["元の図", "載せる機器と列", "作成後に元の図と接続を照合する", "下書きを作成"]) expect(html).toContain(text);
    expect(html).toMatch(/class="btn primary" disabled/);
  });
});
