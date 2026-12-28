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

describe("simulation panel additions", () => {
  const device = (id: string): SimDevice => ({ entity_id: id, reference: id, symbol_id: "lamp", volts: 24, amps: 0.5, rating: 1, rating_unit: "A", unjudged: null });
  const show = (over: Partial<SimOpResult> = {}, state: object = {}) =>
    useSimulationStore().$patch({
      panelOpen: true, sheetId: "s1", resultRevision: 1, ...state,
      result: { voltage: 24, nets: [], components: [], warnings: [], findings: [], devices: [device("a")], ...over } as SimOpResult,
    });

  // ja: プロジェクト全体では「表示」と一覧の件数、シートの列を表示し、シートを選ぶと列を隠して件数を絞る
  it("shows the range, the counts and the sheet column only for the whole project", async () => {
    show();
    let html = await render(SimulationPanel);
    expect(html).toContain("プロジェクト全体");
    expect(html).toContain("定格の確認 1");
    expect(html).toContain("計算していない部品 0");
    expect(html).toContain(">シート</th>");
    useSimulationStore().viewSheet = "s2";
    html = await render(SimulationPanel);
    expect(html).toContain("定格の確認 0");
    expect(html).not.toContain(">シート</th>");
    expect(html).toContain("定格を確認する部品はありません。");
  });

  // ja: 安定しない機器は3個まで表示し、残りの件数と、状態を固定する操作を示す
  it("lists three unstable devices with the actions and the number of the rest", async () => {
    const devices = ["K1", "K2", "K3", "K4", "K5"].map((r) => ({ reference: r, entity_id: r }));
    show({ unstable: { passes: 14, devices } });
    const html = await render(SimulationPanel);
    expect(html).toContain("接点の状態が安定しません。");
    expect(html).toContain("14 回目の計算結果を表示しています。");
    expect(html).toContain("操作した状態にする");
    expect(html).toContain("開路にする");
    expect(html).toContain("ほか 2 個を表示");
    expect(html).not.toContain("K4");
  });

  // ja: 計算していない部品は理由の見出しと対処を表示する
  it("groups the parts not calculated by reason with what to do", async () => {
    const skipped = { entity_id: "a", reference: "L1", symbol_id: "lamp", reason: "unreadable_supply" as const, supply: "PS3", message: null };
    show({ not_calculated: [skipped] }, { tab: "skipped" });
    const html = await render(SimulationPanel);
    expect(html).toContain("電源の値を読み取れないため (1)");
    expect(html).toContain("電源 PS3 の電圧を入力してください。");
  });

  // ja: 計算できる電源がないときは「計算していません」と表示し、「計算済み」と電源の電圧は表示しない
  it("never says calculated without a usable supply", async () => {
    show({ status: { state: "not_run", reason: "x", cause: "no_source" }, devices: [] }, { tab: "skipped" });
    const html = await render(SimulationPanel);
    expect(html).toContain("計算していません");
    expect(html).not.toContain("計算済み");
    expect(html).not.toContain("電源 24V");
  });

  // ja: 電圧降下は限度と判定を表示し、「電気の設定...」のリンクを添える
  it("shows the limit, the settings link and the judgement of each load", async () => {
    const load = { entity_id: "a", reference: "L1", supply_volts: 24, load_volts: 23, drop: 1, percent: 4.2, over: true, three_phase: false, reason: null };
    const other = { ...load, entity_id: "x", reference: "L9", load_volts: null, drop: null, percent: null, over: false, reason: "no_length" as const };
    show({}, { tab: "drops", drops: { limit_percent: 3, loads: [load, other] } });
    const html = await render(SimulationPanel);
    expect(html).toContain("限度は電源電圧の 3 % です。");
    expect(html).toContain("電気の設定...");
    expect(html).toContain("限度 3 % を超えています。");
    expect(html).toContain("未評価: 電線の長さがありません。");
    expect(html).toContain("限度超過 1");
    expect(html).toContain("4.2 %");
    expect(html).toContain("接点と開閉器を閉じた状態で計算した値です。");
    expect(html).not.toContain("近似計算");
  });

  // ja: 値に反映しない操作や開路を条件に指定しているときは、接点を閉じた状態の値であることを注意の色で示す
  it("warns that the drops ignore the operated devices of the case", async () => {
    const drops = { limit_percent: 3, loads: [] };
    show({}, { tab: "drops", drops });
    expect(await render(SimulationPanel)).not.toContain("warn limit");
    show({}, { tab: "drops", drops, openSwitches: ["SW1"] });
    expect(await render(SimulationPanel)).toContain("warn limit");
  });

  // ja: 近似計算の電圧降下には、判定に「近似計算」と添える
  it("marks an approximate drop", async () => {
    const load = { entity_id: "a", reference: "L1", supply_volts: 24, load_volts: 23.9, drop: 0.1, percent: 0.4, over: false, three_phase: false, approximate: true, reason: null };
    show({}, { tab: "drops", drops: { limit_percent: 3, loads: [load] } });
    expect(await render(SimulationPanel)).toContain("限度内 (近似計算)");
  });

  // ja: 電圧降下を受け取るまでは計算中、図面を変更したあとは未実行と表示し、空の一覧とは区別する
  it("tells a list still being calculated and an outdated one from an empty one", async () => {
    show({}, { tab: "drops", drops: null });
    let html = await render(SimulationPanel);
    expect(html).toContain("電圧降下を計算しています...");
    expect(html).not.toContain("電圧降下を確認する負荷はありません。");
    useDocumentStore().revision = 2;
    html = await render(SimulationPanel);
    expect(html).not.toContain("電圧降下を計算しています...");
    expect(html).toContain("再実行すると更新します。");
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
