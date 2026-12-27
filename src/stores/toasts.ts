// 作図領域の右下に重ねるトースト。失敗は閉じるまで残し、成功と情報は自動で消える。

import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { i18n } from "../i18n";
import { useMessagesStore } from "./messages";
import type { Severity } from "./severity";
import { useUiStore } from "./ui";

export type ToastKind = "err" | "warn" | "ok" | "info";

/** トースト内のリンク風の操作。実行するとトーストは閉じる。 */
export interface ToastAction {
  label: string;
  run: () => void;
}

export interface ToastInput {
  kind: ToastKind;
  title: string;
  body?: string;
  actions?: ToastAction[];
  /** 元のエラー文字列。トーストには出さず、メッセージの一覧に残す。 */
  detail?: string;
  /** falseなら一覧に行を追加しない (同じ出来事を呼び出し側が記録しているとき)。 */
  record?: boolean;
}

export interface Toast extends ToastInput {
  id: number;
  actions: ToastAction[];
}

/** 成功と情報が消えるまでの時間。 */
export const TOAST_TIMEOUT_MS = 5000;
/** 同時に表示する件数の上限。 */
export const TOAST_LIMIT = 4;
/** 1件に置ける操作の上限。 */
export const TOAST_ACTION_LIMIT = 2;

const SEVERITY_OF: Record<ToastKind, Severity> = { err: "error", warn: "warning", ok: "info", info: "info" };

export const useToastsStore = defineStore("toasts", () => {
  const items = ref<Toast[]>([]);
  const timers = new Map<number, ReturnType<typeof setTimeout>>();
  let nextId = 1;

  /** 表示するトースト (新しい順に上限まで。並びは古い順で、最新が下)。 */
  const visible = computed(() => items.value.slice(-TOAST_LIMIT));

  function dismiss(id: number) {
    clearTimeout(timers.get(id));
    timers.delete(id);
    items.value = items.value.filter((t) => t.id !== id);
  }

  /** トーストを追加する。同じ種類・題・本文のものがあれば、増やさずに最新の位置へ移す。 */
  function push(input: ToastInput): number {
    const same = items.value.find(
      (t) => t.kind === input.kind && t.title === input.title && t.body === input.body,
    );
    if (same) dismiss(same.id);
    const id = nextId++;
    const actions = (input.actions ?? []).slice(0, TOAST_ACTION_LIMIT);
    if (input.kind === "err" && actions.length < TOAST_ACTION_LIMIT) {
      actions.push({ label: i18n.global.t("messages.show"), run: () => useMessagesStore().open() });
    }
    items.value.push({ ...input, id, actions });
    if (input.record !== false) {
      const { title, body } = input;
      // 文の終わりの句点は、つなぐ側の句点と重ねない
      const sentence = title.replace(/([^.])[。.]$/, "$1");
      const line = body ? i18n.global.t("messages.toastText", { title: sentence, body }) : title;
      useUiStore().log(line, SEVERITY_OF[input.kind], input.detail);
    }
    if (input.kind === "ok" || input.kind === "info") {
      timers.set(id, setTimeout(() => dismiss(id), TOAST_TIMEOUT_MS));
    }
    return id;
  }

  return { items, visible, push, dismiss };
});
