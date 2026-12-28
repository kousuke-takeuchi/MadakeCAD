// 電気の設定のダイアログの仕様テスト (画面42)。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type ElectricalSettings, type Project } from "../ipc";
import { useDocumentStore } from "./document";
import { useElectricalSettingsStore } from "./electricalSettings";
import { useSimulationStore } from "./simulation";
import { useVerificationStore } from "./verification";

const defaults: ElectricalSettings = { ampacity_table: "pvc_60c", reduction_factor: 1, voltage_drop_percent: 3, default_source_voltage: 24 };

async function openWith(electrical?: ElectricalSettings) {
  useDocumentStore().project = { sheets: [], ...(electrical ? { electrical } : {}) } as unknown as Project;
  vi.spyOn(ipc, "electricalReference").mockResolvedValue({ ampacity: [{ sq: 1, amps: 1 }], defaults });
  const store = useElectricalSettingsStore();
  await store.openDialog();
  return store;
}

function spyCommands(): Command[] {
  const sent: Command[] = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
  return sent;
}

describe("electrical settings dialog store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: 設定を持たないプロジェクトは、コアから読んだ初期値で開き、適用も初期値に戻すもできない
  it("opens with the defaults from the core and nothing to apply", async () => {
    const store = await openWith();
    expect(store.draft).toEqual({ reduction: "1", drop: "3", voltage: "24" });
    expect(store.canApply).toBe(false);
    expect(store.canReset).toBe(false);
  });

  // ja: 適用すると3つの値を設定するコマンドを1回だけ送って閉じる
  it("sends one command and closes on apply", async () => {
    const sent = spyCommands();
    const store = await openWith();
    store.update("reduction", "0.7");
    store.update("drop", " 2.5 ");
    expect(await store.apply()).toBe(true);
    expect(sent).toEqual([{ type: "set_electrical_settings", settings: { ...defaults, reduction_factor: 0.7, voltage_drop_percent: 2.5 } }]);
    expect(store.open).toBe(false);
  });

  // ja: 範囲の外の値と空欄は誤りになり、適用できない
  it("rejects values out of range and empty fields", async () => {
    const sent = spyCommands();
    const store = await openWith();
    store.update("reduction", "1.2");
    store.update("drop", "0");
    store.update("voltage", "");
    expect(store.invalid).toEqual(["reduction", "drop", "voltage"]);
    expect(await store.apply()).toBe(false);
    expect(sent).toEqual([]);
  });

  // ja: 範囲の端の値 (低減係数1、限度100) は受け付ける
  it("accepts the values at the edge of the range", async () => {
    const store = await openWith({ ...defaults, reduction_factor: 0.5 });
    store.update("reduction", "1");
    store.update("drop", "100");
    expect(store.invalid).toEqual([]);
    expect(store.canApply).toBe(true);
  });

  // ja: 初期値に戻すと下書きだけを初期値にし、適用するまで保存しない
  it("restores the defaults in the draft only", async () => {
    const sent = spyCommands();
    const store = await openWith({ ...defaults, reduction_factor: 0.7 });
    expect(store.canReset).toBe(true);
    store.reset();
    expect(store.draft.reduction).toBe("1");
    expect(sent).toEqual([]);
    expect(store.canApply).toBe(true);
  });

  // ja: 開いている間にほかの操作で設定が変わると知らせ、適用するとこの画面の値で置き換える
  it("notices a change made elsewhere and replaces it on apply", async () => {
    const sent = spyCommands();
    const store = await openWith();
    useDocumentStore().project!.electrical = { ...defaults, voltage_drop_percent: 5 };
    expect(store.outdated).toBe(true);
    expect(store.canApply).toBe(true);
    await store.apply();
    expect(sent).toEqual([{ type: "set_electrical_settings", settings: defaults }]);
  });

  // ja: 表の値を読めないときは、ダイアログを開かない
  it("does not open when the reference values cannot be read", async () => {
    vi.spyOn(ipc, "electricalReference").mockRejectedValue(new Error("offline"));
    const store = useElectricalSettingsStore();
    await expect(store.openDialog()).rejects.toThrow("offline");
    expect(store.open).toBe(false);
  });

  // ja: 適用に失敗したら、画面を開いたまま理由を表示し、入力した値を残す
  it("stays open with the reason when applying fails", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("offline"));
    const store = await openWith();
    store.update("reduction", "0.7");
    expect(await store.apply()).toBe(false);
    expect([store.open, store.draft.reduction, store.canApply]).toEqual([true, "0.7", true]);
    expect(store.saveError).toBeTruthy();
  });

  // ja: 適用の処理中はキャンセルできず、適用できたら画面が閉じる
  it("cannot be cancelled while the settings are being applied", async () => {
    let finish = () => {};
    vi.spyOn(ipc, "executeCommand").mockImplementation(
      () => new Promise((resolve) => (finish = () => resolve({ revision: 1, ops: [] }))),
    );
    const store = await openWith();
    store.update("reduction", "0.7");
    const applying = store.apply();
    store.cancel();
    expect(store.open).toBe(true);
    finish();
    expect(await applying).toBe(true);
    expect(store.open).toBe(false);
  });

  // ja: 適用すると、前の検証結果とシミュレーションの結果は古い結果になる
  it("makes earlier verification and simulation results out of date", async () => {
    vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => ({
      revision: 8,
      ops: command.type === "set_electrical_settings" ? [{ op: "electrical_settings_changed", settings: command.settings }] : [],
    }));
    const store = await openWith();
    useDocumentStore().revision = 7;
    const verification = useVerificationStore();
    const simulation = useSimulationStore();
    verification.$patch({ solve: { state: "solved" } as never, resultRevision: 7 });
    simulation.$patch({ result: {} as never, resultRevision: 7 });
    expect([verification.stale, simulation.stale]).toEqual([false, false]);
    store.update("reduction", "0.7");
    await store.apply();
    expect(useDocumentStore().project?.electrical?.reduction_factor).toBe(0.7);
    expect([verification.stale, simulation.stale]).toEqual([true, true]);
  });
});
