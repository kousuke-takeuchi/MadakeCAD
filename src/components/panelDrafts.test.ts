// 適用していない入力の扱いと、変更がないときの［適用］。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createRenderer, nextTick, proxyRefs, shallowReactive, h, ssrContextKey, type Component } from "vue";
import { i18n } from "../i18n";
import { ipc, type Command, type ElectricalView, type Entity, type Patch, type Project, type Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import ElectricalSection from "./ElectricalSection.vue";
import PropertiesPanel from "./PropertiesPanel.vue";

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
  app.provide("controller", {});
  app.provide(ssrContextKey, {});
  app.mount({});
  unmounts.push(() => app.unmount());
  return { state, props: live };
}
const settle = () => new Promise((done) => setTimeout(done));

beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  vi.restoreAllMocks();
  unmounts = [];
});
afterEach(() => unmounts.forEach((f) => f()));

interface Electrical {
  drafts: Record<string, string>;
  edit(field: { field: string; text?: string }, event: unknown): void;
  revert(field: { field: string }): Promise<void>;
  apply(): Promise<void>;
}

describe("typed electrical values", () => {
  let sent: Command[];
  beforeEach(() => {
    sent = [];
    vi.spyOn(ipc, "electricalView").mockResolvedValue({
      role: "load",
      devices: ["d1"],
      fields: ["rated_a", "rated_w"].map((field) => ({ field, control: "number", text: "", source: "unset", detail: false, mixed: false })),
    } as ElectricalView);
    vi.spyOn(ipc, "executeBatch").mockImplementation(async (commands) => {
      sent.push(...commands);
      return { revision: useDocumentStore().revision + 1, ops: [] } as Patch;
    });
  });
  const open = async () => {
    const mounted = mount<Electrical>(ElectricalSection, { sheetId: "s1", entityIds: ["k1"] });
    await settle();
    mounted.state.edit({ field: "rated_a" }, { target: { value: "2" } });
    await settle();
    return mounted;
  };

  // ja: 外から図面が変わっても、同じ部品を選んでいる間は適用していない入力が残る
  it("keeps a typed value when the drawing changes from outside while the same part stays selected", async () => {
    const { state } = await open();
    useDocumentStore().revision += 1;
    await settle();
    expect(state.drafts).toEqual({ rated_a: "2" });
  });

  // ja: 選択を変えると、適用していない入力は捨てる
  it("drops a typed value when the selection changes", async () => {
    const { state, props } = await open();
    props.entityIds = ["k2"];
    await nextTick();
    expect(state.drafts).toEqual({});
  });

  // ja: 適用できた入力は消し、次の適用で同じ値を送り直さない
  it("forgets the values that were applied", async () => {
    const { state } = await open();
    await state.apply();
    expect(state.drafts).toEqual({});
    expect(sent).toEqual([{ type: "set_device_electrical", id: "d1", values: { rated_a: "2" } }]);
  });

  // ja: 続けて2回適用しても、同じ値は1回だけ送る
  it("sends the values once when Apply is pressed twice in a row", async () => {
    const { state } = await open();
    await Promise.all([state.apply(), state.apply()]);
    expect(sent).toHaveLength(1);
  });

  // ja: 図面の値を読めずに適用できなかった入力は、消さずに残す
  it("keeps a typed value when the values of the drawing could not be read", async () => {
    const { state } = await open();
    vi.mocked(ipc.electricalView).mockRejectedValue(new Error("offline"));
    await state.apply();
    expect(sent).toEqual([]);
    expect(state.drafts).toEqual({ rated_a: "2" });
  });

  // ja: 図面の値に戻した欄は入力していない欄になり、後から変わった図面の値を上書きしない
  it("treats a field typed back to the value of the drawing as not typed", async () => {
    const { state } = await open();
    state.edit({ field: "rated_a", text: "" }, { target: { value: "" } });
    expect(state.drafts).toEqual({});
  });

  // ja: 部品の値に戻したあとは、破棄した入力ではなく図面の値で表示を読み直す
  it("reads the section again without the dropped value after going back to the part's value", async () => {
    const { state } = await open();
    await state.revert({ field: "rated_a" });
    await settle();
    expect(state.drafts).toEqual({});
    expect(vi.mocked(ipc.electricalView).mock.lastCall?.[2]).toEqual({});
  });
});

describe("apply button of a cable", () => {
  const cable = {
    kind: "cable", id: "c1", points: [{ x: 0, y: 0 }, { x: 10, y: 0 }], reference: "W1", part_no: "", core_count: 2,
    sq: 0.75, shield: null, length_m: null, cores: [],
  } as unknown as Entity;

  // ja: ケーブルは何も変えていないと［適用］を押せず、変えると押せて、戻すとまた押せない
  it("is disabled until something of the cable is changed", async () => {
    const doc = useDocumentStore();
    doc.project = { sheets: [{ id: "s1", entities: { c1: cable } } as unknown as Sheet] } as unknown as Project;
    doc.activeSheetId = "s1";
    doc.selection = new Set(["c1"]);
    const { state } = mount<{ applyBlocked: boolean; buf: { length_m: string; cableLength: string | number; cableShield: boolean; cableGrounded: boolean } }>(PropertiesPanel);
    await nextTick();
    expect(state.applyBlocked).toBe(true);
    state.buf.cableLength = 1.5;
    expect(state.applyBlocked).toBe(false);
    state.buf.cableLength = "";
    expect(state.applyBlocked).toBe(true);
    state.buf.cableShield = true;
    expect(state.applyBlocked).toBe(false);
    // シールドを外せば、接地の欄に残った値は変更ではない
    state.buf.cableGrounded = true;
    state.buf.cableShield = false;
    expect(state.applyBlocked).toBe(true);
  });
});
