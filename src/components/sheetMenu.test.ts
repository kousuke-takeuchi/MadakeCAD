// シートの右クリックメニューと削除の確認の表示の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import SheetDeleteDialog from "./SheetDeleteDialog.vue";
import SheetMenu from "./SheetMenu.vue";

let pinia: Pinia;
const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

const sheet = (id: string, name: string, entities: object = {}) =>
  ({ id, name, size: "A3", orientation: "Landscape", entities });
const setSheets = (...sheets: object[]) => {
  const doc = useDocumentStore();
  doc.project = { sheets } as never;
  doc.activeSheetId = "s1";
};

beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  setSheets(sheet("s1", "電源回路"), sheet("s2", "制御回路"));
});

const render = (component: Component) => renderToString(createSSRApp(component).use(pinia).use(i18n));
/** メニューの項目の [文字, 選べないか]。 */
const items = (html: string) =>
  [...html.matchAll(/<button role="menuitem"[^>]*>(.*?)<\/button>/gs)].map((m) => [
    m[1].replace(/<svg.*?<\/svg>|<span.*?<\/span>|<!--.*?-->|<[^>]+>/gs, "").trim(),
    m[0].includes('aria-disabled="true"'),
  ]);

describe("sheet context menu", () => {
  // ja: プロジェクトツリーでは、開くから削除までを表示し、先頭のシートの「上へ移動」は選べない
  it("lists the tree entries and disables move up on the first sheet", async () => {
    useSheetOpsStore().openMenu("s1", "tree", 0, 0);
    expect(items(await render(SheetMenu))).toEqual([
      ["開く", false],
      ["名前の変更", false],
      ["複製", false],
      ["上へ移動", true],
      ["下へ移動", false],
      ["シートを追加", false],
      ["シートのプロパティ...", false],
      ["削除", false],
    ]);
  });

  // ja: 図面タブでは左右の移動を表示し、最後のタブの「右へ移動」は選べない
  it("lists left and right on a tab and disables right on the last one", async () => {
    useSheetOpsStore().openMenu("s2", "tab", 0, 0);
    expect(items(await render(SheetMenu))).toEqual([
      ["名前の変更", false],
      ["複製", false],
      ["左へ移動", false],
      ["右へ移動", true],
      ["シートのプロパティ...", false],
      ["削除", false],
    ]);
  });

  // ja: リボンの「シートの並べ替え」のメニューは、上下の移動だけを表示する
  it("lists only move up and down for the ribbon order menu", async () => {
    useSheetOpsStore().openMenu("s2", "order", 0, 0);
    expect(items(await render(SheetMenu))).toEqual([
      ["上へ移動", false],
      ["下へ移動", true],
    ]);
  });

  // ja: シートが1枚だけのときは移動と削除を選べず、削除には理由を表示する
  it("disables moving and deleting the only sheet and says why", async () => {
    setSheets(sheet("s1", "電源回路"));
    useSheetOpsStore().openMenu("s1", "tree", 0, 0);
    const html = await render(SheetMenu);
    expect(items(html).filter(([, disabled]) => disabled).map(([label]) => label)).toEqual(["上へ移動", "下へ移動", "削除"]);
    expect(html).toContain('title="最後のシートは削除できません。"');
  });
});

describe("sheet delete dialog", () => {
  // ja: 削除するシートの名前と、含まれる部品と配線の数を表示する
  it("names the sheet and counts its parts and wires", async () => {
    setSheets(sheet("s1", "電源回路"), sheet("s2", "制御回路", { a: { kind: "symbol" }, w: { kind: "wire" } }));
    useSheetOpsStore().requestDelete("s2");
    const html = await render(SheetDeleteDialog);
    expect(html).toContain("シート「制御回路」を削除します。");
    expect(html).toContain("部品 1 個と配線 1 本が含まれています。削除後も「元に戻す」で戻せます。");
  });

  // ja: 部品も配線もないシートは、数を表示しない
  it("shows no counts for an empty sheet", async () => {
    useSheetOpsStore().requestDelete("s2");
    const html = await render(SheetDeleteDialog);
    expect(html).not.toContain("含まれています");
    expect(html).toContain("削除後も「元に戻す」で戻せます。");
  });
});
