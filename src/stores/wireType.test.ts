// 現在の電線種別の保存の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useWireTypeStore, WIRE_TYPE_KEY } from "./wireType";

let saved: Map<string, string>;
const fresh = () => {
  setActivePinia(createPinia());
  return useWireTypeStore();
};

beforeEach(() => {
  saved = new Map();
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => saved.get(k) ?? null,
    setItem: (k: string, v: string) => void saved.set(k, v),
  });
});
afterEach(() => vi.unstubAllGlobals());

describe("current wire type", () => {
  // ja: 何も保存していないときは、赤の 0.75 sq で始まる
  it("starts with red 0.75 sq", () => {
    expect(fresh().$state).toEqual({ color: "red", sq: 0.75, recent: [] });
  });

  // ja: 選んだ線色と線径は、アプリを開き直しても残る
  it("keeps the chosen type for the next start", () => {
    fresh().choose({ color: "green", sq: 5.5 });
    expect(fresh().$state).toMatchObject({ color: "green", sq: 5.5 });
  });

  // ja: 壊れた保存内容は使わずに、既定値で始まる
  it("falls back to the default when the saved value is broken", () => {
    saved.set(WIRE_TYPE_KEY, "{broken");
    expect(fresh().color).toBe("red");
    saved.set(WIRE_TYPE_KEY, JSON.stringify({ color: "", sq: -1, recent: [1, { color: "red", sq: 2 }] }));
    expect(fresh().$state).toEqual({ color: "red", sq: 0.75, recent: [{ color: "red", sq: 2 }] });
  });

  // ja: 最近使った電線は新しい順に3件までで、同じ組み合わせは1件にまとめる
  it("remembers the last three types that were used, newest first", () => {
    const store = fresh();
    for (const sq of [0.5, 0.75, 1.25, 0.75, 2]) {
      store.choose({ sq });
      store.used();
    }
    expect(store.recent.map((r) => r.sq)).toEqual([2, 0.75, 1.25]);
  });

  // ja: 配線からの取得では日本語の色名を一覧の線色にそろえ、線径のない配線では線径を変えない
  it("normalises the colour name and keeps the size of a wire without one", () => {
    const store = fresh();
    store.takeFrom({ color: "青", sq: 0 });
    expect(store.$state).toMatchObject({ color: "blue", sq: 0.75 });
  });
});
