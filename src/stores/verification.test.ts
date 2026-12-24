import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Diagnostic } from "../ipc";
import { useVerificationStore } from "./verification";

const diag = (severity: Diagnostic["severity"], code: string): Diagnostic => ({
  severity,
  code,
  message: "m",
  sheet_id: "s1",
  entity_ids: ["e1"],
});

describe("verification store", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: runで診断を取得してパネルを開き、severity別に件数を数える
  it("run fetches diagnostics, opens the panel, and counts by severity", async () => {
    const store = useVerificationStore();
    vi.spyOn(ipc, "verify").mockResolvedValue([
      diag("error", "erc.duplicate_reference"),
      diag("warning", "erc.unconnected_pin"),
      diag("warning", "elec.voltage_drop"),
      diag("info", "elec.no_current_attr"),
    ]);
    await store.run("s1");
    expect(store.panelOpen).toBe(true);
    expect(store.diagnostics).toHaveLength(4);
    expect(store.counts).toEqual({ error: 1, warning: 2, info: 1 });
  });

  // ja: 知らない重さの指摘は「情報」の件数に入る
  it("counts a finding of unknown severity under info", async () => {
    const store = useVerificationStore();
    const odd = diag("not_evaluated" as Diagnostic["severity"], "erc.brand_new");
    vi.spyOn(ipc, "verify").mockResolvedValue([diag("info", "elec.no_current_attr"), odd]);
    await store.run(null);
    expect(store.counts).toEqual({ error: 0, warning: 0, info: 2 });
  });

  // ja: closeはパネルを閉じるが診断は保持する
  it("close hides the panel but keeps the diagnostics", async () => {
    const store = useVerificationStore();
    vi.spyOn(ipc, "verify").mockResolvedValue([diag("error", "x")]);
    await store.run(null);
    store.close();
    expect(store.panelOpen).toBe(false);
    expect(store.diagnostics).toHaveLength(1);
  });

  // ja: 取得失敗時はrunningが戻り、診断は空のまま
  it("a failed run resets the running flag and leaves diagnostics empty", async () => {
    const store = useVerificationStore();
    vi.spyOn(ipc, "verify").mockRejectedValue(new Error("down"));
    await expect(store.run(null)).rejects.toThrow("down");
    expect(store.running).toBe(false);
    expect(store.diagnostics).toHaveLength(0);
  });
});
