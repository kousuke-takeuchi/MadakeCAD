// トースト (作図領域の右下の通知) の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { i18n } from "../i18n";
import { useMessagesStore } from "./messages";
import { TOAST_LIMIT, TOAST_TIMEOUT_MS, useToastsStore } from "./toasts";

describe("toasts", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    setActivePinia(createPinia());
  });
  afterEach(() => vi.useRealTimers());

  // ja: 追加したトーストは、古い順に並び、最新が下に来る
  it("lists toasts oldest first so that the newest is at the bottom", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "a" });
    toasts.push({ kind: "err", title: "b" });
    expect(toasts.visible.map((t) => t.title)).toEqual(["a", "b"]);
  });

  // ja: 見出しが句点で終わるトーストも、ステータスバーでは句点を1つだけにして本文とつなぐ
  it("joins a heading that ends with a full stop and its text with one full stop in the log", () => {
    const original = i18n.global.locale.value;
    i18n.global.locale.value = "ja";
    useToastsStore().push({ kind: "ok", title: "追加しました。", body: "線番は未採番です。" });
    i18n.global.locale.value = original;
    expect(useMessagesStore().items[0].text).toBe("追加しました。線番は未採番です。");
  });

  // ja: 成功と情報のトーストは5秒で消える
  it("removes success and information toasts after five seconds", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "ok", title: "a" });
    toasts.push({ kind: "info", title: "b" });
    vi.advanceTimersByTime(TOAST_TIMEOUT_MS - 1);
    expect(toasts.items).toHaveLength(2);
    vi.advanceTimersByTime(1);
    expect(toasts.items).toHaveLength(0);
  });

  // ja: エラーと警告のトーストは、閉じるまで残る
  it("keeps error and warning toasts until they are closed", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "a" });
    toasts.push({ kind: "warn", title: "b" });
    vi.advanceTimersByTime(TOAST_TIMEOUT_MS * 10);
    expect(toasts.items).toHaveLength(2);
  });

  // ja: 同時に表示するのは新しいほうから4件まで
  it("shows at most the four newest toasts", () => {
    const toasts = useToastsStore();
    for (let i = 1; i <= TOAST_LIMIT + 1; i++) toasts.push({ kind: "err", title: String(i) });
    expect(toasts.visible.map((t) => t.title)).toEqual(["2", "3", "4", "5"]);
  });

  // ja: 表示中のトーストを閉じると、隠れていた古いトーストが表示される
  it("reveals an older toast when a shown one is closed", () => {
    const toasts = useToastsStore();
    const ids = [1, 2, 3, 4, 5].map((i) => toasts.push({ kind: "err", title: String(i) }));
    toasts.dismiss(ids[4]);
    expect(toasts.visible.map((t) => t.title)).toEqual(["1", "2", "3", "4"]);
  });

  // ja: 閉じたトーストは一覧から消える
  it("removes a toast when it is dismissed", () => {
    const toasts = useToastsStore();
    const id = toasts.push({ kind: "err", title: "a" });
    toasts.dismiss(id);
    expect(toasts.items).toHaveLength(0);
  });

  // ja: 同じ種類、題、本文のトーストは増やさず、最新の位置へ移す
  it("moves a repeated toast to the newest position instead of adding another", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "a", body: "x" });
    toasts.push({ kind: "err", title: "b" });
    toasts.push({ kind: "err", title: "a", body: "x" });
    expect(toasts.items.map((t) => t.title)).toEqual(["b", "a"]);
  });

  // ja: 本文が違うトーストは、題が同じでも別々に表示する
  it("keeps toasts apart when only the title is the same", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "a", body: "x" });
    toasts.push({ kind: "err", title: "a", body: "y" });
    expect(toasts.items).toHaveLength(2);
  });

  // ja: 同じ成功のトーストをもう一度追加すると、消えるまでの5秒を数え直す
  it("restarts the five seconds when a success toast is repeated", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "ok", title: "a" });
    vi.advanceTimersByTime(TOAST_TIMEOUT_MS - 1);
    toasts.push({ kind: "ok", title: "a" });
    vi.advanceTimersByTime(TOAST_TIMEOUT_MS - 1);
    expect(toasts.items).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(toasts.items).toHaveLength(0);
  });

  // ja: 1件のトーストに置く操作は2つまで
  it("keeps at most two actions per toast", () => {
    const toasts = useToastsStore();
    const action = { label: "x", run: () => {} };
    toasts.push({ kind: "err", title: "a", actions: [action, action, action] });
    expect(toasts.items[0].actions).toHaveLength(2);
  });
});
