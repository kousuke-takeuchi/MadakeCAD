// 端子台を複数のシンボルに分ける画面 (画面40) の表示の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
// サーバー描画ではクリックできないので、ポップオーバーを開いた状態で描く
const popovers = vi.hoisted(() => ({ open: false }));
vi.mock("../composables/popover", async (original) => {
  const { ref } = await import("vue");
  return {
    ...(await original<typeof import("../composables/popover")>()),
    usePopover: () => ({ open: ref(popovers.open), toggle: () => {}, close: () => {} }),
  };
});
// サーバー描画では入力できないので、入力欄の初期値を差し替える (空なら本来の初期値)
const dialogInput = vi.hoisted(() => ({ poles: "" }));
vi.mock("../canvas/stripSplit", async (original) => {
  const real = await original<typeof import("../canvas/stripSplit")>();
  return { ...real, defaultSplit: (drawn: readonly number[]) => dialogInput.poles || real.defaultSplit(drawn) };
});
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { type Component, createSSRApp, h } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import type { Entity, Project, StripContent, SymbolInstance, TerminalChart } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useTerminalsStore } from "../stores/terminals";
import StripSplitDialog from "./StripSplitDialog.vue";
import StripSymbolSection from "./StripSymbolSection.vue";
import TerminalEditorDialog from "./TerminalEditorDialog.vue";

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
  popovers.open = false;
  dialogInput.poles = "";
});

/** 描いた文字だけを、部品の区切りを空白1つにして取り出す。 */
const plain = (html: string) =>
  html.replace(/<!--.*?-->/gs, "").replace(/<[^>]+>/g, " ").replace(/&quot;/g, '"').replace(/\s+/g, " ").trim();

async function render(component: Component, props: Record<string, unknown> = {}) {
  const app = createSSRApp({ render: () => h(component, props) }).use(pinia).use(i18n);
  app.provide("controller", {});
  app.provide("reveal", () => {});
  return renderToString(app);
}

const strip = (id: string, symbol: string, poles?: string) => ({
  kind: "symbol", id, symbol_id: symbol, at: { x: 100, y: 100 }, rotation: 0, mirror: false, reference: "X1", value: "",
  attrs: poles ? { strip_poles: poles } : {}, device: "d1",
}) as unknown as SymbolInstance;

const wire = (id: string, pole: number) => ({
  kind: "wire", id, color: "black", sq: 1.25,
  points: [{ x: 97.5, y: 82.5 + 5 * (pole - 1) }, { x: 60, y: 82.5 + 5 * (pole - 1) }],
}) as unknown as Entity;

/** シートごとの要素から図面と、端子台エディタで開いた端子台を作る。 */
function open(sheets: (SymbolInstance | Entity)[][], content: StripContent = {}, chart: Partial<TerminalChart> = {}) {
  const doc = useDocumentStore();
  doc.project = {
    sheets: sheets.map((list, i) => ({
      id: `s${i + 1}`, name: ["制御回路", "入出力"][i], kind: "schematic", size: "A3", orientation: "Landscape",
      zone_cols: 4, zone_rows: 6, title_block: {}, revisions: [],
      entities: Object.fromEntries(list.map((e) => [e.id, e])),
    })),
    wire_parts: [],
    devices: { d1: { id: "d1", tag: { product: "X1" }, kind: "terminal_strip", content: { type: "terminal_strip", ...content } } },
  } as unknown as Project;
  const terminals = useTerminalsStore();
  terminals.$patch({
    open: true,
    entityId: "a",
    chart: {
      entity_id: "a", reference: "X1", value: "", sheet_name: "", terminal_count: 0, rows: [], jumpers: [],
      jumper_issues: [], row_order: "number", device: "d1", symbols: sheets.flat().filter((e) => "symbol_id" in e).length,
      ...chart,
    } as unknown as TerminalChart,
  });
  return terminals;
}

const placeDisabled = (html: string) => /<button class="btn primary" disabled/.test(html);

describe("split symbol dialog", () => {
  const dialog = () => render(StripSplitDialog, { open: true });

  // ja: 後ろの半分を初期値にして、分けた後の2つのシンボルを表示し、「配置」を使える
  it("proposes the latter half and shows both symbols after splitting", async () => {
    open([[strip("a", "terminal_block_8p")]]);
    const html = await dialog();
    const text = plain(html);
    expect(html).toContain('value="5-8"');
    expect(text).toContain("分けるシンボル シート・位置 描く端子 極数 制御回路 ·");
    expect(text).toContain("いまのシンボル 1-4 4 変わりません 新しいシンボル 5-8 4 「配置」の後に指定します");
    expect(text).toMatch(/配置 キャンセル$/);
    expect(placeDisabled(html)).toBe(false);
    expect(text).not.toContain("配線");
  });

  // ja: 移す端子に配線があれば、図面に残る配線の本数を配置の前に知らせる
  it("tells before placing how many wires stay behind", async () => {
    open([[strip("a", "terminal_block_8p"), wire("w2", 2), wire("w5", 5), wire("w6", 6)]]);
    const html = await dialog();
    expect(plain(html)).toContain("端子 5 から 8 の配線 2 本は、図面の元の位置に残ります。");
    expect(placeDisabled(html)).toBe(false);
  });

  // ja: 配線した端子が詰まる分け方は、理由と先に分ける端子を表示して「配置」を無効にする
  it("explains a split that would move wired terminals and disables Place", async () => {
    dialogInput.poles = "5-6";
    open([[strip("a", "terminal_block_8p"), ...[1, 2, 7, 8].map((p) => wire(`w${p}`, p))]]);
    const html = await dialog();
    expect(plain(html)).toContain("端子 7 から 8 は位置が詰まるため、配線が付いたままでは分けられません。");
    expect(plain(html)).toContain("先に端子 7 から 8 を分けて、元の位置に配置してください。");
    expect(plain(html)).not.toContain("分けた後");
    expect(placeDisabled(html)).toBe(true);
  });

  // ja: 1極のシンボルは、分けられないことを表示して「配置」を無効にする
  it("says that one terminal cannot be split", async () => {
    open([[strip("a", "terminal_block_1p")]]);
    const html = await dialog();
    expect(plain(html)).toContain("端子が 1 つのシンボルは分けられません。");
    expect(plain(html)).not.toContain("分けた後");
    expect(placeDisabled(html)).toBe(true);
  });

  // ja: 多段の端子台では、極の番号で分けることを表示する
  it("explains the pole numbers for a multi-level strip", async () => {
    open([[strip("a", "terminal_block_4p_2l")]]);
    expect(plain(await dialog())).toContain("多段の端子台は、極の番号で分けます。同じ極の段は分けられません。");
  });

  // ja: 端子番号を変更した端子台では、新しいシンボルの端子番号を表示する
  it("shows the terminal numbers of the new symbol when they were changed", async () => {
    open([[strip("a", "terminal_block_4p")]], {
      terminals: ["1", "2", "3", "4"].map((key) => ({ key, number: `1${key}` })),
    } as StripContent);
    expect(plain(await dialog())).toContain("新しいシンボルの端子番号は 13, 14 です。");
  });

  // ja: 開いた端子を描くシンボルを選び、分けたシンボルを一覧にする
  it("lists every symbol of the strip and starts with the opened one", async () => {
    const terminals = open([[strip("a", "terminal_block_4p", "1-4")], [strip("b", "terminal_block_4p", "5-8")]]);
    terminals.entityId = "b";
    const html = await dialog();
    expect(html).toContain('value="7-8"');
    expect(plain(html)).toMatch(/制御回路 · \w+ 1-4 4 入出力 · \w+ 5-8 4/);
  });
});

describe("terminal strip section of the properties", () => {
  const section = (id: string) => {
    const symbol = useDocumentStore().project!.sheets.flatMap((s) => Object.values(s.entities)).find((e) => e.id === id);
    return render(StripSymbolSection, { symbol });
  };

  // ja: 分けていない端子台は「すべて」と表示し、ほかの端子の行を表示しない
  it("shows all terminals of an undivided strip", async () => {
    open([[strip("a", "terminal_block_8p")]]);
    expect(plain(await section("a"))).toBe("端子台 描く端子 1-8 (すべて)");
  });

  // ja: 分けた端子台は、全体の極数、ほかのシンボルの端子と位置、削除したときの扱いを表示する
  it("shows the other symbols of a divided strip and what deleting does", async () => {
    open([[strip("a", "terminal_block_4p", "1-4")], [strip("b", "terminal_block_4p", "5-8")]]);
    expect(plain(await section("a"))).toMatch(
      /^端子台 描く端子 1-4 \(全 8 極\) ほかの端子 5-8 \/2\.\w+ このシンボルを削除すると、端子 1-4 の番号、ジャンパ、付属品も削除します。$/,
    );
  });
});

describe("jumper type and internal side in the terminal editor", () => {
  const rows = ["1", "2", "3", "4"].map((key) => ({
    key, terminal: key, entity_id: "a", sheet_id: "s1", level: "", internal: "", external: "", wire_no: "", wire: "",
    internal_wire: "", external_wire: "", internal_harness: "", external_harness: "", jumper: "", spare: true,
  }));
  const editor = async (content: StripContent, picked: string[]) => {
    const terminals = open([[strip("a", "terminal_block_4p")]], content, { rows } as Partial<TerminalChart>);
    picked.forEach((p) => terminals.toggleRow(p));
    return render(TerminalEditorDialog);
  };

  // ja: ツールバーは、ジャンパ、内部側、並べ替え、編集、シンボルを分ける、の順に並ぶ
  it("orders the toolbar as designed", async () => {
    const text = plain(await editor({}, []));
    const labels = ["ジャンパ生成", "ジャンパ削除", "内部側", "内外スワップ", "並べ替え:", "自動採番", "シンボルを分ける...", "図面へジャンプ"];
    const at = labels.map((l) => text.indexOf(l));
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(at[0]).toBeGreaterThanOrEqual(0);
  });

  // ja: 離れた端子を選択すると、種類の選択と、作成する組、接続しない端子を表示する
  it("offers the types and names the terminals in between", async () => {
    popovers.open = true;
    const text = plain(await editor({}, ["1", "4"]));
    expect(text).toContain("バー (隣の端子に適します) プラグ (差し込み式) 電線 (離れた端子に適します)");
    expect(text).toContain("作成するジャンパ 1-4 端子 2 から 3 には接続しません。 作成 キャンセル");
  });

  // ja: ジャンパのある端子を選択すると「変更」になり、表には端子と種類を表示する
  it("changes the type of an existing jumper and lists it with its type", async () => {
    popovers.open = true;
    const content = { jumpers: [{ from: "1", to: "2", kind: "wire" }] } as StripContent;
    const terminals = open([[strip("a", "terminal_block_4p")]], content, { rows, jumpers: [["1", "2"]] } as Partial<TerminalChart>);
    terminals.toggleRow("1");
    terminals.toggleRow("2");
    const text = plain(await render(TerminalEditorDialog));
    expect(text).toContain("選択した端子のジャンパ 1-2 変更 キャンセル");
    expect(text).toContain("1-2 電線");
  });

  // ja: 内部側の向きは、変更するまで「適用」を無効にし、内外スワップのある端子を知らせる
  it("keeps Apply disabled until the side changes and names swapped terminals", async () => {
    popovers.open = true;
    const terminals = open([[strip("a", "terminal_block_4p")]], { sides: { internal: "left", swapped: ["3"] } }, {
      rows: rows.map((r) => ({ ...r, swapped: r.key === "3" })),
    } as Partial<TerminalChart>);
    expect(terminals.internalSide).toBe("left");
    const html = await render(TerminalEditorDialog);
    expect(plain(html)).toContain("内部側にする向き 左側 右側 端子台のすべてのシンボルに使用します。");
    expect(plain(html)).toContain("端子 3 の「内外スワップ」は残ります。");
    expect(html).toMatch(/<button class="btn primary" disabled[^>]*>適用/);
  });
});
