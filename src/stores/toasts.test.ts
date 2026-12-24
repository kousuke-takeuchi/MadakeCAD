// トースト (作図領域の右下の通知) の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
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

  // ja: 1件のトーストに置く操作は2つまで
  it("keeps at most two actions per toast", () => {
    const toasts = useToastsStore();
    const action = { label: "x", run: () => {} };
    toasts.push({ kind: "err", title: "a", actions: [action, action, action] });
    expect(toasts.items[0].actions).toHaveLength(2);
  });
});
