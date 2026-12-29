// 図面の上に表示する計算値の吹き出し。
import { createPinia, setActivePinia } from "pinia";
import { effectScope } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("vue-i18n", async (original) => ({ ...(await original<object>()), useI18n: () => ({ t: (key: string) => key }) }));
import type { Project, SimOpResult } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSimulationStore } from "../stores/simulation";
import { useSimProbe } from "./useSimProbe";

const result = (amps: number) =>
  ({
    loads: [{ entity_id: "L1", kind: "component", amps, volts: [amps ? 24 : 0, 0], limit: null, ratio: null }],
    devices: [], net_voltages: [], findings: [],
  }) as unknown as SimOpResult;

function setup() {
  const doc = useDocumentStore();
  const L1 = {
    kind: "symbol", id: "L1", symbol_id: "lamp", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: "L1", value: "", attrs: {},
  };
  doc.project = {
    format_version: 1, name: "p", title_block: {},
    sheets: [{ id: "s1", name: "s1", kind: "schematic", entities: { L1 } }],
  } as unknown as Project;
  doc.activeSheetId = "s1";
  const sim = useSimulationStore();
  sim.$patch({ panelOpen: true });
  sim.result = result(0);
  return { sim, ...effectScope().run(() => useSimProbe((p) => (p.x < 100 ? "L1" : null)))! };
}

describe("simulation value callout", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 部品の上にマウスを置いたまま計算をやり直すと、吹き出しの値も新しい結果に変わる。
  it("shows the values of the new result when the simulation runs again under a resting pointer", () => {
    const { sim, probe, updateProbe } = setup();
    updateProbe({ x: 10, y: 10 });
    expect(probe.value?.text.amps).toBe("0.00 A");
    sim.result = result(0.02);
    expect(probe.value?.text.amps).toBe("0.02 A");
    expect(probe.value?.text.volts).toBe("24.00 / 0.00 V");
  });

  // ja: 何もない場所へマウスを動かすか、シミュレーションのパネルを閉じると、吹き出しは表示されない。
  it("hides the callout away from parts and when the simulation panel closes", () => {
    const { sim, probe, updateProbe, clearProbe } = setup();
    updateProbe({ x: 200, y: 10 });
    expect(probe.value).toBeNull();
    updateProbe({ x: 10, y: 10 });
    expect(probe.value?.name).toBe("L1");
    sim.panelOpen = false;
    expect(probe.value).toBeNull();
    sim.panelOpen = true;
    clearProbe();
    expect(probe.value).toBeNull();
  });

  // ja: マウスを置いたまま部品を削除すると、吹き出しは表示されない。
  it("hides the callout when the part under a resting pointer is deleted", () => {
    const { probe, updateProbe } = setup();
    updateProbe({ x: 10, y: 10 });
    expect(probe.value).not.toBeNull();
    delete useDocumentStore().project!.sheets[0].entities.L1;
    expect(probe.value).toBeNull();
  });
});
