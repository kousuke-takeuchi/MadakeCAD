// 作図領域の入力欄と「文字」のプロパティの、入力中の動作の仕様テスト。
// 画面には表示せず、部品の処理をそのまま動かす。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createRenderer, nextTick, proxyRefs, shallowReactive, h, ssrContextKey, type Component } from "vue";
import { i18n } from "../i18n";
import { ipc, type Command, type Entity, type Patch, type Project, type Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useTextEntryStore } from "../stores/textEntry";
import { useUiStore } from "../stores/ui";
import CanvasTextEntry from "./CanvasTextEntry.vue";
import PropertiesPanel from "./PropertiesPanel.vue";
import TextProperties from "./TextProperties.vue";

type Text = Extract<Entity, { kind: "text" }>;
const text: Text = { kind: "text", id: "t1", at: { x: 0, y: 0 }, text: "前", height: 3.5, rotation: 0 };

/** 要素を作らない描画先。部品の処理、監視、終了の処理だけを動かす。 */
const { createApp } = createRenderer<object, object>({
  insert: () => {}, remove: () => {}, createElement: () => ({}), createText: () => ({}), createComment: () => ({}),
  setText: () => {}, setElementText: () => {}, parentNode: () => null, nextSibling: () => null, patchProp: () => {},
});

let pinia: Pinia;
let unmounts: (() => void)[];

function mount<S>(component: Component, props: Record<string, unknown> = {}) {
  let state!: S;
  const inner = component as { setup: (p: unknown, ctx: unknown) => object };
  const bare = {
    ...inner,
    setup(p: unknown, ctx: unknown) {
      state = proxyRefs(inner.setup(p, ctx)) as S;
      return () => null;
    },
  } as Component;
  const live = shallowReactive(props);
  const app = createApp({ render: () => h(bare, { ...live }) });
  app.use(pinia).use(i18n);
  app.provide("controller", { vp: { toScreen: (p: object) => ({ ...p }) }, viewSize: { w: 800, h: 600 } });
  app.provide(ssrContextKey, {});
  app.mount({});
  const unmount = () => app.unmount();
  unmounts.push(unmount);
  return { state, props: live, unmount };
}

let sent: Command[];

beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  vi.restoreAllMocks();
  unmounts = [];
  sent = [];
  const doc = useDocumentStore();
  doc.project = { sheets: [{ id: "s1", entities: { t1: text } } as unknown as Sheet] } as unknown as Project;
  doc.activeSheetId = "s1";
  let revision = 0;
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    const { entity } = command as Extract<Command, { type: "update_entity" }>;
    return { revision: ++revision, ops: [{ op: "entity_upserted", sheet_id: "s1", entity }] } as Patch;
  });
});
afterEach(() => unmounts.forEach((f) => f()));

interface TextState {
  draft: { text: string; height: string };
  apply(patch: Partial<Text>): Promise<void>;
  applyInputs(): Promise<void>;
}
const textPanel = (entity: Text = text) => mount<TextState>(TextProperties, { sheetId: "s1", entity });

describe("text properties while editing", () => {
  // ja: 文字の内容が図面に反映されても、入力中の文字高は残る
  it("keeps a half-typed height when the text changes on the drawing", async () => {
    const { state, props } = textPanel();
    state.draft.height = "7";
    props.entity = { ...text, text: "後" };
    await nextTick();
    expect(state.draft).toEqual({ text: "後", height: "7" });
  });

  // ja: 続けて変更した2つの項目は、どちらも図面に残る
  it("keeps both of two quick changes", async () => {
    const { state } = textPanel();
    const first = state.apply({ text: "後" });
    await Promise.all([first, state.apply({ rotation: 90 })]);
    expect(sent).toHaveLength(2);
    expect(useDocumentStore().activeSheet?.entities.t1).toMatchObject({ text: "後", rotation: 90 });
  });

  // ja: 文字高が正の数でないときは元の値に戻し、同時に変えた文字の内容は反映する
  it("restores an invalid height without dropping the new text", async () => {
    for (const height of ["0", "-1", "abc", "", "Infinity"]) {
      const { state } = textPanel(useDocumentStore().activeSheet!.entities.t1 as Text);
      state.draft.text = `内容${height}`;
      state.draft.height = height;
      await state.applyInputs();
      expect(state.draft.height).toBe("3.5");
      expect(sent[sent.length - 1]).toMatchObject({ entity: { text: `内容${height}`, height: 3.5 } });
    }
  });

  // ja: 図面に反映できなかったときは、欄を図面にある値に戻す
  it("returns the field to the value on the drawing when the edit is refused", async () => {
    vi.spyOn(ipc, "executeCommand").mockRejectedValue(new Error("refused"));
    const { state } = textPanel();
    state.draft.text = "後";
    await state.applyInputs();
    expect(state.draft.text).toBe("前");
    expect(useUiStore().lastMessage).toContain("refused");
  });

  // ja: 入力欄を離れる前に選択が変わっても、入力した内容を反映する
  it("applies the typed text when the selection changes", async () => {
    const { state, unmount } = textPanel();
    state.draft.text = "後";
    unmount();
    await vi.waitFor(() => expect(sent).toMatchObject([{ entity: { id: "t1", text: "後" } }]));
  });
});

interface EntryState {
  style: { left?: string; top?: string };
  onKeyDown(ev: unknown): void;
}
const press = (key: string, over: object = {}) =>
  ({ key, isComposing: false, keyCode: 0, shiftKey: false, preventDefault: vi.fn(), stopPropagation: vi.fn(), ...over });

describe("entry field on the canvas", () => {
  // ja: 変換を確定する Enter と変換を取り消す Esc では、入力欄を閉じない
  it("stays open for Enter and Escape of the input method", () => {
    const entry = useTextEntryStore();
    const { state } = mount<EntryState>(CanvasTextEntry);
    entry.openNew("text", "s1", { x: 10, y: 100 });
    entry.value = "運転";
    for (const over of [{ isComposing: true }, { keyCode: 229 }]) {
      state.onKeyDown(press("Enter", over));
      state.onKeyDown(press("Escape", over));
    }
    expect(entry.value).toBe("運転");
    expect(entry.session).not.toBeNull();
    state.onKeyDown(press("Escape"));
    expect(entry.session).toBeNull();
  });

  // ja: 複数行の文字では、Shift+Enter で改行し、Enter で確定する
  it("leaves Shift+Enter as a line break in a multi-line text", async () => {
    const entry = useTextEntryStore();
    const { state } = mount<EntryState>(CanvasTextEntry);
    entry.openExisting("s1", { ...text, text: "1行目\n2行目" });
    const lineBreak = press("Enter", { shiftKey: true });
    state.onKeyDown(lineBreak);
    expect(lineBreak.preventDefault).not.toHaveBeenCalled();
    expect(entry.session).not.toBeNull();
    entry.value = "1行目\n2行目\n3行目";
    state.onKeyDown(press("Enter"));
    await vi.waitFor(() => expect(sent).toMatchObject([{ entity: { text: "1行目\n2行目\n3行目" } }]));
  });

  // ja: 作図領域の端に近い位置でも、入力欄の全体が見える
  it("keeps the whole field inside the drawing area", () => {
    const entry = useTextEntryStore();
    const { state } = mount<EntryState>(CanvasTextEntry);
    entry.openNew("text", "s1", { x: 300, y: 200 });
    expect(state.style).toEqual({ left: "300px", top: "200px" });
    entry.openNew("text", "s1", { x: 790, y: 5 });
    expect(state.style).toEqual({ left: "600px", top: "26px" });
  });
});

describe("net label properties", () => {
  // ja: プロパティでネットラベルの名前を空白にしても反映せず、元の名前に戻して理由を表示する
  it("refuses a blank name and restores the old one", async () => {
    const doc = useDocumentStore();
    doc.project!.sheets[0].entities = {
      l1: { kind: "net_label", id: "l1", at: { x: 0, y: 0 }, name: "P24", rotation: 0, attrs: {} },
    };
    doc.selection = new Set(["l1"]);
    const { state } = mount<{ buf: { name: string }; apply(): Promise<void> }>(PropertiesPanel);
    await nextTick();
    state.buf.name = "  ";
    await state.apply();
    expect(sent).toHaveLength(0);
    expect(state.buf.name).toBe("P24");
    expect(useUiStore().lastMessage).toBeTruthy();
  });
});
