import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../ipc";
import { useDocumentStore } from "./document";
import { useTagStyleStore } from "./tagStyle";

function load(tag_style: "plain" | "aspects", locations: [string, string]) {
  const doc = useDocumentStore();
  const device = (id: string, location: string) => ({ id, kind: "relay", tag: { location, product: "K1" } });
  const sym = (id: string, dev: string) => ({ kind: "symbol", id, reference: "K1", device: dev, attrs: {} });
  doc.project = {
    name: "p",
    tag_style,
    devices: { a: device("a", locations[0]), b: device("b", locations[1]) },
    sheets: [{ id: "s", entities: { s1: sym("s1", "a"), s2: sym("s2", "b") } }],
  } as unknown as Project;
  doc.execute = vi.fn().mockResolvedValue(undefined);
  return doc;
}

describe("tag style dialog", () => {
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 開いた直後は保存できず、形式か接頭文字を変えると1回のコマンドで保存する
  it("saves the chosen style and prefix set in one command only when changed", async () => {
    const doc = load("plain", ["", ""]);
    const store = useTagStyleStore();
    store.openDialog();
    expect([store.style, store.prefixSet, store.canSave]).toEqual(["plain", "standard", false]);
    store.prefixSet = "japanese";
    expect(store.canSave).toBe(true);
    await store.save();
    expect(doc.execute).toHaveBeenCalledWith({ type: "set_tag_style", style: "plain", prefix_set: "japanese" });
    expect(store.open).toBe(false);
  });

  // ja: 参照記号だけでは区別できないデバイスがあると、参照記号だけへの変更は保存できず、組を知らせる
  it("refuses going back to the reference alone while devices cannot be told apart", () => {
    load("aspects", ["MP1", "MP2"]);
    const store = useTagStyleStore();
    store.openDialog();
    expect(store.conflicts).toEqual([]);
    store.style = "plain";
    expect(store.conflicts).toEqual([["+MP1-K1", "+MP2-K1"]]);
    expect(store.canSave).toBe(false);
  });

  // ja: エンジンが保存を断ったときは、開いたまま理由を表示する
  it("stays open with the message when the engine refuses", async () => {
    const doc = load("plain", ["", ""]);
    doc.execute = vi.fn().mockRejectedValue("だめ");
    const store = useTagStyleStore();
    store.openDialog();
    store.style = "aspects";
    await store.save();
    expect([store.open, store.error]).toEqual([true, "だめ"]);
  });
});
