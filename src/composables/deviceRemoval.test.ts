// デバイスの削除の仕様: 全シートの要素を消す前に、必ず確認する。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { i18n } from "../i18n";
import type { DeviceNode } from "../ipc";
import { useDevicesStore } from "../stores/devices";
import { useMessagesStore } from "../stores/messages";
import { useToastsStore } from "../stores/toasts";
import { confirmAndRemoveDevice } from "./deviceRemoval";
import { nativeDialogs } from "./nativeDialogs";

const fn = (sheet_id: string, entity_id: string) =>
  ({ sheet_id, entity_id }) as DeviceNode["functions"][number];
const relay = { reference: "K1", functions: [fn("s1", "e1"), fn("s2", "e2")] } as DeviceNode;

describe("removing a device from the device navigator", () => {
  const original = i18n.global.locale.value;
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

  // ja: 削除の前に、参照記号と削除する要素の件数、元に戻せることを示して確認する
  it("asks first, naming the designator, the number of elements and that it can be undone", async () => {
    const confirm = vi.spyOn(nativeDialogs, "confirm").mockResolvedValue(false);
    await confirmAndRemoveDevice(relay);
    const [text, look] = confirm.mock.calls[0];
    expect(text).toContain("K1");
    expect(text).toContain("2件");
    expect(text).toContain("元に戻せます");
    expect(look).toEqual({ kind: "warning" });
  });

  // ja: 確認で「はい」を選ぶと、デバイスを削除する
  it("removes the device when the question is confirmed", async () => {
    vi.spyOn(nativeDialogs, "confirm").mockResolvedValue(true);
    const remove = vi.spyOn(useDevicesStore(), "deleteDevice").mockResolvedValue(2);
    expect(await confirmAndRemoveDevice(relay)).toBe(true);
    expect(remove).toHaveBeenCalledWith(relay);
  });

  // ja: デバイスを削除すると、参照記号と削除した要素の件数をログに残す
  it("logs the designator and the number of removed elements after a removal", async () => {
    vi.spyOn(nativeDialogs, "confirm").mockResolvedValue(true);
    vi.spyOn(useDevicesStore(), "deleteDevice").mockResolvedValue(2);
    await confirmAndRemoveDevice(relay);
    expect(useMessagesStore().items.slice(-1)[0]?.text).toBe(
      "デバイス: K1 を図面から削除しました (2件。Cmd+Zで元に戻せます)",
    );
  });

  // ja: 削除に失敗すると、どのデバイスを削除できなかったかをトーストで伝え、削除のログは残さない
  it("tells which device could not be deleted when the removal fails", async () => {
    vi.spyOn(nativeDialogs, "confirm").mockResolvedValue(true);
    vi.spyOn(useDevicesStore(), "deleteDevice").mockRejectedValue(new Error("invalid command: e1"));
    expect(await confirmAndRemoveDevice(relay)).toBe(false);
    const toasts = useToastsStore().items;
    expect(toasts).toHaveLength(1);
    expect(toasts[0]).toMatchObject({ kind: "err", title: "K1 を削除できませんでした" });
    expect(useMessagesStore().items.some((m) => m.text.includes("削除しました"))).toBe(false);
  });

  // ja: 確認でキャンセルすると、何も削除しない
  it("removes nothing when the question is cancelled", async () => {
    vi.spyOn(nativeDialogs, "confirm").mockResolvedValue(false);
    const remove = vi.spyOn(useDevicesStore(), "deleteDevice").mockResolvedValue(2);
    expect(await confirmAndRemoveDevice(relay)).toBe(false);
    expect(remove).not.toHaveBeenCalled();
  });
});
