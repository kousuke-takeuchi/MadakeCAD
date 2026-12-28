// 「電圧降下」の一覧の「電気の設定...」の仕様。
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createPinia, setActivePinia } from "pinia";
import { useElectricalSettingsStore } from "../stores/electricalSettings";
import { useUiStore } from "../stores/ui";
import { electricalSettingsOpener } from "./electricalSettingsDialog";

beforeEach(() => {
  vi.restoreAllMocks();
  setActivePinia(createPinia());
});

describe("link to the electrical settings", () => {
  // ja: リンクは「電気の設定」の画面を開く
  it("opens the electrical settings dialog", async () => {
    const open = vi.spyOn(useElectricalSettingsStore(), "openDialog").mockResolvedValue();
    const log = vi.spyOn(useUiStore(), "log");
    await electricalSettingsOpener()();
    expect(open).toHaveBeenCalledOnce();
    expect(log).not.toHaveBeenCalled();
  });

  // ja: 許容電流の表を読めなければ、記録欄にエラーを表示する
  it("reports an error when the reference table cannot be read", async () => {
    vi.spyOn(useElectricalSettingsStore(), "openDialog").mockRejectedValue(new Error("x"));
    const log = vi.spyOn(useUiStore(), "log");
    await expect(electricalSettingsOpener()()).resolves.toBeUndefined();
    expect(log).toHaveBeenCalledWith(expect.any(String), "error");
  });
});
