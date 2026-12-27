// プロパティの［適用］でシンボルを変更する仕様 (部品DBを調べている間の編集・二重の適用・失敗)。
import { describe, expect, it, vi } from "vitest";
import type { Command, Part, Project, SymbolDef } from "../ipc";
import { createSymbolApply, type SymbolEdit, type SymbolEntity } from "./symbolApply";

const part = (part_no: string, over: Partial<Part> = {}) => ({ part_no, rated_current_a: 0.5, contact_config: "", ...over }) as Part;
const symbol = (over: Partial<SymbolEntity> = {}) =>
  ({ kind: "symbol", id: "e1", symbol_id: "lamp", at: { x: 0, y: 0 }, rotation: 0, mirror: false, reference: "L1", value: "", attrs: {}, ...over }) as SymbolEntity;
const edit = (over: Partial<SymbolEdit> = {}): SymbolEdit => ({ reference: "L1", value: "", functionLabel: "", deviceBlock: false, mate: "", ...over });

/** 1つのシンボルだけを持つ図面。executeは本物と同じく図面を差し替える。 */
function setup(initial: SymbolEntity, parts: Part[] = []) {
  const doc: { entity: SymbolEntity | null } = { entity: initial };
  const sent: SymbolEntity[] = [];
  const logs: string[] = [];
  const search = vi.fn(async (_q: string): Promise<Part[]> => parts);
  const execute = vi.fn(async (c: Command): Promise<unknown> => {
    if (c.type !== "update_entity") throw new Error(c.type);
    sent.push(c.entity as SymbolEntity);
    doc.entity = c.entity as SymbolEntity;
    return undefined;
  });
  const apply = createSymbolApply({
    find: () => doc.entity,
    resolve: (e) => ({ id: e.symbol_id, category: "", pins: [] }) as unknown as SymbolDef,
    search,
    execute,
    log: (line) => logs.push(line),
    t: (key, values) => `${key} ${JSON.stringify(values ?? {})}`,
  });
  return { doc, sent, logs, search, execute, apply: (e: SymbolEdit) => apply("s1", "e1", e) };
}

/** 呼び出し側が好きな時点で完了させられる検索。 */
function pendingSearch() {
  let finish!: (parts: Part[]) => void;
  const result = new Promise<Part[]>((resolve) => (finish = resolve));
  return { result, finish };
}

describe("applying symbol properties", () => {
  // ja: 部品DBを調べている間に部品を移動しても、適用で元の位置に戻らない
  it("keeps a move made while the parts database is searched", async () => {
    const s = setup(symbol());
    const pending = pendingSearch();
    s.search.mockReturnValue(pending.result);
    const done = s.apply(edit({ value: "LAMP" }));
    s.doc.entity = symbol({ at: { x: 50, y: 20 } });
    pending.finish([part("LAMP")]);
    await done;
    expect(s.sent).toHaveLength(1);
    expect(s.sent[0]).toMatchObject({ at: { x: 50, y: 20 }, value: "LAMP", attrs: { current_a: "0.5" } });
  });

  // ja: 型番を変えたら、前の部品の端子の定義は残さない。前の部品が部品DBに無くても同じ
  it("drops the old part's terminal definition when the part number changes, even if the old part is not registered", async () => {
    const old = '[{"kind":"contact_no","terminals":["9","5"]}]';
    const next = '[{"kind":"contact_no","terminals":["13","14"]}]';
    const drawn = symbol({ value: "OLD", attrs: { function_template: old, contact_config: "1NO" } });
    const unknown = setup(drawn);
    await unknown.apply(edit({ value: "NEW" }));
    expect(unknown.sent[0].attrs).toEqual({ contact_config: "1NO" });
    const known = setup(drawn, [part("NEW", { functions: next })]);
    await known.apply(edit({ value: "NEW" }));
    expect(known.sent[0].attrs?.function_template).toBe(next);
    const same = setup(drawn);
    await same.apply(edit({ value: "OLD", reference: "K2" }));
    expect(same.sent[0].attrs?.function_template).toBe(old);
  });

  // ja: 部品DBを調べている間に部品が削除されたら、何も変更しない
  it("sends nothing when the symbol is deleted while the parts database is searched", async () => {
    const s = setup(symbol());
    const pending = pendingSearch();
    s.search.mockReturnValue(pending.result);
    const done = s.apply(edit({ value: "LAMP" }));
    s.doc.entity = null;
    pending.finish([part("LAMP")]);
    await done;
    expect(s.execute).not.toHaveBeenCalled();
    expect(s.logs).toEqual([]);
  });

  // ja: 調べている間に型番が別の編集で変わったら、変わった後の型番の定格を削除する
  it("removes the rating of the part number set by another edit during the search", async () => {
    const s = setup(symbol({ value: "OLD", attrs: { current_a: "0.5" } }));
    const pending = pendingSearch();
    s.search.mockReturnValueOnce(pending.result);
    s.search.mockImplementation(async (q) => (q === "NEXT" ? [part("NEXT", { rated_current_a: 3 })] : []));
    const done = s.apply(edit({ value: "24V 40W" }));
    s.doc.entity = symbol({ value: "NEXT", attrs: { current_a: "3" } });
    pending.finish([part("OLD")]);
    await done;
    expect(s.sent).toHaveLength(1);
    expect(s.sent[0]).toMatchObject({ value: "24V 40W", attrs: {} });
  });

  // ja: Enter キーを続けて2回押しても、変更は1回だけになる
  it("sends one update when the same edit is applied twice in a row", async () => {
    const s = setup(symbol(), [part("LAMP")]);
    await Promise.all([s.apply(edit({ value: "LAMP" })), s.apply(edit({ value: "LAMP" }))]);
    expect(s.execute).toHaveBeenCalledTimes(1);
  });

  // ja: 適用の途中で別の内容を適用すると、前の適用が終わってから順に反映する
  it("applies a different edit after the pending one instead of dropping it", async () => {
    const s = setup(symbol(), [part("LAMP")]);
    await Promise.all([s.apply(edit({ value: "LAMP" })), s.apply(edit({ value: "24V 5W" }))]);
    expect(s.sent.map((e) => e.value)).toEqual(["LAMP", "24V 5W"]);
    expect(s.sent[1].attrs).toEqual({});
  });

  // ja: 部品DBを調べられなくても、型番の変更は反映する
  it("still applies the value when the parts search fails", async () => {
    const s = setup(symbol({ attrs: { current_a: "1" } }));
    s.search.mockRejectedValue(new Error("down"));
    await s.apply(edit({ value: "LAMP" }));
    expect(s.sent[0]).toMatchObject({ value: "LAMP", attrs: { current_a: "1" } });
  });

  // ja: 型番/値を変えていないときは、部品DBを調べず定格も変えない
  it("does not search or change the ratings when the value is unchanged", async () => {
    const s = setup(symbol({ value: "LAMP", attrs: { current_a: "9" } }), [part("LAMP")]);
    await s.apply(edit({ value: "LAMP", reference: "L2" }));
    expect(s.search).not.toHaveBeenCalled();
    expect(s.sent[0]).toMatchObject({ reference: "L2", attrs: { current_a: "9" } });
  });

  // ja: 変更に失敗したら、理由をメッセージで表示する
  it("reports a refused update as a message", async () => {
    const s = setup(symbol());
    s.execute.mockRejectedValue(new Error("not found"));
    await expect(s.apply(edit({ reference: "L2" }))).resolves.toBeUndefined();
    expect(s.logs).toEqual(['properties.applyFailedLog {"reference":"L2","message":"Error: not found"}']);
  });

  // ja: 変更に失敗した後も、次の適用は反映する
  it("applies the next edit after a failed one", async () => {
    const s = setup(symbol());
    s.execute.mockRejectedValueOnce(new Error("down"));
    await s.apply(edit({ reference: "L2" }));
    await s.apply(edit({ reference: "L3" }));
    expect(s.sent.map((e) => e.reference)).toEqual(["L3"]);
  });
});

describe("messages about ratings from the parts database", () => {
  // ja: ヒューズの型番を入力すると、ヒューズの定格を設定し、設定した電流をメッセージで表示する
  it("sets the fuse rating and reports the current for a fuse part number", async () => {
    const s = setup(symbol({ symbol_id: "fuse", reference: "F1" }), [part("FUSE-5A", { rated_current_a: 5 })]);
    await s.apply(edit({ reference: "F1", value: "FUSE-5A" }));
    expect(s.sent[0].attrs).toEqual({ rating_a: "5" });
    expect(s.logs).toEqual(['properties.ratingFromPartLog {"reference":"F1","amps":"5"}']);
  });

  // ja: 型番を部品DBに無い値へ変えると、前の型番の定格を削除したことをメッセージで表示する
  it("reports that the old part's rating was removed", async () => {
    const s = setup(symbol({ value: "LAMP", attrs: { current_a: "0.5" } }), [part("LAMP")]);
    await s.apply(edit({ value: "24V 40W" }));
    expect(s.sent[0].attrs).toEqual({});
    expect(s.logs).toEqual(['properties.ratingClearedLog {"reference":"L1"}']);
  });

  // ja: 接点構成だけを設定したときは、接点構成をメッセージで表示する
  it("reports the contact configuration when only that was set", async () => {
    const s = setup(symbol(), [part("K", { rated_current_a: null, contact_config: "2NO" })]);
    await s.apply(edit({ value: "K" }));
    expect(s.logs).toEqual(['properties.contactFromPartLog {"reference":"L1","contacts":"2NO"}']);
  });

  // ja: 定格が変わらないときは、定格のメッセージを表示しない
  it("reports nothing when the ratings stay the same", async () => {
    const s = setup(symbol(), []);
    await s.apply(edit({ value: "24V 5W" }));
    expect(s.logs).toEqual([]);
  });

  // ja: 参照記号が空の部品は、メッセージで「部品」と表示する
  it("names a symbol without a reference generically", async () => {
    const s = setup(symbol({ reference: "" }), [part("LAMP")]);
    await s.apply(edit({ reference: " ", value: "LAMP" }));
    expect(s.logs[0]).toContain("simulation.unnamedPart");
  });

  // ja: 実機ブロックの表示を切り替えると、変更が反映された後にメッセージで表示する
  it("reports a device block switch only after the update succeeds", async () => {
    const s = setup(symbol({ symbol_id: "relay_coil", reference: "K1" }));
    s.execute.mockRejectedValueOnce(new Error("down"));
    await s.apply(edit({ reference: "K1", deviceBlock: true }));
    expect(s.logs.some((l) => l.startsWith("relay.deviceBlockChangedLog"))).toBe(false);
    await s.apply(edit({ reference: "K1", deviceBlock: true }));
    expect(s.logs[s.logs.length - 1]).toContain("relay.deviceBlockChangedLog");
  });
});

describe("applying symbol properties together with electrical ratings", () => {
  const ratings: Command = { type: "set_device_electrical", id: "d1", values: { rated_a: "2" } };
  function batched(initial: SymbolEntity, parts: Part[] = [], inputs?: Record<string, number>) {
    const batches: Command[][] = [];
    const sent: Command[] = [];
    const logs: string[] = [];
    const apply = createSymbolApply({
      find: () => initial,
      resolve: (e) => ({ id: e.symbol_id, category: "", pins: [] }) as unknown as SymbolDef,
      search: async (q) => parts.filter((p) => p.part_no === q),
      execute: async (command) => sent.push(command),
      executeBatch: async (commands) => batches.push(commands),
      inputs: () => inputs,
      log: (line) => logs.push(line),
      t: (key, values) => (values ? `${key} ${JSON.stringify(values)}` : key),
    });
    return { batches, sent, logs, apply };
  }

  // ja: シンボルの変更と電気特性の入力は、元に戻す1回で戻る1つの操作にまとめる
  it("sends the symbol change and the ratings as one operation", async () => {
    const s = batched(symbol());
    await s.apply("s1", "e1", edit({ reference: "L2" }), [ratings]);
    expect(s.batches).toHaveLength(1);
    expect(s.batches[0].map((c) => c.type)).toEqual(["update_entity", "set_device_electrical"]);
  });

  // ja: シンボルに変更がなくても、入力した電気特性は適用する
  it("applies the ratings when the symbol itself is unchanged", async () => {
    const s = batched(symbol());
    await s.apply("s1", "e1", edit(), [ratings]);
    expect(s.batches).toEqual([[ratings]]);
  });

  // ja: 型番を変えても、前の部品の定格と同じ入力値を取り消さず、残した項目をメッセージで知らせる
  it("keeps an entered value equal to the old part's rating and says so", async () => {
    const drawn = symbol({ value: "OLD", device: "d1" } as Partial<SymbolEntity>);
    const s = batched(drawn, [part("OLD", { rated_current_a: 5 })], { rated_a: 5 });
    await s.apply("s1", "e1", edit({ value: "NEW" }));
    expect(s.batches).toEqual([]);
    expect(s.sent.map((c) => c.type)).toEqual(["update_entity"]);
    expect(s.logs).toContain('properties.inputsKeptLog {"reference":"L1","fields":"electrical.field.rated_a"}');
  });

  // ja: 型番と同時に入力した項目は、残した値として知らせない
  it("does not report an item that is entered together with the part number", async () => {
    const drawn = symbol({ value: "OLD", device: "d1" } as Partial<SymbolEntity>);
    const s = batched(drawn, [part("OLD", { rated_current_a: 5 })], { rated_a: 5 });
    await s.apply("s1", "e1", edit({ value: "NEW" }), [ratings]);
    expect(s.batches).toHaveLength(1);
    expect(s.logs).toEqual([]);
  });
});

// デバイスの参照記号の変更 (画面32)
describe("applying a device reference", () => {
  const ratings: Command = { type: "set_device_electrical", id: "d1", values: { contact_a: "2" } };
  const contact = (id: string, value = "") => symbol({ id, symbol_id: "relay_contact_no", reference: "K1", value, device: "d1" } as Partial<SymbolEntity>);

  function device(scopeValue = "", others: Record<string, SymbolEntity> = {}, contacts = ["e1", "e2"], more: Record<string, unknown> = {}) {
    const entities: Record<string, SymbolEntity> = { ...Object.fromEntries(contacts.map((id) => [id, contact(id, scopeValue)])), ...others };
    const project = {
      sheets: [{ id: "s1", entities }],
      devices: { d1: { id: "d1", tag: { product: "K1" }, kind: "relay" }, d2: { id: "d2", tag: { product: "K2" }, kind: "relay" }, ...more },
    } as unknown as Project;
    const batches: Command[][] = [];
    const single: Command[] = [];
    const apply = createSymbolApply({
      find: () => entities.e1,
      resolve: () => undefined,
      search: async () => [],
      execute: async (c) => {
        single.push(c);
        d.onExecute();
      },
      executeBatch: async (c) => void batches.push(c),
      project: () => project,
      log: () => {},
      t: (key) => key,
    });
    const d = {
      single,
      batches,
      onExecute: () => {},
      move: (id: string) => void (entities.e1 = { ...entities.e1, device: id } as SymbolEntity),
      apply: (e: SymbolEdit, extra: Command[] = []) => apply("s1", "e1", e, extra),
    };
    return d;
  }

  // ja: すべてを変更するときは、デバイスの参照記号の変更を1回送る
  it("renames the device with one command for all symbols", async () => {
    const d = device();
    await d.apply(edit({ reference: "K10", scope: "all" }));
    expect(d.single).toEqual([{ type: "update_device", id: "d1", tag: { product: "K10" } }]);
    expect(d.batches).toEqual([]);
  });

  // ja: このシンボルだけのときは、このシンボルの移し替えを送る
  it("moves only this symbol when the scope is this symbol", async () => {
    const d = device();
    await d.apply(edit({ reference: "K2", scope: "one" }));
    expect(d.single).toEqual([{ type: "move_to_device", sheet_id: "s1", entity_id: "e1", reference: "K2" }]);
  });

  // ja: 1個だけの接点をコイルと同じ参照記号にすると、デバイスの改名ではなく移し替えを送る
  it("moves a lone contact onto the coil's device", async () => {
    const d = device("", { k2: symbol({ id: "k2", symbol_id: "relay_coil", reference: "K2", device: "d2" } as Partial<SymbolEntity>) }, ["e1"]);
    await d.apply(edit({ reference: "K2", scope: "all" }));
    expect(d.single).toEqual([{ type: "move_to_device", sheet_id: "s1", entity_id: "e1", reference: "K2" }]);
  });

  // ja: 接点だけを移すと同時に位置を変えても、移る先の機能と位置を付けた1つの操作になり、元に戻す1回で戻る
  it("moves one contact to a new reference and location in one step", async () => {
    const d = device();
    await d.apply(edit({ reference: "K2", scope: "one", function: "", location: "MP2" }));
    const aspects = { function: "", location: "MP2" };
    expect(d.single).toEqual([{ type: "move_to_device", sheet_id: "s1", entity_id: "e1", reference: "K2", aspects }]);
    expect(d.batches).toEqual([]);
  });

  // ja: 接点だけの位置を変えると、参照記号が同じでもその接点だけを移し、元のデバイスの位置は変えない
  it("moves one contact when only the location changes", async () => {
    const d = device();
    await d.apply(edit({ reference: "K1", scope: "one", function: "", location: "MP2" }));
    expect(d.single.map((c) => c.type)).toEqual(["move_to_device"]);
  });

  // ja: 1個だけの接点を、同じ参照記号が2台あるときに位置を入力してリレーに入れると、その位置のリレーへ移す
  it("joins the relay at the entered location when two relays share the reference", async () => {
    const coil = (id: string, dev: string) => symbol({ id, symbol_id: "relay_coil", reference: "K5", device: dev } as Partial<SymbolEntity>);
    const at = (id: string, location: string) => ({ id, kind: "relay", tag: { location, product: "K5" } });
    const d = device("", { a: coil("a", "da"), b: coil("b", "db") }, ["e1"], { da: at("da", "MP1"), db: at("db", "MP2") });
    await d.apply(edit({ reference: "K5", scope: "all", function: "", location: "MP2" }));
    const aspects = { function: "", location: "MP2" };
    expect(d.single).toEqual([{ type: "move_to_device", sheet_id: "s1", entity_id: "e1", reference: "K5", aspects }]);
  });

  // ja: 参照記号の変更と電気特性の入力は、元に戻す1回で戻る1つの操作にまとめる
  it("sends a rename and the entered ratings as one operation", async () => {
    const d = device();
    await d.apply(edit({ reference: "K10", scope: "all" }), [ratings]);
    expect(d.batches.map((b) => b.map((c) => c.type))).toEqual([["update_device", "set_device_electrical"]]);
  });

  // ja: このシンボルだけを別のデバイスへ移すとき、入力した電気特性は移った先のデバイスに付き、元のデバイスは変わらない
  it("writes the entered ratings to the device the symbol moved to", async () => {
    const d = device();
    d.onExecute = () => d.move("d2");
    await d.apply(edit({ reference: "K2", scope: "one" }), [ratings]);
    expect(d.single.map((c) => c.type)).toEqual(["move_to_device"]);
    expect(d.batches).toEqual([[{ ...ratings, id: "d2" }]]);
  });

  // ja: 型番と参照記号の変更は、同じ型番のシンボルも含めて1回の操作で送る
  it("sends the part number and the rename as one operation", async () => {
    const d = device("OLD");
    await d.apply(edit({ reference: "K10", value: "NEW", scope: "all" }));
    expect(d.batches).toHaveLength(1);
    expect(d.batches[0].map((c) => c.type)).toEqual(["update_entity", "update_entity", "update_device"]);
    expect(d.batches[0].slice(0, 2)).toMatchObject([
      { entity: { id: "e2", value: "NEW", reference: "K1" } },
      { entity: { id: "e1", value: "NEW", reference: "K1" } },
    ]);
  });
});
