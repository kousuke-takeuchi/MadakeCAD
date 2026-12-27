// 検証結果とシミュレーション結果のパネルに出る文字の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, effectScope, nextTick } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import type { Diagnostic, SimDevice, SimOpResult } from "../ipc";
import { useAtRun } from "../composables/atRun";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import { useVerificationStore } from "../stores/verification";
import SimulationPanel from "./SimulationPanel.vue";
import VerificationPanel from "./VerificationPanel.vue";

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
  const lamp = { kind: "symbol", id: "a", symbol_id: "lamp", at: { x: 20, y: 20 }, rotation: 0, mirror: false, reference: "L1", value: "", attrs: {} };
  const sheet = (id: string, name: string, entities: object) => ({ id, name, size: "A3", orientation: "Landscape", zone_cols: 8, zone_rows: 6, entities });
  const doc = useDocumentStore();
  doc.project = { sheets: [sheet("s1", "電源", { a: lamp }), sheet("s2", "制御", {})] } as never;
  doc.activeSheetId = "s1";
  doc.revision = 1;
});

const render = (panel: typeof SimulationPanel | typeof VerificationPanel) =>
  renderToString(createSSRApp(panel).use(pinia).use(i18n).provide("controller", { reveal: () => {} }));

describe("verification panel", () => {
  const diag = (over: Partial<Diagnostic>): Diagnostic => ({ severity: "error", code: "erc.x", message: "m", sheet_id: "s1", entity_ids: ["a"], ...over });
  const show = (diagnostics: Diagnostic[], filter: string | null = null) =>
    useVerificationStore().$patch({ panelOpen: true, diagnostics, solve: { state: "solved" }, resultRevision: 1, sheetFilter: filter });

  // ja: 問題の行を先に、未評価の行をあとに表示する
  it("shows problems before the items that were not evaluated", async () => {
    show([diag({ severity: "info", code: "elec.no_current_attr", message: "あと" }), diag({ message: "さき" })]);
    const html = await render(VerificationPanel);
    expect(html.indexOf("さき")).toBeLessThan(html.indexOf("あと"));
    expect(html).toContain("1 · A1");
  });

  // ja: 図面全体の未評価は、別のシートに絞り込んでも表示し、「指摘はありません」とは表示しない
  it("keeps a whole drawing item that was not evaluated visible under a sheet filter", async () => {
    show([diag({ severity: "info", code: "elec.not_evaluated", entity_ids: [], message: "計算していません" })], "s2");
    const html = await render(VerificationPanel);
    expect(html).toContain("計算していません");
    expect(html).not.toContain("このシートの指摘はありません。");
  });
});

describe("simulation panel", () => {
  const device = (id: string, over: Partial<SimDevice> = {}): SimDevice => ({
    entity_id: id, reference: id, symbol_id: "lamp", volts: 24, amps: 0.5, rating: null, rating_unit: null, unjudged: "no_rating", ...over,
  });
  const show = (devices: SimDevice[]) =>
    useSimulationStore().$patch({
      panelOpen: true, sheetId: "s1", resultRevision: 1,
      result: { voltage: 24, nets: [], components: [], warnings: [], findings: [], devices } as SimOpResult,
    });

  // ja: 未評価が多いときは、理由と件数の1行にまとめ、見出しの件数はそのまま表示する
  it("folds many parts that were not evaluated into one line with the reason, and keeps the count", async () => {
    show(["RY1", "RY2", "RY3", "RY4"].map((id) => device(id)));
    const html = await render(SimulationPanel);
    expect(html).toContain("未評価 4");
    expect(html).toContain("未評価: 比べる定格が入力されていません。");
    expect(html).toContain("(4)");
    expect(html).not.toContain("RY1");
    expect(html).not.toContain("定格内");
  });

  // ja: 電流が分からない負荷があるときは、ほかの部品の電流にその分が含まれないことを表示する
  it("says that currents leave out the loads of unknown current", async () => {
    show([device("BT1", { rating: 5, rating_unit: "A", unjudged: null }), device("M1", { amps: null, unjudged: "no_current" })]);
    const html = await render(SimulationPanel);
    expect(html).toContain("電流が分からない負荷が 1 件あります。");
    expect(html).toContain("定格内");
  });

  // ja: 電流が分からない負荷を選ぶと、詳細の電流は 0 A ではなく「なし」になる
  it("shows no current for a selected load of unknown current", async () => {
    show([device("a", { amps: null, unjudged: "no_current" })]);
    const sim = useSimulationStore();
    sim.result!.loads = [{ entity_id: "a", kind: "component", amps: 0.000024, volts: [24, 0], limit: null, limit_kind: null, ratio: null }];
    useDocumentStore().selection = new Set(["a"]);
    expect(await render(SimulationPanel)).not.toContain("0.00 A");
  });

  // ja: 電源につながらない電線を選ぶと、詳細の電流と電圧は 0 ではなく「なし」になる
  it("shows no current and no voltage for a selected wire that no supply feeds", async () => {
    show([]);
    const sim = useSimulationStore();
    sim.result!.loads = [{ entity_id: "a", kind: "wire", amps: null, volts: [null, null], limit: 12, limit_kind: "wire_ampacity", ratio: null }];
    useDocumentStore().selection = new Set(["a"]);
    const html = await render(SimulationPanel);
    expect(html).not.toContain("0.00");
    expect(html.match(/>なし</g)).toHaveLength(2);
  });

  // ja: 計算ケースのボタンは「計算ケース」のまとまりにし、長い名前は全体をツールチップで表示する
  it("groups the study case buttons under a name and gives the full name as a tooltip", async () => {
    show([]);
    useDocumentStore().project!.sim_cases = [{ id: "c", name: "とても長い名前のケース", open_switches: [], overrides: {}, faults: [] }];
    const html = await render(SimulationPanel);
    expect(html).toContain('role="group" aria-label="計算ケース"');
    expect(html).toContain('title="とても長い名前のケース"');
  });
});

describe("values taken from the drawing of the run", () => {
  // ja: 結果のあとで図面を変えても、位置や部品名は計算したときのまま残す。新しい結果では作り直す
  it("keeps the values after a later edit and rebuilds them for a new result", async () => {
    const doc = useDocumentStore();
    const verification = useVerificationStore();
    verification.$patch({ diagnostics: [], solve: { state: "solved" }, resultRevision: 2 });
    let built = 0;
    const scope = effectScope();
    const value = scope.run(() => useAtRun(() => verification.diagnostics, () => verification.stale, () => (built += 1)))!;
    expect(value.value).toBe(1);
    doc.revision = 2; // 結果のあとに届いた、計算より前の変更
    await nextTick();
    expect(value.value).toBe(2);
    doc.revision = 3;
    await nextTick();
    expect(value.value).toBe(2);
    verification.diagnostics = [];
    await nextTick();
    expect(value.value).toBe(3);
    scope.stop();
  });
});
