// 復元のダイアログのキー入力とフォーカス。未保存の確認が上に出ている間は何もしない。

import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useUnsavedConfirmStore } from "../stores/unsavedConfirm";
import { modalKeyGuard, nextFocusIndex } from "./modalKeyGuard";

/** `setup`で呼ぶ。戻り値をダイアログの要素の`ref`にする。開くと最初の`.primary`へ移る。 */
export function useDialogKeys(isOpen: () => boolean, cancel: () => void) {
  const confirm = useUnsavedConfirmStore();
  const dialog = ref<HTMLElement | null>(null);
  const onKeyDown = modalKeyGuard({
    isOpen: () => isOpen() && confirm.name === null,
    cancel,
    moveFocus(backward) {
      const items = [
        ...(dialog.value?.querySelectorAll<HTMLElement>("button:enabled, input:enabled") ?? []),
      ];
      if (!items.length) return;
      const current = items.indexOf(document.activeElement as HTMLElement);
      items[nextFocusIndex(current, items.length, backward)].focus();
    },
  });
  if (typeof window !== "undefined") window.addEventListener("keydown", onKeyDown, true);
  onBeforeUnmount(() => window.removeEventListener("keydown", onKeyDown, true));
  watch(isOpen, async (open) => {
    if (!open) return;
    await nextTick();
    dialog.value?.querySelector<HTMLElement>(".primary")?.focus();
  });
  return dialog;
}

/** UNIX秒を「MM-DD HH:mm」にする。 */
export function shortDateTime(seconds: number): string {
  const d = new Date(seconds * 1000);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}
