// 尺度の画面 (用紙変更ダイアログとステータスバー) の仕様: 表示する欄と文言。
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import type { Entity, Project, Sheet, SheetKind } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSheetPaperStore } from "../stores/sheetPaper";
import SheetPaperDialog from "./SheetPaperDialog.vue";
import StatusBar from "./StatusBar.vue";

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
});

const board: Entity = { kind: "panel_outline", id: "o", at: { x: 50, y: 50 }, w: 600, h: 800, name: "" };

function open(kind: SheetKind, ...entities: Entity[]): Sheet {
  const sheet: Sheet = {
    id: "s1",
    name: "盤",
    kind,
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: { scale: "NTS" },
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
  const doc = useDocumentStore();
  doc.project = { sheets: [sheet] } as unknown as Project;
  doc.activeSheetId = "s1";
  return sheet;
}

const dialog = () => renderToString(createSSRApp(SheetPaperDialog).use(pinia).use(i18n));
const statusBar = (scale = 4) =>
  renderToString(
    createSSRApp(StatusBar)
      .use(pinia)
      .use(i18n)
      .provide("controller", { cursorWorld: { x: 0, y: 0 }, vp: { scale } }),
  );

describe("paper dialog of a panel layout sheet", () => {
  // ja: 盤レイアウトシートでは、尺度の欄と実寸の説明を表示する
  it("offers the five scales", async () => {
    useSheetPaperStore().openFor(open("panel"));
    const html = await dialog();
    expect(html).toContain("部品の大きさと寸法は実寸のまま、用紙には指定した尺度で描きます。");
    for (const s of [1, 2, 5, 10, 20]) expect(html).toContain(`>1:${s}</option>`);
    expect(html).not.toContain("収まりません");
  });

  // ja: 盤が図枠に収まらない尺度では、収まる尺度を挙げて警告する
  it("warns with the scales that fit", async () => {
    useSheetPaperStore().openFor(open("panel", board));
    useSheetPaperStore().scale = 2;
    expect(await dialog()).toContain(
      "盤枠 (600 × 800 mm) は、尺度 1:2 では A3 横の図枠に収まりません。1:5、1:10、1:20 のいずれかを選択してください。",
    );
  });

  // ja: 回路図シートには尺度の欄を表示しない
  it("has no scale field for a schematic sheet", async () => {
    useSheetPaperStore().openFor(open("schematic"));
    const html = await dialog();
    expect(html).not.toContain("尺度");
    expect(html).not.toContain("1:5");
  });
});

describe("scale in the status bar", () => {
  // ja: 盤レイアウトシートでは尺度のボタンを表示し、ズームは用紙に対する割合になる
  it("shows the scale button and the zoom relative to the paper", async () => {
    const sheet = open("panel");
    sheet.scale = 5;
    useDocumentStore().project = { sheets: [sheet] } as unknown as Project;
    const html = await statusBar(0.8);
    expect(html).toContain("尺度 1:5");
    expect(html).toContain('aria-haspopup="menu"');
    expect(html).toContain("ズーム 100%");
  });

  // ja: 回路図シートでは、表題欄の尺度を表示するだけで一覧は開けない
  it("only shows the title block scale on a schematic sheet", async () => {
    open("schematic");
    const html = await statusBar();
    expect(html).toContain("NTS");
    expect(html).not.toContain('aria-haspopup="menu"');
  });
});
