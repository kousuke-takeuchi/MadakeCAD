// 設定ダイアログの失敗の文の仕様: 失敗した操作に合った文を表示する。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
import { i18n } from "../i18n";
import { defaultSettings, providerApi, settingsApi, useSettingsStore } from "../stores/settings";
import { settingsErrorText } from "./errorText";
import { useSettingsFailure } from "./settingsFailure";

describe("sentence for a failed settings operation", () => {
  const original = i18n.global.locale.value;
  const denied = new Error("io error: Permission denied (os error 13)");
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  /** 操作を実行した後に、ダイアログへ表示される文。 */
  async function shownAfter(run: (settings: ReturnType<typeof useSettingsStore>) => Promise<unknown>) {
    const settings = useSettingsStore();
    const failed = useSettingsFailure();
    await run(settings);
    return settingsErrorText(settings.error, failed.value);
  }

  // ja: 設定を読み込めないときは、設定を開き直すことを案内する
  it("suggests opening the settings again when they cannot be loaded", async () => {
    vi.spyOn(settingsApi, "get").mockRejectedValue(denied);
    expect(await shownAfter((s) => s.load())).toBe(
      "設定を読み込めませんでした。設定を閉じてから、もう一度開いてください。",
    );
  });

  // ja: 設定を保存できないときは、保存先の変更ではなく、もう一度実行することを案内する
  it("suggests trying again, not another location, when the settings cannot be saved", async () => {
    vi.spyOn(settingsApi, "set").mockRejectedValue(denied);
    expect(await shownAfter((s) => s.save({ language: "ja" }))).toBe(
      "設定を保存できませんでした。もう一度実行してください。",
    );
  });

  // ja: APIキーを保存できないときは、OSのキーチェーンに保存できなかったことを表示する
  it("names the OS keychain when the API key cannot be saved", async () => {
    vi.spyOn(providerApi, "setKey").mockRejectedValue(new Error("keychain error: locked"));
    expect(await shownAfter((s) => s.saveApiKey("test-key"))).toBe(
      "APIキーをOSのキーチェーンに保存できませんでした。キーチェーンのアクセス権を確認してください。",
    );
  });

  // ja: APIキーを削除できないときは、OSのキーチェーンから削除できなかったことを表示する
  it("names the OS keychain when the API key cannot be removed", async () => {
    vi.spyOn(providerApi, "clearKey").mockRejectedValue(new Error("keychain error: locked"));
    expect(await shownAfter((s) => s.clearApiKey())).toBe(
      "APIキーをOSのキーチェーンから削除できませんでした。キーチェーンのアクセス権を確認してください。",
    );
  });

  // ja: プロバイダの状態を読み込めないときは、設定を開き直すことを案内する
  it("suggests opening the settings again when the provider status cannot be read", async () => {
    vi.spyOn(providerApi, "status").mockRejectedValue(new Error("Link API 500: x"));
    expect(await shownAfter((s) => s.loadProviderStatus())).toBe(
      "プロバイダの状態を読み込めませんでした。設定を閉じてから、もう一度開いてください。",
    );
  });

  // ja: 設定の読み込みに失敗した後でプロバイダの状態を読み込めても、設定を読み込めなかったことを表示し続ける
  it("keeps the load failure when the provider status is read successfully afterwards", async () => {
    vi.spyOn(settingsApi, "get").mockRejectedValue(denied);
    vi.spyOn(providerApi, "status").mockResolvedValue({
      provider: "claude_cli",
      api_model: "",
      api_key_saved: false,
    });
    const text = await shownAfter(async (s) => {
      await s.load();
      await s.loadProviderStatus();
    });
    expect(text).toContain("設定を読み込めませんでした。");
  });

  // ja: 失敗の後で設定を保存できると、エラーの文は表示しない
  it("shows no error once the settings are saved after a failure", async () => {
    vi.spyOn(settingsApi, "set").mockRejectedValueOnce(denied).mockResolvedValueOnce(defaultSettings());
    const text = await shownAfter(async (s) => {
      await s.save({});
      await s.save({});
    });
    expect(text).toBe("");
  });
});
