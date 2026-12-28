// 「電位」の入力、適用、一覧の行のクリックの動作 (画面39) の仕様。
// 画面を表示せずに、部品の処理をそのまま呼ぶ。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, proxyRefs, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import type { Command, Entity, PotentialFact, PotentialRow, SymbolDef } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { rowKey, usePotentialsStore } from "../stores/potentials";
import type { PotentialDraft } from "./potential";
import PotentialPanel from "./PotentialPanel.vue";
import PotentialSection from "./PotentialSection.vue";
import PropertiesPanel from "./PropertiesPanel.vue";

let pinia: Pinia;
const reveal = vi.fn();
const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});
beforeEach(() => {
  reveal.mockReset();
  pinia = createPinia();
  setActivePinia(pinia);
});

/** 部品を1回表示し、HTMLと、部品の中の値と処理を返す。 */
async function mount<S>(component: Component, props: Record<string, unknown> = {}) {
  const inner = component as { setup: (p: unknown, ctx: { expose: (e?: object) => void }) => object };
  let state!: S;
  let exposed: object = {};
  const spied = {
    ...inner,
    setup(p: unknown, ctx: { expose: (e?: object) => void }) {
      const result = inner.setup(p, { ...ctx, expose: (e) => void (exposed = e ?? {}) });
      state = proxyRefs(result) as S;
      return result;
    },
  };
  const app = createSSRApp(spied as Component, props).provide("controller", { reveal }).use(pinia).use(i18n);
  return { html: await renderToString(app), state, exposed: proxyRefs(exposed) };
}

const at = (entity_id: string, sheet_id = "s1") => ({ sheet_id, entity_id });
const row = (name: string, over: Partial<PotentialRow> = {}): PotentialRow => ({
  name,
  sheets: ["電源回路"],
  kind: "dc",
  pole: "plus",
  nominal_v: 24,
  system: "dc",
  supplies: [],
  origin: "entered",
  labels: [at("l1")],
  sheet_ids: ["s1"],
  wires: { s1: ["w1"] },
  targets: [at("l1")],
  unnamed: false,
  first_pin: null,
  facts: [],
  ...over,
});
const fact = (n: number): PotentialFact => ({
  kind: "ac", pole: "l1", nominal_v: 100 + n, entered: true, source: "net_label", name: `X${n}`, pin: "",
  sheet_id: "s1", sheet_name: "入出力", zone: "B2", entity_id: `x${n}`,
});
const label = (potential?: string, id = "l1"): Entity => ({
  kind: "net_label", id, at: { x: 0, y: 0 }, name: "P24", rotation: 0, attrs: potential ? { potential } : {},
});

function drawing(...entities: Entity[]) {
  const store = useDocumentStore();
  const sheet = (id: string, over = {}) => ({ id, name: id, entities: {} as Record<string, Entity>, ...over });
  const sheets = [sheet("s1"), sheet("s2"), sheet("s3", { variant_of: "s1" })];
  for (const e of entities) sheets[0].entities[e.id] = e;
  store.project = { sheets, devices: {} } as never;
  store.activeSheetId = "s1";
  const potentials = usePotentialsStore();
  potentials.revision = 0;
  return store;
}

interface Section {
  draft: PotentialDraft;
}
interface Applied {
  command: () => Command | null;
  dirty: boolean;
  invalid: boolean;
}
const section = async (entity: Entity, sheetId = "s1", markName?: string) => {
  const m = await mount<Section>(PotentialSection as Component, { sheetId, entity, markName });
  return { ...m, applied: m.exposed as Applied };
};

describe("entering a potential", () => {
  // ja: 「指定しない」を適用すると、保存した指定を削除する
  it("removes the stored potential when the kind is set to not specified", async () => {
    drawing();
    const { state, applied } = await section(label('{"kind":"dc","nominal_v":24,"pole":"plus"}'));
    expect(applied.command()).toBeNull();
    state.draft.kind = "";
    expect(applied.command()).toEqual({ type: "set_potential", sheet_id: "s1", id: "l1", potential: null });
  });

  // ja: 読めない指定が残っている要素は、そのまま適用すると指定を削除できる
  it("can remove a stored potential that cannot be read", async () => {
    drawing();
    for (const attr of ["{", '{"kind":"pe","nominal_v":5}', "null"]) {
      const { applied } = await section(label(attr));
      expect(applied.dirty).toBe(true);
      expect(applied.command()).toMatchObject({ type: "set_potential", id: "l1" });
    }
  });

  // ja: 誤った電圧がある間は、適用する操作を作らない
  it("makes no command while the voltage is wrong", async () => {
    drawing();
    const { state, applied } = await section(label());
    Object.assign(state.draft, { kind: "ac", pole: "l2", volts: "-200" });
    expect(applied.invalid).toBe(true);
    expect(applied.command()).toBeNull();
  });

  // ja: 配置案の複製シートの要素には、決定した電位も「未設定」も表示しない
  it("does not call an element of a layout copy unset", async () => {
    drawing();
    expect((await section(label(), "s1")).html).toContain("未設定");
    const { html } = await section(label(), "s3");
    expect(html).not.toContain("未設定");
    expect(html).not.toContain("決定した電位");
  });

  // ja: 電位をまだ読み込めていないときは「未設定」と表示しない
  it("does not call a net unset before the potentials were loaded", async () => {
    drawing();
    usePotentialsStore().revision = null;
    usePotentialsStore().failedRevision = 0;
    expect((await section(label())).html).not.toContain("未設定");
  });

  // ja: 接地の印のように自分の名前を持たない印には、つながっているネットの名前を表示する
  it("shows the name of the net for a mark that has no name of its own", async () => {
    drawing();
    usePotentialsStore().rows = [row("N24")];
    expect((await section(label(), "s1", "")).html).toContain('title="N24"');
  });

  // ja: ほかの指定が4つ以上あるときは、3つを表示して残りの個数を添える
  it("says how many other specifications it leaves out", async () => {
    drawing();
    usePotentialsStore().rows = [row("P24", { conflicted: true, facts: [1, 2, 3, 4, 5].map(fact) })];
    const { html } = await section(label('{"kind":"dc","nominal_v":24,"pole":"plus"}'));
    expect(html).toContain("X3");
    expect(html).not.toContain("X4");
    expect(html).toContain("ほか 2 個");
  });
});

interface Panel {
  buf: { name: string; tag: string };
  potential: unknown;
  applyBlocked: boolean;
  apply: () => Promise<void>;
}

describe("applying the properties", () => {
  const panel = async (potential: unknown) => {
    const { state, html } = await mount<Panel>(PropertiesPanel as Component);
    state.potential = potential;
    return { state, html };
  };
  const set: Command = { type: "set_potential", sheet_id: "s1", id: "l1", potential: { kind: "dc" } };

  // ja: ネットラベルの名前と電位は、1回の操作として送る
  it("sends the name and the potential of a label as one step", async () => {
    const store = drawing(label());
    store.selection = new Set(["l1"]);
    const batch = vi.spyOn(store, "executeBatch").mockResolvedValue(null);
    const single = vi.spyOn(store, "execute").mockResolvedValue(null as never);
    const { state } = await panel({ command: () => set, dirty: true, invalid: false });
    state.buf.name = "P48";
    await state.apply();
    expect(single).not.toHaveBeenCalled();
    expect(batch).toHaveBeenCalledTimes(1);
    expect(batch.mock.calls[0][0]).toEqual([
      { type: "update_entity", sheet_id: "s1", entity: { ...label(), name: "P48" } },
      set,
    ]);
  });

  // ja: 電圧に誤りがある間は、Enter やタグの向きの変更でも何も適用しない
  it("applies nothing, not even the tag, while the voltage is wrong", async () => {
    const store = drawing(label());
    store.selection = new Set(["l1"]);
    const batch = vi.spyOn(store, "executeBatch").mockResolvedValue(null);
    const single = vi.spyOn(store, "execute").mockResolvedValue(null as never);
    const { state } = await panel({ command: () => null, dirty: true, invalid: true });
    state.buf.tag = "left";
    await state.apply();
    expect(state.applyBlocked).toBe(true);
    expect([batch.mock.calls.length, single.mock.calls.length]).toEqual([0, 0]);
  });

  // ja: 接地のシンボルは「接地の印」と表示し、電位を入力できる。ほかの部品と、2つ以上の選択には電位の欄を表示しない
  it("offers the potential for an earth symbol, but not for other parts or several elements", async () => {
    const symbol = (id: string, symbol_id: string) =>
      ({ kind: "symbol", id, symbol_id, at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: id, value: "" }) as Entity;
    const def = (id: string) =>
      ({ id, name: id, name_ja: id, category: "power", ref_prefix: "", keywords: [], primitives: [], pins: [] }) as unknown as SymbolDef;
    const store = drawing(symbol("E1", "earth_protective"), symbol("R1", "resistor"));
    store.symbols = [def("earth_protective"), def("resistor")];
    store.selection = new Set(["E1"]);
    let { html } = await panel(null);
    expect(html).toContain("接地の印 (1)");
    expect(html).toContain('data-field="kind"');
    for (const ids of [["R1"], ["E1", "R1"]]) {
      store.selection = new Set(ids);
      ({ html } = await panel(null));
      expect(html).not.toContain('data-field="kind"');
    }
  });
});

describe("clicking a row of the potential list", () => {
  const open = async (...rows: PotentialRow[]) => {
    const store = drawing();
    const potentials = usePotentialsStore();
    potentials.rows = rows;
    potentials.panelOpen = true;
    const { state, html } = await mount<{ pick: (r: PotentialRow) => void }>(PotentialPanel as Component);
    return { store, potentials, state, html };
  };

  // ja: 行をクリックすると、そのシートへ移動して対象を選択する
  it("goes to the sheet of the target and selects it", async () => {
    const r = row("P24", { targets: [at("l9", "s2"), at("w1")] });
    const { store, potentials, state } = await open(r);
    state.pick(r);
    expect(store.activeSheetId).toBe("s2");
    expect(reveal).toHaveBeenCalledWith(["l9"]);
    expect(potentials.selectedKey).toBe(rowKey(r));
  });

  // ja: シートで絞り込んでいるときは、そのシートの対象を選択する
  it("selects the target on the sheet of the filter", async () => {
    const r = row("P24", { targets: [at("l9", "s2"), at("w1")] });
    const { store, potentials, state } = await open(r);
    potentials.filterSheet("s1");
    state.pick(r);
    expect(store.activeSheetId).toBe("s1");
    expect(reveal).toHaveBeenCalledWith(["w1"]);
  });

  // ja: 開いている不一致の行は、選択してからもう一度クリックすると内訳を閉じる
  it("closes the open mismatch on the second click", async () => {
    const r = row("P24", { conflicted: true });
    const { potentials, state } = await open(r);
    state.pick(r);
    expect(potentials.openRow).toBe(rowKey(r));
    state.pick(r);
    expect(potentials.openRow).toBeNull();
  });

  // ja: シートの絞り込みには、配置案の複製シートを出さない
  it("leaves layout copies out of the sheet filter", async () => {
    const { html } = await open(row("P24"));
    expect(html).toContain("2. s2");
    expect(html).not.toContain("3. s3");
  });
});
