// デバイスナビゲータの「削除」: 全シートの要素を消すので、確認してから実行する
// (シートの削除と同じ`nativeDialogs.confirm`を使う)。

import { deviceDeleteIds } from "../canvas/deviceTree";
import { i18n } from "../i18n";
import type { DeviceNode } from "../ipc";
import { useDevicesStore } from "../stores/devices";
import { useToastsStore } from "../stores/toasts";
import { useUiStore } from "../stores/ui";
import { nativeDialogs } from "./nativeDialogs";

/** 確認して「はい」ならデバイスを削除する。削除したらtrue。失敗はトーストで伝える。 */
export async function confirmAndRemoveDevice(device: DeviceNode): Promise<boolean> {
  const t = i18n.global.t;
  const reference = device.reference;
  const text = t("devices.deleteConfirm", { reference, count: deviceDeleteIds(device).length });
  if (!(await nativeDialogs.confirm(text, { kind: "warning" }))) return false;
  let count: number;
  try {
    count = await useDevicesStore().deleteDevice(device);
  } catch (e) {
    useToastsStore().push({ kind: "err", title: t("toast.deviceDeleteFailed", { reference }), detail: String(e) });
    return false;
  }
  useUiStore().log(t("devices.deletedLog", { reference, count }));
  return true;
}
