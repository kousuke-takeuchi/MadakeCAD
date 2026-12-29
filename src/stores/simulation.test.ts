import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type SimFinding, type SimOpResult } from "../ipc";
import { nextCaseName, useSimulationStore } from "./simulation";
import { i18n } from "../i18n";
import { useDocumentStore } from "./document";

const result: SimOpResult = {
  voltage: 24,
  nets: [{ name: "N001", volts_min: 23.9, volts_max: 24, wire_ids: [] }],
  components: [{ reference: "L1", entity_id: "e1", amps: 2, watts: 48 }],
  warnings: [],
};

describe("simulation store", () => {
  beforeEach(() => {
    // 新しいケースの名前は表示言語の言葉になる
    i18n.global.locale.value = "ja";
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  // ja: runでDC解析結果を取得してパネルを開く
  it("run fetches the DC result and opens the panel", async () => {
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    await store.run(null);
    expect(store.panelOpen).toBe(true);
    expect(store.result?.components[0].reference).toBe("L1");
    expect(store.error).toBeNull();
  });

  // ja: 開閉トグルは再実行時にopen_switchesとして渡される
  it("toggled switches are passed as open_switches on the next run", async () => {
    const store = useSimulationStore();
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    store.toggleOpen("SW1");
    await store.run(null);
    expect(spy).toHaveBeenCalledWith(null, ["SW1"], {});
    store.toggleOpen("SW1");
    await store.run(null);
    expect(spy).toHaveBeenLastCalledWith(null, [], {});
  });

  // ja: 失敗時(ngspice未導入等)はエラーメッセージを保持したままパネルを開く
  it("failures (e.g. ngspice missing) keep the error message and still open the panel", async () => {
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockRejectedValue(new Error("ngspiceが見つかりません"));
    await store.run(null);
    expect(store.panelOpen).toBe(true);
    expect(store.result).toBeNull();
    expect(store.error).toContain("ngspice");
  });


  // ja: 計算が重なったときは、あとから始めた計算の結果を残す (ケースを続けて切り替えても、選んだケースの結果になる)
  it("keeps the result of the latest run when an earlier one answers later", async () => {
    const store = useSimulationStore();
    const calls: ((r: SimOpResult) => void)[] = [];
    vi.spyOn(ipc, "simulateOp").mockImplementation(() => new Promise((resolve) => calls.push(resolve)));
    const first = store.run(null);
    const second = store.run(null);
    calls[1]({ ...result, voltage: 12 });
    await second;
    calls[0](result);
    await first;
    expect(store.result?.voltage).toBe(12);
    expect(store.running).toBe(false);
  });

  // ja: 電流の値が無い負荷は「電流が分からない」とし、0 A と区別する
  it("tells a load of unknown current from one that carries none", async () => {
    const store = useSimulationStore();
    const part = { reference: "", symbol_id: "lamp", volts: 24, amps: null, rating: null, rating_unit: null };
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({
      ...result,
      devices: [{ ...part, entity_id: "m1", unjudged: "no_current" }, { ...part, entity_id: "k1", amps: 0, unjudged: "no_rating" }],
    });
    await store.run(null);
    expect(store.currentUnknown("m1")).toBe(true);
    expect(store.currentUnknown("k1")).toBe(false);
    expect(store.currentUnknown("w1")).toBe(false);
  });

  // ja: 定格超過は重さごとに数えられ、結果に定格超過が無ければ空になる
  it("rating findings are counted by severity and empty when the result has none", async () => {
    const store = useSimulationStore();
    expect(store.findings).toEqual([]);
    const f = (severity: "error" | "warning" | "info") => ({
      code: "sim.fuse_rating", severity, reference: "F1", entity_ids: ["e1"], value: 8, limit: 5, message: "F1",
    });
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...result, findings: [f("error"), f("warning"), f("warning")] });
    await store.run(null);
    expect(store.counts).toEqual({ error: 1, warning: 2, info: 0, unevaluated: 0 });
  });

  // ja: 知らない重さの定格超過は「情報」の件数に入る
  it("counts a rating finding of unknown severity under info", async () => {
    const store = useSimulationStore();
    const odd: SimFinding = {
      code: "sim.brand_new", severity: "not_evaluated" as SimFinding["severity"], reference: "F1",
      entity_ids: ["e1"], value: 8, limit: 5, message: "F1",
    };
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...result, findings: [odd] });
    await store.run(null);
    expect(store.counts).toEqual({ error: 0, warning: 0, info: 1, unevaluated: 0 });
  });



  // ja: 計算したシートを覚え、シートの指定が無ければ先頭シートを覚える
  it("a run remembers its sheet, or the first sheet when none is given", async () => {
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    await store.run("s2");
    expect(store.sheetId).toBe("s2");
    const doc = useDocumentStore();
    doc.project = { sheets: [{ id: "first" }] } as unknown as typeof doc.project;
    await store.run(null);
    expect(store.sheetId).toBe("first");
  });


  const withLoads = (ids: string[]): SimOpResult => ({
    ...result,
    findings: [],
    loads: ids.map((id) => ({ entity_id: id, kind: "wire" as const, amps: 12, volts: [24, 23], limit: 10, limit_kind: "wire_ampacity" as const, ratio: 1.2 })),
  });
  const docWith = (ids: string[], sheetId = "s1") => {
    const doc = useDocumentStore();
    doc.project = { sheets: [{ id: sheetId, entities: Object.fromEntries(ids.map((id) => [id, { kind: "wire", id, points: [] }])) }] } as unknown as typeof doc.project;
    doc.activeSheetId = sheetId;
    doc.revision = 5;
    return doc;
  };

  // ja: 結果は計算したシートにだけ重ね、ほかのシートを開いているときは描かない
  it("the overlay is shown only on the sheet that was simulated", async () => {
    const doc = docWith(["w1"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    expect(store.overlay?.items.get("w1")?.level).toBe("over");
    doc.activeSheetId = "other";
    expect(store.overlay).toBeNull();
  });

  // ja: プロジェクト全体の結果は、別の回路図シートを開いても重ねる
  it("a project wide result is also drawn on another schematic sheet", async () => {
    const doc = docWith(["w1"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1", "w2"]));
    await store.run(doc.activeSheetId);
    const first = doc.project!.sheets[0];
    doc.project!.sheets.push({ ...first, id: "second", entities: { w2: first.entities.w1 } });
    doc.activeSheetId = "second";
    expect([...store.overlay!.items.keys()]).toEqual(["w2"]);
  });

  // ja: 整えバリアントのシートは、そのシートだけを計算し、「表示」もそのシートになる
  it("a variant sheet is calculated alone", async () => {
    const doc = docWith(["w1"]);
    const first = doc.project!.sheets[0];
    doc.project!.sheets.push({ ...first, id: "copy", variant_of: first.id });
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    const store = useSimulationStore();
    await store.run("copy");
    expect(spy).toHaveBeenLastCalledWith("copy", [], {});
    expect([store.calcSheet, store.viewSheet]).toEqual(["copy", "copy"]);
    expect(store.overlay).toBeNull();
  });

  // ja: 計算できる電源がないときは、「計算していない部品」を表示する
  it("switches to the parts not calculated when there is no usable supply", async () => {
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...result, status: { state: "not_run", reason: "x", cause: "no_source" } });
    const store = useSimulationStore();
    await store.run(null);
    expect(store.tab).toBe("skipped");
  });

  // ja: 電圧降下は一覧を表示したときに受け取り、負荷を開くとその内訳を求め、経路の配線を図面で強調する
  it("loads the voltage drops and highlights the path of the opened load", async () => {
    const doc = docWith(["w1"]);
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads([]));
    const load = { entity_id: "m1", reference: "M1", supply_volts: 24, load_volts: 23, drop: 1, percent: 4, over: true, three_phase: false, reason: null };
    const spy = vi.spyOn(ipc, "voltageDrops").mockResolvedValue({
      limit_percent: 3,
      loads: [{ ...load, sections: [{ from: "a", to: "b", color: "red", sq: 0.75, length_m: 1, drop: 1, wire_ids: ["w1"] }] }],
    });
    const store = useSimulationStore();
    await store.run(doc.activeSheetId);
    expect(spy).not.toHaveBeenCalled();
    store.showTab("drops");
    await Promise.resolve();
    expect(spy).toHaveBeenLastCalledWith(null, null, null);
    store.toggleDropLoad("m1");
    await Promise.resolve();
    expect(spy).toHaveBeenLastCalledWith(null, null, "m1");
    expect(store.overlay?.items.get("w1")?.level).toBe("path");
    store.toggleDropLoad("m1");
    expect(store.overlay?.items.has("w1")).toBe(false);
  });

  /** 電圧降下の答えを、呼んだ順に後から返せるようにする。 */
  const slowDrops = () => {
    const calls: { answer: (revision?: number) => void; fail: () => void }[] = [];
    const spy = vi.spyOn(ipc, "voltageDrops").mockImplementation(
      () =>
        new Promise((resolve, reject) => {
          const no = calls.length + 1;
          calls.push({ answer: (revision) => resolve({ revision, limit_percent: no, loads: [] }), fail: () => reject(new Error("x")) });
        }),
    );
    return { calls, spy };
  };
  const settle = () => new Promise((resolve) => setTimeout(resolve));

  // ja: 新しい計算のあとに届いた、前の計算の電圧降下は使わない
  it("ignores voltage drops that answer after a new run", async () => {
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    const { calls } = slowDrops();
    const store = useSimulationStore();
    await store.run(null);
    store.showTab("drops");
    await store.run(null);
    expect(calls).toHaveLength(2);
    calls[1].answer();
    await settle();
    calls[0].answer();
    await settle();
    expect(store.drops?.limit_percent).toBe(2);
  });

  // ja: 内訳を受け取る前に行を閉じても、一覧は表示する。前の問い合わせの失敗は、あとの答えを消さない
  it("keeps the list when a row is closed early or an earlier request fails", async () => {
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    const { calls } = slowDrops();
    const store = useSimulationStore();
    await store.run(null);
    store.showTab("drops");
    store.toggleDropLoad("m1");
    store.toggleDropLoad("m1");
    calls[1].answer();
    await settle();
    calls[0].fail();
    await settle();
    expect(store.drops?.limit_percent).toBe(2);
    expect(store.dropsError).toBeNull();
  });

  // ja: 図面を変更したあとは電圧降下を受け取らず、結果と違う版の値も使わない
  it("never mixes voltage drops of a changed drawing with an older result", async () => {
    const doc = docWith(["w1"]);
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...withLoads([]), revision: doc.revision });
    const { calls, spy } = slowDrops();
    const store = useSimulationStore();
    await store.run(doc.activeSheetId);
    store.showTab("drops");
    calls[0].answer(doc.revision + 1);
    await settle();
    expect(store.drops).toBeNull();
    doc.revision += 1;
    store.showTab("drops");
    expect(spy).toHaveBeenCalledTimes(1);
  });

  // ja: 電源を直して計算できるようになると、定格の一覧に戻る
  it("returns to the ratings once a usable supply exists", async () => {
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...result, status: { state: "not_run", reason: "x", cause: "no_source" } });
    const store = useSimulationStore();
    await store.run(null);
    spy.mockResolvedValue(result);
    await store.run(null);
    expect(store.tab).toBe("ratings");
  });

  // ja: 計算の後で図面を編集すると結果は古いとみなされ、重ねる表示は「古い」印付きになる
  it("editing the drawing after a run marks the result stale", async () => {
    const doc = docWith(["w1"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    expect(store.stale).toBe(false);
    doc.revision = 6;
    expect(store.stale).toBe(true);
    expect(store.overlay?.stale).toBe(true);
  });

  // ja: 計算に失敗すると、前の結果の色は残らない
  it("a failed run leaves no overlay from the previous result", async () => {
    docWith(["w1"]);
    const store = useSimulationStore();
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    spy.mockRejectedValue(new Error("ngspice"));
    await store.run("s1");
    expect(store.overlay).toBeNull();
  });

  // ja: 「図面に重ねる」を切ると表示が消え、パネルを閉じても消える
  it("turning off the drawing toggle or closing the panel hides the overlay", async () => {
    docWith(["w1"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    store.toggleShowOnDrawing();
    expect(store.overlay).toBeNull();
    store.toggleShowOnDrawing();
    expect(store.overlay).not.toBeNull();
    store.close();
    expect(store.overlay).toBeNull();
  });

  // ja: 図面で選んだ電線・部品の値を引ける (値の無い物を選んでいれば空)
  it("the selected wire or part's values can be looked up", async () => {
    const doc = docWith(["w1", "x"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    doc.selection = new Set(["x"]);
    expect(store.selectedLoad).toBeNull();
    doc.selection = new Set(["w1"]);
    expect(store.selectedLoad?.amps).toBe(12);
    expect(store.loadOf("w1")?.limit).toBe(10);
  });

  // ja: 計算中に図面を編集すると、その結果は最初から古いとみなされる (計算を始めたときの図面で判定する)
  it("an edit made while the simulation runs marks its result stale", async () => {
    const doc = docWith(["w1"]);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockImplementation(async () => {
      doc.revision = 6;
      return withLoads(["w1"]);
    });
    await store.run("s1");
    expect(store.stale).toBe(true);
  });

  // ja: 図面の変更の通知が計算の結果より遅れて届いても、結果は古い扱いにならない
  it("does not treat a result as stale when the drawing's change arrives after the result", async () => {
    const doc = docWith(["w1"]);
    const store = useSimulationStore();
    const ahead = doc.revision + 2;
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...withLoads(["w1"]), revision: ahead });
    await store.run("s1");
    expect(store.stale).toBe(false);
    doc.revision = ahead;
    expect(store.stale).toBe(false);
    doc.revision = ahead + 1;
    expect(store.stale).toBe(true);
  });

  const fakeExecute = (doc: ReturnType<typeof useDocumentStore>) =>
    vi.spyOn(doc, "execute").mockImplementation(async (cmd) => {
      const cases = doc.project!.sim_cases ?? (doc.project!.sim_cases = []);
      if (cmd.type === "set_sim_case") {
        const i = cases.findIndex((c) => c.id === cmd.case.id);
        if (i >= 0) cases[i] = cmd.case;
        else cases.push(cmd.case);
      } else if (cmd.type === "remove_sim_case") {
        doc.project!.sim_cases = cases.filter((c) => c.id !== cmd.id);
      }
      return { revision: 1, ops: [] } as never;
    });

  // ja: 「通常」のまま条件を足すと「ケース 1」が作られて選ばれ、条件はそのケースに入る
  it("adding a condition while Normal is selected creates and selects Case 1", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    expect(await store.addCondition("M1.current_a=40")).toBe(true);
    expect(store.selectedCase?.name).toBe("ケース 1");
    expect(store.selectedCase?.overrides).toEqual({ M1: { current_a: "40" } });
  });

  // ja: ケースの名前は空いている一番小さい番号になる
  it("new case names take the first free number", () => {
    const c = (name: string) => ({ id: name, name, open_switches: [], overrides: {}, faults: [] });
    expect(nextCaseName([])).toBe("ケース 1");
    expect(nextCaseName([c("ケース 1"), c("ケース 3")])).toBe("ケース 2");
  });

  // ja: 選んだケースで計算し、条件のチップはそのケースから作られる (消えた電線を指す故障は「見つからない」印付き)
  it("runs with the selected case and builds chips from it, marking faults whose wire is gone", async () => {
    const doc = docWith(["w1"]);
    doc.project!.sim_cases = [{ id: "c1", name: "Short", open_switches: [], overrides: {}, faults: [
      { kind: "short", target: { wire_id: "w1" } }, { kind: "open", wire_id: "gone" } ] }];
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    const store = useSimulationStore();
    store.selectCase("c1");
    await store.run("s1");
    // 計算はプロジェクト全体で行う (画面41)
    expect(spy).toHaveBeenLastCalledWith(null, [], { caseId: "c1" });
    expect(store.conditions.map((c) => [c.kind, c.missing])).toEqual([["short", false], ["open", true]]);
  });

  // ja: 選んでいるケースを消すと「通常」に戻る
  it("deleting the selected case falls back to Normal", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await store.addCondition("M1.current_a=40");
    await store.deleteCase();
    expect(store.caseId).toBeNull();
    expect(doc.project!.sim_cases).toEqual([]);
  });

  // ja: undo などでケースが無くなったら、選択は「通常」として扱われる
  it("a selected case that disappears from the project reads as Normal", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await store.addCondition("M1.current_a=40");
    doc.project!.sim_cases = [];
    expect(store.selectedCase).toBeNull();
  });

  // ja: 「短絡 ネット名」はそのネットの最初の電線への短絡としてケースに入る
  it("short NET is stored as a short on the net's first wire", async () => {
    const doc = docWith(["w1", "w2"]);
    fakeExecute(doc);
    vi.spyOn(ipc, "getNetlist").mockResolvedValue([{ name: "P24", pins: [], wire_ids: ["w2", "w1"] }] as never);
    const store = useSimulationStore();
    expect(await store.addCondition("短絡 P24")).toBe(true);
    expect(store.selectedCase?.faults).toEqual([{ kind: "short", target: { wire_id: "w2" } }]);
    expect(await store.addCondition("短絡 NOPE")).toBe(false);
  });

  // ja: 「短絡 ネット名」のネットを調べている間に別のケースを選んでも、条件は追加したときのケースに入る
  it("a short goes into the case it was typed for, even when another case is chosen meanwhile", async () => {
    const doc = docWith(["w1"]);
    const c = (id: string) => ({ id, name: id, open_switches: [], overrides: {}, faults: [] });
    doc.project!.sim_cases = [c("a"), c("b")];
    fakeExecute(doc);
    let answer = (_: unknown) => {};
    vi.spyOn(ipc, "getNetlist").mockImplementation(() => new Promise((resolve) => (answer = resolve as never)));
    const store = useSimulationStore();
    store.selectCase("a");
    const adding = store.addCondition("短絡 P24");
    store.selectCase("b");
    answer([{ name: "P24", pins: [], wire_ids: ["w1"] }]);
    expect(await adding).toBe(true);
    expect(doc.project!.sim_cases.map((c) => c.faults.length)).toEqual([1, 0]);
  });

  // ja: ケースの名前の変更が断られたら false を返し、ケースは変わらない
  it("a refused rename returns false and leaves the case unchanged", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc).mockRejectedValueOnce(new Error("既にあります"));
    const store = useSimulationStore();
    store.selectCase(null);
    doc.project!.sim_cases = [{ id: "c1", name: "A", open_switches: [], overrides: {}, faults: [] }];
    store.selectCase("c1");
    expect(await store.renameCase("B")).toBe(false);
    expect(store.selectedCase?.name).toBe("A");
  });

  // ja: ケースの名前を変えると、結果が「未実行」にならないように計算し直す。結果が古ければ計算しない
  it("runs again after a rename so that the result stays current, but not when it was already old", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    vi.spyOn(ipc, "simulateOp").mockImplementation(async () => ({ ...result, revision: doc.revision }));
    await store.newCase();
    await store.run(null);
    const calls = vi.mocked(ipc.simulateOp).mock.calls.length;
    await store.renameCase("A");
    expect(ipc.simulateOp).toHaveBeenCalledTimes(calls + 1);
    await vi.waitFor(() => expect(store.running).toBe(false));
    doc.revision += 1;
    await store.renameCase("B");
    expect(ipc.simulateOp).toHaveBeenCalledTimes(calls + 1);
  });

  // ja: 読めない条件の入力は断られ、ケースは作られない
  it("an unreadable condition is refused and creates no case", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    expect(await store.addCondition("M1=40")).toBe(false);
    expect(doc.project!.sim_cases ?? []).toEqual([]);
  });

  // ja: 結果が出ているときにケースの条件を変えると、同じシートで自動で計算し直す
  it("changing the case after a run re-runs on the same sheet with the case", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.run("s1");
    await store.addCondition("M1.current_a=40");
    expect(spy).toHaveBeenLastCalledWith(null, [], { caseId: store.caseId });
    expect(spy).toHaveBeenCalledTimes(2);
  });

  // ja: 結果がまだ無いときにケースを変えても、計算は始めない
  it("changing the case before any run does not start one", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(withLoads(["w1"]));
    await store.addCondition("M1.current_a=40");
    expect(spy).not.toHaveBeenCalled();
  });

  // ja: 条件は1つずつ外せ (部品の最後の属性を外すとその部品も消える)、属性名に「.」があっても外せる。まとめて全部外すとケースは空で残る
  it("conditions can be removed one by one, also with a dotted attribute, or all at once", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await store.addCondition("M1.rating.max=5");
    await store.addFault({ kind: "open", wire_id: "w1" });
    expect(store.conditions.map((c) => c.key)).toEqual(["set:M1.rating.max", "open:0"]);
    await store.removeCondition("set:M1.rating.max");
    expect(store.selectedCase?.overrides).toEqual({});
    await store.addCondition("M1.current_a=40");
    await store.clearConditions();
    expect(store.selectedCase?.faults).toEqual([]);
    expect(store.selectedCase?.overrides).toEqual({});
  });

  // ja: 同じ故障は2回足しても1つだけ
  it("the same fault is stored once", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await store.addFault({ kind: "short", target: { wire_id: "w1" } });
    await store.addFault({ kind: "short", target: { wire_id: "w1" } });
    expect(store.selectedCase?.faults.length).toBe(1);
  });

  // ja: ケースの複製は「元の名前 1」のような空いた名前で作られ、選ばれる
  it("duplicating a case makes a copy with a free name and selects it", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await store.addCondition("M1.current_a=40");
    const first = store.caseId;
    expect(await store.duplicateCase()).toBe(true);
    expect(store.caseId).not.toBe(first);
    expect(store.selectedCase?.name).toBe("ケース 1 1");
    expect(store.selectedCase?.overrides).toEqual({ M1: { current_a: "40" } });
  });

  // ja: 別のシートにある電線を指す故障は「見つからない」にしない (どのシートにも無いときだけ印を付ける)
  it("a fault on a wire of another sheet is not marked missing", () => {
    const doc = docWith(["w1"]);
    (doc.project!.sheets as unknown as { id: string; entities: Record<string, unknown> }[]).push({ id: "s2", entities: { w9: { kind: "wire", id: "w9", points: [] } } });
    doc.project!.sim_cases = [{ id: "c1", name: "c", open_switches: [], overrides: {}, faults: [
      { kind: "open", wire_id: "w9" }, { kind: "open", wire_id: "nowhere" } ] }];
    const store = useSimulationStore();
    store.selectCase("c1");
    expect(store.conditions.map((c) => c.missing)).toEqual([false, true]);
  });

  // ja: 続けて速く編集しても、編集は1つずつ順に保存され、どれも失われない (「通常」から2つ足してもケースは1つ)
  it("quick successive edits are saved one after another and none is lost", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    await Promise.all([store.setOverride("M1", "current_a", "40"), store.setOverride("M2", "current_a", "5")]);
    expect(doc.project!.sim_cases?.length).toBe(1);
    expect(store.selectedCase?.overrides).toEqual({ M1: { current_a: "40" }, M2: { current_a: "5" } });
  });

  // ja: 新しいケースの名前の頭は画面の言語に合わせて変えられる
  it("the new-case name prefix follows the language set by the panel", async () => {
    const doc = docWith(["w1"]);
    fakeExecute(doc);
    const store = useSimulationStore();
    store.caseNameBase = "Case";
    await store.newCase();
    expect(store.selectedCase?.name).toBe("Case 1");
  });

  // ja: 接点の短絡のチップは、図面に印字した端子番号で示す
  it("fault chips on a relay contact carry the terminal printed on the drawing", () => {
    const doc = docWith(["w1"]);
    (doc.project!.sheets[0].entities as Record<string, unknown>).k1 = {
      kind: "symbol", id: "k1", symbol_id: "relay_contact_no", reference: "K1", device: "d1", function: "23-24",
    };
    doc.project!.devices = {
      d1: { id: "d1", tag: { product: "K1" }, kind: "relay", functions: [{ key: "23-24", kind: "contact_no", terminals: ["23", "24"], origin: "derived" }] },
    } as unknown as NonNullable<typeof doc.project>["devices"];
    doc.project!.sim_cases = [{ id: "c1", name: "c", open_switches: [], overrides: {}, faults: [
      { kind: "short", target: { entity_id: "k1", pin: "1" } } ] }];
    const store = useSimulationStore();
    store.caseId = "c1";
    expect(store.conditions[0]).toMatchObject({ reference: "K1", pin: "23" });
  });

  // ja: 故障のチップは、電線かどうか・参照記号・ピン番号を言語に依らない形で持つ
  it("fault chips carry the wire flag, reference and pin instead of translated text", () => {
    const doc = docWith(["w1"]);
    (doc.project!.sheets[0].entities as Record<string, unknown>).f1 = { kind: "symbol", id: "f1", symbol_id: "x", reference: "F1" };
    doc.project!.sim_cases = [{ id: "c1", name: "c", open_switches: [], overrides: {}, faults: [
      { kind: "short", target: { wire_id: "w1" } }, { kind: "short", target: { entity_id: "f1", pin: "2" } } ] }];
    const store = useSimulationStore();
    store.selectCase("c1");
    expect(store.conditions.map((c) => [c.wire, c.reference, c.pin])).toEqual([[true, undefined, undefined], [false, "F1", "2"]]);
  });

  // ja: 判定できなかった項目は警告ではなく「未評価」の件数に入る
  it("counts an unjudged finding as not evaluated instead of a warning", async () => {
    const store = useSimulationStore();
    const unchecked: SimFinding = { code: "sim.wire_unchecked", severity: "warning", reference: "W1", entity_ids: ["w1"], value: 0, limit: 0, message: "m" };
    vi.spyOn(ipc, "simulateOp").mockResolvedValue({ ...result, findings: [unchecked] });
    await store.run(null);
    expect(store.counts).toEqual({ error: 0, warning: 0, info: 0, unevaluated: 1 });
  });

  // ja: 計算した時刻を覚え、失敗すると消す
  it("remembers when the result was calculated and forgets it on failure", async () => {
    const store = useSimulationStore();
    const spy = vi.spyOn(ipc, "simulateOp").mockResolvedValue(result);
    await store.run(null);
    expect(store.ranAt).toBeInstanceOf(Date);
    spy.mockRejectedValue(new Error("x"));
    await store.run(null);
    expect(store.ranAt).toBeNull();
  });

  const docWithParts = (cases: unknown[] = []) => {
    const doc = docWith([]);
    const symbol = (id: string, reference: string) => ({ kind: "symbol", id, symbol_id: "x", reference });
    (doc.project!.sheets as unknown as { id: string; entities: Record<string, unknown> }[])[0].entities = { k1: symbol("k1", "K1"), sw: symbol("sw", "SW1") };
    doc.project!.sim_cases = cases as never;
    fakeExecute(doc);
    return doc;
  };
  const oneCase = (over: object = {}) => ({ id: "c1", name: "c", open_switches: [], operated: [], overrides: {}, faults: [], ...over });

  // ja: 条件のチップは、値の置き換え、操作した部品、開路にした部品、故障の順に並ぶ
  it("lists chips as overrides, operated devices, opened switches, then faults", () => {
    docWithParts([oneCase({ overrides: { K1: { v_min: "20" } }, operated: ["K1"], open_switches: ["SW1"], faults: [{ kind: "open", wire_id: "gone" }] })]);
    const store = useSimulationStore();
    store.selectCase("c1");
    expect(store.conditions.map((c) => [c.kind, c.label, c.key])).toEqual([
      ["set", "K1.v_min=20", "set:K1.v_min"],
      ["operate", "K1", "operate:K1"],
      ["open_switch", "SW1", "switch:SW1"],
      ["open", "", "open:0"],
    ]);
  });

  // ja: どのシートにも無い参照記号の操作と開路は「見つからない」印付きになる
  it("marks an operated or opened reference that no sheet has", () => {
    docWithParts([oneCase({ operated: ["K9"], open_switches: ["SW1"] })]);
    const store = useSimulationStore();
    store.selectCase("c1");
    expect(store.conditions.map((c) => c.missing)).toEqual([true, false]);
  });

  // ja: 操作の一覧が無い古いケースも読める
  it("reads an older case that has no operated list", () => {
    docWithParts([{ id: "c1", name: "c", open_switches: ["SW1"], overrides: {}, faults: [] }]);
    const store = useSimulationStore();
    store.selectCase("c1");
    expect(store.conditions.map((c) => c.kind)).toEqual(["open_switch"]);
  });

  // ja: 部品を操作した状態にすると同じ部品の開路は外れ、開路にすると操作は外れる
  it("keeps a device either operated or opened, never both", async () => {
    docWithParts();
    const store = useSimulationStore();
    await store.setOpenSwitch("SW1", true);
    await store.setOperated("SW1", true);
    expect([store.selectedCase?.operated, store.selectedCase?.open_switches]).toEqual([["SW1"], []]);
    await store.setOpenSwitch("SW1", true);
    expect([store.selectedCase?.operated, store.selectedCase?.open_switches]).toEqual([[], ["SW1"]]);
    await store.setOpenSwitch("SW1", false);
    expect(store.selectedCase?.open_switches).toEqual([]);
  });

  // ja: 同じ部品を2回操作しても1つだけ保存し、図面に無い参照記号も受け付ける
  it("stores a reference once and accepts one that is not on any sheet", async () => {
    docWithParts();
    const store = useSimulationStore();
    await store.setOperated("K9", true);
    await store.setOperated("K9", true);
    expect(store.selectedCase?.operated).toEqual(["K9"]);
  });

  // ja: 「操作 K1,K2」と「開路 SW1」の入力は、ケースの操作と開路に入る
  it("adds operated devices and opened switches from the condition input", async () => {
    docWithParts();
    const store = useSimulationStore();
    expect(await store.addCondition("操作 K1,K2")).toBe(true);
    expect(await store.addCondition("open SW1")).toBe(true);
    expect(store.selectedCase?.operated).toEqual(["K1", "K2"]);
    expect(store.selectedCase?.open_switches).toEqual(["SW1"]);
  });

  // ja: 操作と開路のチップは1つずつ外せ、まとめて外すと操作も消える
  it("removes operate and open chips one by one, and clearing removes operated devices too", async () => {
    docWithParts([oneCase({ operated: ["K1", "K2"], open_switches: ["SW1"] })]);
    const store = useSimulationStore();
    store.selectCase("c1");
    await store.removeCondition("operate:K1");
    await store.removeCondition("switch:SW1");
    expect([store.selectedCase?.operated, store.selectedCase?.open_switches]).toEqual([["K2"], []]);
    await store.clearConditions();
    expect(store.selectedCase?.operated).toEqual([]);
  });

  // ja: 新しいケースは、操作した部品が無い状態で作られる
  it("creates a new case with no operated devices", async () => {
    docWithParts();
    const store = useSimulationStore();
    await store.newCase();
    expect(store.selectedCase?.operated).toEqual([]);
  });
});
