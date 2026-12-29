import { createPinia, setActivePinia } from "pinia";
import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import { setLocale } from "../i18n";
import { useSimulationStore } from "../stores/simulation";
import { useVerificationStore } from "../stores/verification";
import { installRelocalize } from "./relocalize";

describe("installRelocalize", () => {
  afterEach(() => setLocale("ja"));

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

    expect(verify).toHaveBeenCalledWith(null);
    expect(simulate).toHaveBeenCalledTimes(1);
    stop();
  });
});
