import { createPinia, setActivePinia } from "pinia";
import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import { i18n, setLocale } from "../i18n";
import { ipc, type SimOpResult, type VerifyReport } from "../ipc";
import { useSimulationStore } from "../stores/simulation";
import { useTerminalsStore } from "../stores/terminals";
import { useVerificationStore } from "../stores/verification";
import { installRelocalize } from "./relocalize";

/** 答えを好きな順に返せる呼び出し。 */
function pending<T>() {
  const calls: { language: string; resolve: (value: T) => void; reject: (reason: unknown) => void }[] = [];
  const ask = () => new Promise<T>((resolve, reject) => void calls.push({ language: String(i18n.global.locale.value), resolve, reject }));
  return { calls, ask };
}
const flush = () => new Promise((resolve) => setTimeout(resolve));
const report = (assumption: string): VerifyReport => ({ revision: 0, diagnostics: [], solve: { state: "solved" }, assumptions: [assumption] });
const solved: SimOpResult = { voltage: 24, nets: [], components: [], warnings: [] };

/** 言語の変化を見る状態にして始める。 */
function installed() {
  setLocale("ja");
  const pinia = createPinia();
  setActivePinia(pinia);
  return installRelocalize(pinia);
}

describe("installRelocalize", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    setLocale("ja");
  });

  // ja: 表示言語を変えると、出ている検証結果とシミュレーション結果を図面の編集なしで受け取り直す
  it("asks again for the shown verification and simulation results when the display language changes", async () => {
    setLocale("ja");
    const pinia = createPinia();
    setActivePinia(pinia);
    const verification = useVerificationStore();
    const simulation = useSimulationStore();
    verification.$patch({ solve: { state: "solved" }, sheetId: null, panelOpen: false });
    simulation.$patch({ error: "x", panelOpen: false });
    const verify = vi.spyOn(verification, "run").mockResolvedValue(true);
    const simulate = vi.spyOn(simulation, "run").mockResolvedValue();
    const stop = installRelocalize(pinia);

    setLocale("en");
    await nextTick();

    expect(verify).toHaveBeenCalledWith(null, false);
    expect(simulate).toHaveBeenCalledTimes(1);
    stop();
  });

  // ja: 検証の実行中に表示言語を変えると、始めた範囲のまま新しい言語の結果を表示する
  it("shows a verification that was running when the language changed in the new language, for the range it was started for", async () => {
    const stop = installed();
    const verification = useVerificationStore();
    verification.$patch({ solve: { state: "solved" }, sheetId: null });
    const { calls, ask } = pending<VerifyReport>();
    const verify = vi.spyOn(ipc, "verifyReport").mockImplementation(ask);
    const run = verification.run("s1");

    setLocale("en");
    await nextTick();
    expect(verify).toHaveBeenCalledTimes(1);
    calls[0].resolve(report("前提"));
    await flush();
    calls[1].resolve(report("Assumption"));

    expect(await run).toBe(true);
    expect(calls.map((c) => c.language)).toEqual(["ja", "en"]);
    expect(verify).toHaveBeenLastCalledWith("s1");
    expect(verification.assumptions).toEqual(["Assumption"]);
    expect(verification.sheetId).toBe("s1");
    stop();
  });

  // ja: 言語の変更による受け取り直しの間に閉じたパネルは、閉じたままにする
  it("keeps panels closed that were closed while the results were being asked for again", async () => {
    const stop = installed();
    const verification = useVerificationStore();
    const simulation = useSimulationStore();
    verification.$patch({ solve: { state: "solved" }, panelOpen: true });
    simulation.$patch({ result: solved, panelOpen: true, tab: "ratings" });
    const verify = pending<VerifyReport>();
    const simulate = pending<SimOpResult>();
    vi.spyOn(ipc, "verifyReport").mockImplementation(verify.ask);
    vi.spyOn(ipc, "simulateOp").mockImplementation(simulate.ask);

    setLocale("en");
    await nextTick();
    verification.panelOpen = false;
    simulation.panelOpen = false;
    verify.calls[0].resolve(report("Assumption"));
    simulate.calls[0].resolve(solved);
    await flush();

    expect([verification.panelOpen, simulation.panelOpen]).toEqual([false, false]);
    expect([verification.running, simulation.running]).toEqual([false, false]);
    stop();
  });

  // ja: 実行中の回路計算は1回だけ新しい言語で受け取り直し、重ねて始めない
  it("asks once more for a running simulation instead of starting another run beside it", async () => {
    const stop = installed();
    const simulation = useSimulationStore();
    simulation.$patch({ result: solved });
    const { calls, ask } = pending<SimOpResult>();
    vi.spyOn(ipc, "simulateOp").mockImplementation(ask);
    const run = simulation.run(null);

    setLocale("en");
    await nextTick();
    expect(calls).toHaveLength(1);
    calls[0].reject("日本語のエラー");
    await flush();
    calls[1].resolve({ ...solved, voltage: 12 });
    await run;

    expect(calls).toHaveLength(2);
    expect(simulation.result?.voltage).toBe(12);
    expect(simulation.error).toBeNull();
    expect(simulation.panelOpen).toBe(true);
    stop();
  });

  // ja: 文章が同じ英語のままの言語どうし (英語から中国語など) の変更では、受け取り直さない
  it("does not ask again between two languages that both show the English text", async () => {
    const stop = installed();
    setLocale("en");
    await nextTick();
    const verification = useVerificationStore();
    verification.$patch({ solve: { state: "solved" } });
    const verify = vi.spyOn(ipc, "verifyReport").mockResolvedValue(report("Assumption"));

    setLocale("zh");
    await nextTick();
    expect(verify).not.toHaveBeenCalled();
    stop();
  });

  // ja: 端子台のチャートを受け取り直せないときは、理由をエディタに表示する
  it("shows the reason in the terminal strip editor when its chart cannot be read again", async () => {
    const stop = installed();
    const terminals = useTerminalsStore();
    terminals.$patch({ entityId: "tb1", chart: { rows: [] } as never });
    vi.spyOn(ipc, "getTerminalChart").mockRejectedValue("not found");

    setLocale("en");
    await nextTick();
    await flush();
    expect(terminals.error).toBe("not found");
    stop();
  });
});
