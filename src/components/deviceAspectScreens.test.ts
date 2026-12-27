// 機能 (=) と位置 (+) の行、複数選択の欄、参照記号の形式のダイアログの表示 (画面36)。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { type Component, createSSRApp, effectScope, nextTick } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import type { Entity, Project } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useTagStyleStore } from "../stores/tagStyle";
import DeviceAspectRows from "./DeviceAspectRows.vue";
import MultiDeviceAspects from "./MultiDeviceAspects.vue";
import { useMultiAspects } from "./multiAspects";
import { resetModals } from "./modalRegistry";
import TagStyleDialog from "./TagStyleDialog.vue";

let pinia: Pinia;
const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});
beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  resetModals();
});

const render = async (component: Component, props: Record<string, unknown> = {}) =>
  (await renderToString(createSSRApp(component, props).use(pinia).use(i18n))).replace(/ data-v-[0-9a-f]+/g, "");
const words = (html: string) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();

type Sym = Extract<Entity, { kind: "symbol" }>;
const sym = (id: string, device: string) =>
  ({ kind: "symbol", id, symbol_id: "relay_coil", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: "K1", value: "", attrs: {}, device }) as unknown as Sym;

function load(first: string, second: string, tag_style: "plain" | "aspects" = "plain") {
  const doc = useDocumentStore();
  const dev = (id: string, location: string) => ({ id, kind: "relay", tag: { location, product: "K1" } });
  const project = {
    name: "p",
    tag_style,
    devices: { a: dev("a", first), b: dev("b", second) },
    sheets: [{ id: "s", name: "1", entities: { s1: sym("s1", "a"), s2: sym("s2", "b") } }],
  };
  doc.project = project as unknown as Project;
  doc.activeSheetId = "s";
  return doc;
}

const rows = (location: string, functionName = "") =>
  render(DeviceAspectRows, { entity: sym("s1", "a"), reference: "K1", scope: "all", functionName, location });

describe("function and location rows", () => {
  // ja: 参照記号だけの形式で同じ参照記号の部品があると、図面の表示とともに、区別できないことと対処を警告する
  it("warns in the plain style that another part cannot be told apart", async () => {
    load("MP1", "MP2");
    const text = words(await rows("MP1"));
    expect(text).toContain("機能 (=)");
    expect(text).toContain("位置 (+)");
    expect(text).toContain("図面の表示 K1 図面では、+MP2 の K1 と区別できません。形式を「機能と位置を付ける」に変更してください。");
    expect(text).not.toContain("機能と位置は図面に表示していません");
  });

  // ja: 機能と位置を付ける形式では図面の表示に位置が付き、警告も案内も表示しない
  it("shows the full name without a warning in the style with function and location", async () => {
    load("MP1", "MP2", "aspects");
    const text = words(await rows("MP1"));
    expect(text).toMatch(/図面の表示 \+MP1-K1$/);
  });

  // ja: ほかの部品と同じ名前になる位置と、使用できない文字は、適用する前にエラーで知らせる
  it("reports a used name and a forbidden sign before applying", async () => {
    load("MP1", "MP2");
    expect(words(await rows("MP2"))).toContain("+MP2-K1 は別のデバイスで使用しています。別の参照記号か位置を入力してください。");
    expect(words(await rows("MP1", "A+1"))).toContain("機能に使用できない文字があります。=、+、- を除いて入力してください。");
  });
});

describe("function and location of several parts", () => {
  // ja: 複数の部品を選ぶと、値が違う欄は「複数の値」と表示し、同じ値の欄はその値を入れ、入力前は適用できない
  it("marks mixed values, fills common ones and waits for an entry", async () => {
    const doc = load("MP1", "MP2");
    doc.selection = new Set(["s1", "s2"]);
    let html = await render(MultiDeviceAspects);
    expect(html.match(/placeholder="([^"]*)"/g)).toEqual(['placeholder="なし"', 'placeholder="複数の値"']);
    expect(html).toMatch(/<button[^>]* disabled[^>]*>適用<\/button>/);
    expect(words(html)).toContain("入力した欄だけを、選択した 2 個に適用します。");
    load("MP1", "MP1");
    html = await render(MultiDeviceAspects);
    expect(html).toContain('value="MP1"');
  });
});

describe("fields of several parts after an edit", () => {
  // ja: 適用や元に戻す操作で図面の値が変わると、選択したままでも欄の値が図面の値に変わる
  it("follows the drawing while the selection stays", async () => {
    const doc = load("", "");
    doc.selection = new Set(["s1", "s2"]);
    const scope = effectScope();
    const fields = scope.run(() => useMultiAspects(doc))!;
    fields.location.value = "MP1";
    load("MP1", "MP1");
    await nextTick();
    expect(fields.location.value).toBe("MP1");
    load("", "");
    await nextTick();
    expect(fields.location.value).toBe("");
    scope.stop();
  });
});

describe("tag style dialog screen", () => {
  // ja: 区別できない部品があるときに「参照記号だけ」を選ぶと、組と対処を示し、保存できない
  it("names the parts that block the plain style and disables saving", async () => {
    load("MP1", "MP2", "aspects");
    const store = useTagStyleStore();
    store.openDialog();
    let html = await render(TagStyleDialog);
    expect(words(html)).toContain("=A1+FD1-M1");
    expect(html).toMatch(/<button[^>]* disabled[^>]*>保存<\/button>/);
    store.style = "plain";
    html = await render(TagStyleDialog);
    expect(words(html)).toContain(
      "参照記号だけでは区別できない部品が 1 組あります (+MP1-K1 と +MP2-K1)。参照記号を変更してから、形式を変更してください。",
    );
    expect(html).toMatch(/<button[^>]* disabled[^>]*>保存<\/button>/);
  });
});
