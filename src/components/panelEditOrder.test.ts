// プロパティと作図領域の入力欄の編集も、ほかの編集と同じ列で操作した順に1つずつ反映する。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createRenderer, proxyRefs, h, ssrContextKey, type Component } from "vue";
import { i18n } from "../i18n";
import { ipc, type Command, type ElectricalView, type Entity, type Patch, type Project, type Sheet } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useTextEntryStore } from "../stores/textEntry";
import DeviceReferenceRows from "./DeviceReferenceRows.vue";
import ElectricalSection from "./ElectricalSection.vue";
import MultiDeviceAspects from "./MultiDeviceAspects.vue";
import MultiProperties from "./MultiProperties.vue";
import PropertiesPanel from "./PropertiesPanel.vue";
import TextProperties from "./TextProperties.vue";
import WireNumberPanel from "./WireNumberPanel.vue";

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
  const app = createApp({ render: () => h(bare, props) });
  app.use(pinia).use(i18n);
  app.provide("controller", { vp: { toScreen: (p: object) => ({ ...p }) }, viewSize: { w: 800, h: 600 }, reveal: () => {} });
  app.provide(ssrContextKey, {});
  app.mount({});
  unmounts.push(() => app.unmount());
  return state;
}

const text = { kind: "text", id: "t1", at: { x: 0, y: 0 }, text: "前", height: 3.5, rotation: 0 } as Extract<Entity, { kind: "text" }>;
const wire = { kind: "wire", id: "w1", points: [{ x: 0, y: 0 }, { x: 10, y: 0 }], color: "red", sq: 0.75, length_m: null, part_no: null, net: null } as Entity;
const symbol = { kind: "symbol", id: "k1", symbol_id: "res", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: "K1", value: "", device: "d1", attrs: {} } as unknown as Entity;

let sent: Command[];
/** 列の先頭に、終わらせるまで待たせる編集を入れる。返した関数で終わらせる。 */
function hold(): () => Promise<void> {
  let release!: () => void;
  const doc = useDocumentStore();
  void doc.inOrder(() => new Promise<void>((done) => (release = done)));
  return async () => {
    await settle();
    release();
    await settle();
  };
}
const settle = () => new Promise((done) => setTimeout(done));

beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
  vi.restoreAllMocks();
  unmounts = [];
  sent = [];
  const doc = useDocumentStore();
  doc.project = {
    sheets: [{ id: "s1", entities: { t1: text, w1: wire, k1: symbol } } as unknown as Sheet],
    devices: { d1: { id: "d1", tag: { product: "K1" }, functions: [], parts: [] } },
  } as unknown as Project;
  doc.activeSheetId = "s1";
  const reply = async (commands: Command[]) => {
    sent.push(...commands);
    return { revision: doc.revision, ops: [] } as Patch;
  };
  vi.spyOn(ipc, "executeCommand").mockImplementation((c) => reply([c]));
  vi.spyOn(ipc, "executeBatch").mockImplementation(reply);
});
afterEach(() => unmounts.forEach((f) => f()));

/** 前の編集を待つ間は送らず、終わったら送ることを確かめる。 */
async function waitsItsTurn(start: () => unknown) {
  const release = hold();
  const done = start();
  await settle();
  expect(sent).toHaveLength(0);
  await release();
  await done;
  expect(sent.length).toBeGreaterThan(0);
}

describe("panel edits keep their turn", () => {
  // ja: 作図領域の入力欄の確定は、前の編集が終わってから送る
  it("sends the text typed on the drawing after the edit before it", async () => {
    const entry = useTextEntryStore();
    entry.openNew("text", "s1", { x: 0, y: 0 });
    entry.value = "A";
    await waitsItsTurn(() => entry.confirm());
  });

  // ja: 文字のプロパティの変更は、前の編集が終わってから送る
  it("sends a change of the text properties after the edit before it", async () => {
    const state = mount<{ apply(p: object): Promise<void> }>(TextProperties, { sheetId: "s1", entity: text });
    await waitsItsTurn(() => state.apply({ text: "後" }));
  });

  // ja: プロパティの［適用］は前の編集が終わってから送り、その間に動いた配線の位置は戻さない
  it("applies the panel after the edit before it, without undoing what that edit moved", async () => {
    const doc = useDocumentStore();
    doc.selection = new Set(["w1"]);
    const state = mount<{ buf: { color: string }; apply(): Promise<void> }>(PropertiesPanel);
    state.buf.color = "blue";
    const release = hold();
    const done = state.apply();
    const moved = [{ x: 0, y: 5 }, { x: 10, y: 5 }];
    (doc.project!.sheets[0].entities.w1 as { points: unknown }).points = moved;
    await settle();
    expect(sent).toHaveLength(0);
    await release();
    await done;
    expect(sent[0]).toMatchObject({ entity: { color: "blue", points: moved } });
  });

  // ja: 入力していない欄は、待つ間に前の編集やエージェントが変えた値のまま残す
  it("sends only the fields that were typed, keeping what changed in the others meanwhile", async () => {
    const doc = useDocumentStore();
    doc.selection = new Set(["w1"]);
    const state = mount<{ buf: { color: string }; apply(): Promise<void> }>(PropertiesPanel);
    state.buf.color = "blue";
    const release = hold();
    const done = state.apply();
    doc.project!.sheets[0].entities.w1 = { ...wire, sq: 2, part_no: "SAMPLE-1" } as Entity;
    await release();
    await done;
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ entity: { color: "blue", sq: 2, part_no: "SAMPLE-1" } });
  });

  // ja: ほかの操作で変わったデバイスの位置を欄に反映し、型番だけを変えた適用で元に戻さない
  it("shows a location changed elsewhere and does not put the old one back", async () => {
    const doc = useDocumentStore();
    doc.selection = new Set(["k1"]);
    vi.spyOn(ipc, "electricalView").mockResolvedValue(null as never);
    vi.spyOn(ipc, "searchParts").mockResolvedValue([]);
    const state = mount<{ buf: { value: string; location: string }; apply(): Promise<void> }>(PropertiesPanel);
    state.buf.value = "SAMPLE-2";
    doc.project!.devices!.d1 = { ...doc.project!.devices!.d1, tag: { product: "K1", location: "B2" } };
    await settle();
    expect(state.buf).toMatchObject({ value: "SAMPLE-2", location: "B2" });
    const release = hold();
    const done = state.apply();
    doc.project!.devices!.d1 = { ...doc.project!.devices!.d1, tag: { product: "K1", location: "C3" } };
    await release();
    await done;
    expect(sent.map((c) => c.type)).toEqual(["update_entity"]);
    expect(sent[0]).toMatchObject({ entity: { value: "SAMPLE-2" } });
  });

  // ja: ネットラベルの［適用］を続けて2回押しても、変更は1回だけ送る
  it("sends a net label change once when Apply is pressed twice in a row", async () => {
    const doc = useDocumentStore();
    const label = { kind: "net_label", id: "n1", at: { x: 0, y: 0 }, name: "A", rotation: 0, attrs: {} } as Entity;
    doc.project!.sheets[0].entities.n1 = label;
    doc.selection = new Set(["n1"]);
    vi.mocked(ipc.executeCommand).mockImplementation(async (c) => {
      sent.push(c);
      return { revision: doc.revision + 1, ops: [{ op: "entity_upserted", sheet_id: "s1", entity: (c as { entity: Entity }).entity }] } as Patch;
    });
    const state = mount<{ buf: { name: string }; apply(): Promise<void> }>(PropertiesPanel);
    state.buf.name = "B";
    await Promise.all([state.apply(), state.apply()]);
    expect(sent).toHaveLength(1);
  });

  // ja: 前の編集が失敗しても、待っていた適用は送る
  it("still applies the panel when the edit before it fails", async () => {
    const doc = useDocumentStore();
    doc.selection = new Set(["w1"]);
    const state = mount<{ buf: { color: string }; apply(): Promise<void> }>(PropertiesPanel);
    state.buf.color = "blue";
    const failed = doc.inOrder(() => Promise.reject(new Error("refused"))).catch(() => undefined);
    await state.apply();
    await failed;
    expect(sent).toHaveLength(1);
  });

  // ja: シートの注記文字高の変更は、前の編集が終わってから送る
  it("sends the note text height after the edit before it", async () => {
    const state = mount<{ buf: { annotationText: string }; applyAnnotationText(): Promise<void> }>(PropertiesPanel);
    state.buf.annotationText = "3";
    await waitsItsTurn(() => state.applyAnnotationText());
  });

  // ja: 複数の配線の線色の変更は、前の編集が終わってから送る
  it("sends a change to several wires after the edit before it", async () => {
    const doc = useDocumentStore();
    doc.project!.sheets[0].entities.w2 = { ...wire, id: "w2" } as Entity;
    doc.selection = new Set(["w1", "w2"]);
    const state = mount<{ setColor(v: string): void }>(MultiProperties);
    await waitsItsTurn(() => state.setColor("blue"));
  });

  // ja: 参照記号の確定の切り替えは、前の編集が終わってから送る
  it("sends the fixed reference switch after the edit before it", async () => {
    const state = mount<{ setFixed(e: unknown): Promise<void> }>(DeviceReferenceRows, { entity: symbol, aspects: { function: "", location: "" }, modelValue: "K1", scope: "all" });
    await waitsItsTurn(() => state.setFixed({ target: { checked: true } }));
  });

  // ja: 複数の部品の機能と位置の適用は、前の編集が終わってから送る
  it("sends the function and location of several parts after the edit before it", async () => {
    const doc = useDocumentStore();
    doc.selection = new Set(["k1", "w1"]);
    const state = mount<{ fn: string; apply(): Promise<void> }>(MultiDeviceAspects);
    state.fn = "A1";
    await waitsItsTurn(() => state.apply());
  });

  // ja: 線番の状態の変更は、前の編集が終わってから送る
  it("sends a wire number state after the edit before it", async () => {
    const doc = useDocumentStore();
    doc.project!.sheets[0].entities.w2 = { ...wire, id: "w2" } as Entity;
    doc.project!.wire_numbers = { n1: { id: "n1", text: "1", state: "auto" } } as never;
    const state = mount<{ manyState: string; selectedEntries: unknown[]; applyMany(): Promise<void> }>(WireNumberPanel, {
      wires: [wire, doc.project!.sheets[0].entities.w2],
    });
    vi.spyOn(await import("./wireNumberStates"), "entriesOf").mockReturnValue([{ id: "n1", text: "1", state: "auto" }] as never);
    state.manyState = "issued";
    await waitsItsTurn(() => state.applyMany());
  });

  // ja: 電気特性の適用は、前の編集が終わってから送る
  it("sends the electrical values after the edit before it", async () => {
    vi.spyOn(ipc, "electricalView").mockResolvedValue({
      role: "load", devices: ["d1"], fields: [{ field: "rated_a", control: "number", text: "", source: "unset", detail: false, mixed: false }],
    } as ElectricalView);
    const state = mount<{ edit(f: object, e: unknown): void; apply(): Promise<void> }>(ElectricalSection, { sheetId: "s1", entityIds: ["k1"] });
    await settle();
    state.edit({ field: "rated_a" }, { target: { value: "2" } });
    await settle();
    await waitsItsTurn(() => state.apply());
  });
});
