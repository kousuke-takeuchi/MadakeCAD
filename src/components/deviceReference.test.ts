// プロパティの参照記号の状態 (画面32)。変更の対象、件数の案内、エラーと空き番号。
import { describe, expect, it } from "vitest";
import type { Device, Entity, Project, RenumberRow, Sheet } from "../ipc";
import { freeReference, joinsDevice, referenceState, renumberCaption, usageSites } from "./deviceReference";

type Sym = Extract<Entity, { kind: "symbol" }>;

const sym = (id: string, device: string, reference: string, symbol_id = "relay_contact_no", fn: string | null = null, x = 20): Sym =>
  ({ kind: "symbol", id, symbol_id, at: { x, y: 30 }, rotation: 0, mirror: false, reference, value: "", attrs: {}, device, function: fn }) as Sym;

const dev = (id: string, product: string, functions: Device["functions"] = [], tag_fixed = false): Device =>
  ({ id, tag: { product }, tag_fixed, kind: "relay", functions }) as Device;

const no = (key: string) => ({ key, kind: "contact_no" as const, terminals: key.split("-"), origin: "part" });

function sheet(id: string, entities: Sym[], variant_of?: string): Sheet {
  return {
    id,
    name: id,
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    variant_of,
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  } as unknown as Sheet;
}

const coil = sym("c1", "d1", "K1", "relay_coil");
const contact = sym("n1", "d1", "K1", "relay_contact_no", "13-14", 60);
const project = {
  sheets: [
    sheet("s1", [coil, contact]),
    sheet("s2", [sym("n2", "d1", "K1", "relay_contact_no", "23-24"), sym("c2", "d2", "K2", "relay_coil"), sym("n3", "d2", "K2", "relay_contact_no", "13-14")]),
    sheet("s3", [sym("copy", "d1", "K1")], "s1"),
  ],
  devices: { d1: dev("d1", "K1"), d2: dev("d2", "K2", [no("13-14")]) },
} as unknown as Project;

describe("reference row states", () => {
  // ja: 同じ参照記号のシンボルが2個以上あるときだけ「変更の対象」を表示し、比較用のシートは数えない
  it("shows the scope row only for two or more symbols, not counting comparison sheets", () => {
    const state = referenceState(project, contact, "K1", "all");
    expect([state.count, state.showScope]).toEqual([3, true]);
    const single = { ...project, sheets: [sheet("s1", [coil])] };
    expect(referenceState(single, coil, "K1", "all").showScope).toBe(false);
  });

  // ja: すべてを変更するときは、件数と対象のシートを案内する
  it("says how many symbols and which sheets a rename of all changes", () => {
    const state = referenceState(project, contact, "K10", "all");
    expect(state.error).toBeNull();
    expect(state.hint).toEqual({ key: "deviceRef.renameAll", values: { from: "K1", to: "K10", count: 3, sheets: "1、2" } });
  });

  // ja: 使用中の参照記号はエラーにし、同じ接頭文字の空いている番号を1つ示す
  it("refuses a used reference and suggests a free number", () => {
    const state = referenceState(project, contact, "K2", "all");
    expect(state.error).toEqual({ key: "deviceRef.used", values: { reference: "K2" } });
    expect(state.suggestion).toBe("K3");
  });

  // ja: 空欄はエラーになる
  it("refuses an empty reference", () => {
    expect(referenceState(project, contact, " ", "all").error).toEqual({ key: "deviceRef.empty", values: {} });
  });

  // ja: このシンボルだけなら使用中の参照記号を指定でき、ほかのシンボルの数を案内する
  it("allows a used reference for only this symbol and says how many stay", () => {
    const free = { ...project, sheets: [project.sheets[0], sheet("s2", [sym("c2", "d2", "K2", "relay_coil")])] };
    const state = referenceState(free, contact, "K2", "one");
    expect(state.error).toBeNull();
    expect(state.hint).toEqual({ key: "deviceRef.moveContact", values: { from: "K1", to: "K2", others: 1 } });
  });

  // ja: 移った先に空いた接点が無いときはエラーになる
  it("refuses a move to a device without a free contact", () => {
    expect(referenceState(project, contact, "K2", "one").error).toEqual({
      key: "deviceRef.noFree",
      values: { reference: "K2", contact: "no" },
    });
  });

  // ja: 移った先の部品に接点構成が無ければ、空きは判定しない
  it("does not judge free contacts when the target part has no contact configuration", () => {
    const plain = { ...project, devices: { d1: dev("d1", "K1"), d2: dev("d2", "K2") } };
    expect(referenceState(plain, contact, "K2", "one").error).toBeNull();
  });

  // ja: 1個だけの接点は、変更の対象を選ばなくても、コイルと同じ参照記号にしてリレーの接点にできる
  it("lets a lone contact take the reference of a coil", () => {
    const lone = sym("n9", "d9", "K9");
    const p = {
      sheets: [sheet("s1", [coil, lone])],
      devices: { d1: dev("d1", "K1"), d9: dev("d9", "K9") },
    } as unknown as Project;
    expect(joinsDevice(p, lone, "K1")).toBe(true);
    const state = referenceState(p, lone, "K1", "all");
    expect([state.showScope, state.error]).toEqual([false, null]);
    expect(state.hint).toEqual({ key: "deviceRef.moveContactAlone", values: { to: "K1" } });
  });

  // ja: 1個だけのシンボルでも、1つのデバイスを分け合えない部品の参照記号には変更できない
  it("refuses a used reference for a lone symbol that cannot share the device", () => {
    const lamp = sym("h1", "d8", "H1", "lamp");
    const second = sym("c9", "d9", "K9", "relay_coil");
    const p = {
      sheets: [sheet("s1", [coil, lamp, second])],
      devices: { d1: dev("d1", "K1"), d8: dev("d8", "H1"), d9: dev("d9", "K9") },
    } as unknown as Project;
    expect(referenceState(p, lamp, "K1", "all").error?.key).toBe("deviceRef.used");
    expect(referenceState(p, second, "K1", "all").error?.key).toBe("deviceRef.used");
  });

  // ja: このシンボルだけの変更でも、コイルのあるデバイスへ2個目のコイルは移せない
  it("refuses a second coil when only this symbol changes", () => {
    const plain = { ...project, devices: { d1: dev("d1", "K1"), d2: dev("d2", "K2") } };
    const state = referenceState(plain, coil, "K2", "one");
    expect([state.error?.key, state.suggestion]).toEqual(["deviceRef.used", "K3"]);
  });

  // ja: 旧形式の図面で2台が同じ参照記号なら、重複を知らせる
  it("reports a reference that two devices already use", () => {
    const old = {
      sheets: [sheet("s1", [sym("a", "d1", "PB1", "pushbutton_no"), sym("b", "d2", "PB1", "pushbutton_no")])],
      devices: { d1: dev("d1", "PB1"), d2: dev("d2", "PB1") },
    } as unknown as Project;
    const state = referenceState(old, sym("a", "d1", "PB1", "pushbutton_no"), "PB1", "all");
    expect(state.error).toEqual({ key: "deviceRef.duplicate", values: { reference: "PB1", count: 2 } });
    expect(referenceState(old, sym("a", "d1", "PB1", "pushbutton_no"), "PB2", "all").error).toBeNull();
  });

  // ja: デバイスを持たないシンボル (ネットの印など) は、空欄でもエラーにしない
  it("accepts an empty reference on a symbol without a device", () => {
    const mark = sym("m", "none", "", "power_rail");
    expect(referenceState(project, mark, "", "all").error).toBeNull();
  });

  // ja: 空き番号は、使っていない一番小さい番号になる
  it("suggests the lowest free number of the prefix", () => {
    expect(freeReference(project, "K7")).toBe("K3");
    expect(freeReference(project, "MAIN")).toBeNull();
  });

  // ja: 使用箇所は、シート番号とゾーンをシートの順に並べる
  it("lists the places of use by sheet and zone", () => {
    expect(usageSites(project, "d1").map((s) => [s.address.slice(0, 3), s.entity_id])).toEqual([
      ["/1.", "c1"],
      ["/1.", "n1"],
      ["/2.", "n2"],
    ]);
  });
});

const row = (state: RenumberRow["state"], next = "K2"): RenumberRow => ({ device: next + state, current: "K1", next, state }) as RenumberRow;

describe("renumbering caption", () => {
  // ja: 変更する件数を案内し、実行できる
  it("counts the devices that change and allows the run", () => {
    expect(renumberCaption([row("change"), row("same"), row("fixed")])).toEqual({
      key: "renumber.summary",
      values: { total: 3, count: 1 },
      error: false,
      canRun: true,
    });
  });

  // ja: 確定した参照記号や重複と重なるとき、空欄のときは、エラーを示して実行できない
  it("shows the reason and blocks the run for a collision or an empty cell", () => {
    expect(renumberCaption([row("change"), row("fixed_conflict", "K9")])).toMatchObject({ key: "renumber.fixedConflict", values: { reference: "K9" }, canRun: false });
    expect(renumberCaption([row("duplicate", "K3")])).toMatchObject({ key: "renumber.duplicate", values: { reference: "K3" }, error: true });
    expect(renumberCaption([row("empty", "")])).toMatchObject({ key: "deviceRef.empty", canRun: false });
  });

  // ja: 変更が無いときと対象が無いときは、実行できない
  it("blocks the run when nothing changes or nothing is listed", () => {
    expect(renumberCaption([row("same")])).toMatchObject({ key: "renumber.noChange", error: false, canRun: false });
    expect(renumberCaption([])).toMatchObject({ key: null, canRun: false });
  });
});

describe("thermal relay symbols", () => {
  // ja: サーマルリレーの接点は、ヒータと同じ参照記号にすると1台になる
  it("lets a lone thermal contact join the heater", () => {
    const heater = sym("h1", "d1", "F1", "thermal_overload_3p");
    const lone = sym("t1", "d9", "F9", "thermal_overload_contact_nc");
    const p = { sheets: [sheet("s1", [heater, lone])], devices: { d1: dev("d1", "F1"), d9: dev("d9", "F9") } } as unknown as Project;
    expect(joinsDevice(p, lone, "F1")).toBe(true);
  });
});
