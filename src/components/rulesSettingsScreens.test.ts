// 端末処理のルール、端子の容量 (画面38)、電気の設定 (画面42) の表示の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { type Component, createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import { ipc, type Entity, type Part, type Project, type TerminationRule } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useElectricalSettingsStore } from "../stores/electricalSettings";
import { useTerminalCapacityStore } from "../stores/terminalCapacity";
import { useTerminationRulesStore } from "../stores/terminationRules";
import ElectricalSettingsDialog from "./ElectricalSettingsDialog.vue";
import { closeTopModal, resetModals } from "./modalRegistry";
import TerminalCapacityDialog from "./TerminalCapacityDialog.vue";
import TerminalCapacityRow from "./TerminalCapacityRow.vue";
import TerminationRulesDialog from "./TerminationRulesDialog.vue";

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
  vi.restoreAllMocks();
  resetModals();
});

const render = async (component: Component, props: Record<string, unknown> = {}) =>
  (await renderToString(createSSRApp(component, props).use(pinia).use(i18n))).replace(/ data-v-[0-9a-f]+|<!--[\s\S]*?-->/g, "");

const primary = (html: string) => html.match(/<button class="btn primary"[^>]*>/)![0];
/** 誤りの印 (class="… bad …") がある欄の数。 */
const badFields = (html: string) => [...html.matchAll(/class="([^"]*)"/g)].filter((m) => m[1].split(" ").includes("bad")).length;

const symbol = (value: string, attrs: Record<string, string> = {}) =>
  ({ kind: "symbol", id: "a", symbol_id: "terminal", value, attrs }) as unknown as Extract<Entity, { kind: "symbol" }>;
const drawing = (entity: Entity, more: Partial<Project> = {}) =>
  ({ sheets: [{ id: "s1", entities: { a: entity } }], ...more }) as unknown as Project;
const database = (part: Partial<Part> | null) =>
  vi.spyOn(ipc, "getPart").mockResolvedValue(part && ({ part_no: "SAMPLE-TB25", ...part } as Part));

describe("termination rules dialog", () => {
  const open = (termination_rules: TerminationRule[]) => {
    useDocumentStore().project = { sheets: [], termination_rules } as unknown as Project;
    const store = useTerminationRulesStore();
    store.openDialog();
    return store;
  };

  // ja: ルールがないときは、行の追加を案内する文を表示し、「保存」は無効になる
  it("says that there are no rules and disables Save", async () => {
    open([]);
    const html = await render(TerminationRulesDialog);
    expect(html).toContain("端末処理のルールはありません。「行を追加」で追加してください。");
    expect(html).toContain("0 行");
    expect(primary(html)).toContain("disabled");
  });

  // ja: 誤りのある欄を示し、行の番号と理由を表示する
  it("marks the wrong fields and names the row and the reason", async () => {
    const store = open([{ treatment: { kind: "ferrule" } }]);
    store.updateRow(0, { sqMin: "2", sqMax: "0.75", strip: "0" });
    const html = await render(TerminationRulesDialog);
    expect(html).toContain("1 行目: 線径の下限が上限を超えています。");
    expect(html).toContain("1 行目: ストリップ長は 0 より大きい数値を入力してください。");
    expect(badFields(html)).toBe(3);
    expect(primary(html)).toContain("disabled");
  });

  // ja: 使用されない行の警告を表示しても、「保存」は有効のままになる
  it("warns about an unused row and still allows saving", async () => {
    const store = open([{ treatment: { kind: "ferrule" } }]);
    store.addRow();
    const html = await render(TerminationRulesDialog);
    expect(html).toContain("2 行目は使用されません。1 行目がすべての接続に合います。1 行目を下へ移動してください。");
    expect(primary(html)).not.toContain("disabled");
  });
});

describe("terminal capacity in the properties", () => {
  const row = async (entity: Extract<Entity, { kind: "symbol" }>, part: Partial<Part> | null) => {
    database(part);
    useDocumentStore().project = drawing(entity);
    await useTerminalCapacityStore().loadRow(entity.value.trim());
    return render(TerminalCapacityRow, { entity });
  };
  const values = { terminal_max_wires: "2", terminal_max_sq: "2.5" };

  // ja: 図面の部品の値が部品DBと同じときは、値と「部品DB」を表示する
  it("shows the values with the database badge when both agree", async () => {
    const html = await row(symbol("SAMPLE-TB25", values), { terminal_max_wires: 2, terminal_max_sq: 2.5 });
    expect(html).toContain("2 本、2.5 sq");
    expect(html).toContain(">部品DB<");
    expect(html).toContain("設定...");
  });

  // ja: 図面の部品の値が部品DBと違うときは、検証に使う図面の値だけを表示し、「部品DB」は表示しない
  it("does not call a value the database value when the database holds another one", async () => {
    const html = await row(symbol("SAMPLE-TB25", values), { terminal_max_wires: 3, terminal_max_sq: 2.5 });
    expect(html).toContain("2 本、2.5 sq");
    expect(html).not.toContain(">部品DB<");
  });

  // ja: 容量がない部品は「未設定」、部品DBにない型番は「設定...」なし、型番が空の部品は入力の案内を表示する
  it("tells apart an unset capacity, an unknown part number and an empty one", async () => {
    const unset = await row(symbol("SAMPLE-TB25"), {});
    expect(unset).toContain("未設定");
    expect(unset).toContain("設定...");
    const unknown = await row(symbol("SAMPLE-TB99"), null);
    expect(unknown).toContain("部品DBに登録がありません");
    expect(unknown).not.toContain("設定...");
    expect(await row(symbol(""), null)).toContain("型番を入力すると、端子の容量を設定できます。");
  });
});

describe("terminal capacity dialog", () => {
  // ja: 部品DBに保存できて図面に反映できないときは、保存できたことと反映できなかったことの両方を表示する
  it("reports a saved part whose drawing update failed", async () => {
    database({});
    vi.spyOn(ipc, "setPartTerminalCapacity").mockResolvedValue();
    vi.spyOn(ipc, "executeBatch").mockRejectedValue(new Error("refused"));
    useDocumentStore().project = drawing(symbol("SAMPLE-TB25"));
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    expect(primary(await render(TerminalCapacityDialog))).toContain("disabled");
    store.edit({ wires: "2" });
    await store.save();
    const html = await render(TerminalCapacityDialog);
    expect(html).toContain("この図面の同じ型番の部品 (1 個) にも反映する");
    expect(html).toContain("部品DBに保存しました。図面の部品には反映できませんでした。");
    expect(html).not.toContain("値は変わっていません");
  });

  // ja: 部品DBに保存できないときは、値が変わっていないことを表示する
  it("says that nothing changed when the database save fails", async () => {
    database({});
    vi.spyOn(ipc, "setPartTerminalCapacity").mockRejectedValue(new Error("locked"));
    const store = useTerminalCapacityStore();
    await store.openFor("SAMPLE-TB25");
    store.edit({ wires: "2" });
    await store.save();
    expect(await render(TerminalCapacityDialog)).toContain("部品DBに保存できませんでした。値は変わっていません。");
  });
});

describe("electrical settings dialog", () => {
  const defaults = { ampacity_table: "pvc_60c", reduction_factor: 1, voltage_drop_percent: 3, default_source_voltage: 24 };
  const open = async () => {
    useDocumentStore().project = { sheets: [] } as unknown as Project;
    vi.spyOn(ipc, "electricalReference").mockResolvedValue({ ampacity: [{ sq: 1.5, amps: 11 }, { sq: 7, amps: 77 }, { sq: 9, amps: 99 }], defaults });
    const store = useElectricalSettingsStore();
    await store.openDialog();
    return store;
  };

  // ja: 許容電流の表は開くまで表示せず、開くとコアから読んだ行と、判定する線径の範囲だけを表示する
  it("shows the ampacity rows of the core only when the table is opened", async () => {
    const store = await open();
    expect(await render(ElectricalSettingsDialog)).not.toContain("<table");
    store.toggleTable();
    const html = await render(ElectricalSettingsDialog);
    expect([...html.matchAll(/<td class="mono">([^<]*)<\/td>/g)].map((m) => m[1])).toEqual(["1.5", "11", "7", "77", "9", "99"]);
    expect(html).toContain("1.5 sq より細い電線と 9 sq より太い電線は判定しません。");
  });

  // ja: 誤りのある3つの欄ごとに理由を表示し、「適用」は無効になる
  it("gives one reason for each wrong field and disables Apply", async () => {
    const store = await open();
    store.update("reduction", "1.2");
    store.update("drop", "0");
    store.update("voltage", "");
    const html = await render(ElectricalSettingsDialog);
    expect(badFields(html)).toBe(3);
    expect(html).toContain("低減係数は 0 より大きく 1 以下の数値を入力してください。");
    expect(html).toContain("電圧降下の限度は 0 より大きく 100 以下の数値を入力してください。");
    expect(html).toContain("既定の電源電圧は 0 より大きい数値を入力してください。");
    expect(primary(html)).toContain("disabled");
  });

  // ja: Esc は保存せずに画面を閉じる
  it("closes on Esc without applying", async () => {
    const execute = vi.spyOn(ipc, "executeCommand");
    const store = await open();
    store.update("reduction", "0.7");
    await render(ElectricalSettingsDialog);
    expect(closeTopModal()).toBe(true);
    expect(store.open).toBe(false);
    expect(execute).not.toHaveBeenCalled();
  });
});
