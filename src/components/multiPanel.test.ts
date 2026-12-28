// 複数選択のプロパティ (画面02) の表示。
import { createPinia, setActivePinia } from "pinia";
import { createSSRApp, h } from "vue";
import { renderToString } from "vue/server-renderer";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { i18n } from "../i18n";
import type { Entity, Project, Sheet, SymbolDef } from "../ipc";
import { useDocumentStore } from "../stores/document";
import PropertiesPanel from "./PropertiesPanel.vue";

const part = (id: string, value: string): Entity => ({
  kind: "symbol", id, symbol_id: "none", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: id, value, attrs: {},
});
const wire = (id: string, color: string): Entity => ({
  kind: "wire", id, points: [{ x: 0, y: 0 }, { x: 10, y: 0 }], color, sq: 0.75, length_m: null, part_no: null, net: null,
});

async function render(entities: Entity[]) {
  const store = useDocumentStore();
  const sheet = {
    id: "s1", name: "s1", kind: "schematic", size: "A3", orientation: "Landscape", zone_cols: 4, zone_rows: 6,
    title_block: {}, revisions: [], entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  } as unknown as Sheet;
  store.project = { format_version: 1, name: "p", title_block: {}, sheets: [sheet] } as unknown as Project;
  store.activeSheetId = "s1";
  store.selection = new Set(entities.map((e) => e.id));
  const app = createSSRApp({ render: () => h(PropertiesPanel) });
  app.provide("controller", {});
  app.use(i18n);
  return renderToString(app);
}

describe("properties panel for several items", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    i18n.global.locale.value = "ja";
  });

  // ja: 部品と配線を選ぶと、合計の個数、対象と件数、共通の欄、部品と配線の欄を表示し、異なる値は*各種*にする
  it("shows the target list, the common fields and the fields of each kind", async () => {
    const html = await render([part("R1", "A"), part("R2", "B"), wire("w1", "red")]);
    for (const text of ["3 個を選択", "すべて (3)", "部品 (2)", "配線 (1)", "共通", "型番", "メーカー", "線色", "*各種*", "元に戻す操作 1 回で戻ります"]) {
      expect(html, text).toContain(text);
    }
  });

  // ja: 配線だけを選ぶと本数を見出しに表示し、部品の欄は表示しない
  it("shows only wire fields for wires", async () => {
    const html = await render([wire("w1", "red"), wire("w2", "black")]);
    expect(html).toContain("配線 2 本");
    expect(html).toContain("線色");
    expect(html).toContain("*各種*");
    expect(html).not.toContain("メーカー");
    expect(html).not.toContain("複数の値");
  });

  // ja: 電源の記号だけを2つ以上選ぶと、値がネットの名前なので、型番の欄を表示しない
  it("offers no part number for supply marks", async () => {
    useDocumentStore().symbols = [{ id: "none", name: "P", name_ja: "P", category: "power", ref_prefix: "", primitives: [], pins: [], net_from_value: true }] as unknown as SymbolDef[];
    const html = await render([part("P1", "P24"), part("P2", "N24")]);
    expect(html).toContain("部品 2 個");
    expect(html).not.toContain("型番");
  });

  // ja: 配線の線径は、1本のときと同じ値 (100 sqまで) から選べる
  it("offers the same wire sizes as for one wire", async () => {
    expect(await render([wire("w1", "red"), wire("w2", "red")])).toContain("100sq");
  });

  // ja: 1つだけを選んでいるときは、複数選択の欄を表示しない
  it("keeps the single item panel for one item", async () => {
    const html = await render([part("R1", "A")]);
    expect(html).not.toContain("個を選択");
    expect(html).not.toContain("すべて (1)");
  });
});
