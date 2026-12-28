// プロパティの「電位」と「電位の一覧」の表示 (画面39) の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import type { Entity, PotentialRow } from "../ipc";
import { usePotentialsStore } from "../stores/potentials";
import PotentialPanel from "./PotentialPanel.vue";
import PotentialSection from "./PotentialSection.vue";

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
});

const ref = (entity_id: string) => ({ sheet_id: "s1", entity_id });
const row = (name: string, over: Partial<PotentialRow> = {}): PotentialRow => ({
  name,
  sheets: ["電源回路", "制御回路"],
  kind: "dc",
  pole: "plus",
  nominal_v: 24,
  system: "dc",
  supplies: ["PS1"],
  origin: "entered",
  labels: [ref("l1")],
  sheet_ids: ["s1"],
  wires: { s1: ["w1"] },
  targets: [ref("l1")],
  unnamed: false,
  first_pin: null,
  facts: [],
  ...over,
});
const unset = (name: string, over: Partial<PotentialRow> = {}) =>
  row(name, { kind: "unknown", pole: null, nominal_v: null, system: null, supplies: [], origin: "unknown", ...over });
const conflicted = row("P24", {
  conflicted: true,
  kind: "unknown",
  facts: [
    { kind: "dc", pole: "plus", nominal_v: 24, entered: true, source: "net_label", name: "P24", pin: "", sheet_id: "s1", sheet_name: "電源回路", zone: "B2", entity_id: "l2" },
    { kind: "ac", pole: "l1", nominal_v: 200, entered: false, source: "pin", name: "PS2", pin: "L1", sheet_id: "s1", sheet_name: "入出力", zone: "C4", entity_id: "g1" },
  ],
});

function load(...rows: PotentialRow[]) {
  const store = usePotentialsStore();
  store.rows = rows;
  store.revision = 0;
  return store;
}

const label = (potential?: string): Entity => ({
  kind: "net_label",
  id: "l1",
  at: { x: 0, y: 0 },
  name: "P24",
  rotation: 0,
  attrs: potential ? { potential } : {},
});
const wire = { kind: "wire", id: "w1" } as Entity;

const section = (entity: Entity, markName?: string) =>
  renderToString(createSSRApp(PotentialSection as Component, { sheetId: "s1", entity, markName }).use(pinia).use(i18n));
const panel = () =>
  renderToString(createSSRApp(PotentialPanel).provide("controller", { reveal: () => {} }).use(pinia).use(i18n));

describe("potential section of the properties", () => {
  // ja: 直流の指定は、種類、極・相、公称電圧、系統、供給元と「入力」を表示する
  it("shows an entered DC potential with its system and supply", async () => {
    load(row("P24"));
    const html = await section(label('{"kind":"dc","nominal_v":24,"pole":"plus"}'));
    for (const text of ["種類", "極・相", "公称電圧", "系統", "供給元", "PS1", "入力"]) expect(html).toContain(text);
    expect(html).not.toContain("決定した電位");
  });

  // ja: 保護接地と信号には、極・相と公称電圧の欄を表示しない
  it("has no pole or voltage field for protective earth", async () => {
    load(row("PE", { kind: "pe", pole: null, nominal_v: null, system: null, supplies: [] }));
    const html = await section(label('{"kind":"pe"}'));
    expect(html).not.toContain("極・相");
    expect(html).not.toContain("公称電圧");
  });

  // ja: 三相交流には、公称電圧が線間電圧であることを表示する
  it("says that the nominal voltage of three phases is the line voltage", async () => {
    load(row("R", { kind: "ac", pole: "l1", nominal_v: 200, system: "ac3" }));
    const html = await section(label('{"kind":"ac","nominal_v":200,"pole":"l1"}'));
    expect(html).toContain("三相交流の公称電圧は線間電圧です。");
  });

  // ja: 指定がなく電源から決まるネットは、決定した電位と供給元を表示する
  it("shows the potential decided from the supply when none is entered", async () => {
    load(row("P24", { origin: "supply", pole: "minus", nominal_v: 0 }));
    const html = await section(label());
    expect(html).toContain("決定した電位");
    expect(html).toContain("直流 − 0 V");
    expect(html).toContain("電源の端子につながるため、電位が決まっています。");
  });

  // ja: 決定できないネットは「未設定」と、種類を選ぶ案内を表示する
  it("says that the potential cannot be decided from the net name", async () => {
    load(unset("P24"));
    const html = await section(label());
    expect(html).toContain("未設定");
    expect(html).toContain("ネット名からは電位を決めません。種類を選択してください。");
  });

  // ja: 交流の負の電圧は、誤りを表示する
  it("shows the error for a negative AC voltage", async () => {
    load(unset("P24"));
    const html = await section(label('{"kind":"ac","nominal_v":-200,"pole":"l2"}'));
    expect(html).toContain("公称電圧は 0 以上の数値を入力してください。");
  });

  // ja: 不一致のネットは、ほかの指定と「電位の一覧で確認」を表示する
  it("lists the other specifications of a mismatched net", async () => {
    load(conflicted);
    const html = await section(label('{"kind":"dc","nominal_v":24,"pole":"plus"}'));
    expect(html).toContain("このネットの電位が一致していません。 ほかの指定: 交流 L1 200 V (入出力のPS2 のピン L1)");
    expect(html).toContain("電位の一覧で確認");
  });

  // ja: 電源の印は、ネット名の区分も表示する
  it("adds the net name section for a power mark", async () => {
    load();
    const html = await section(label(), "CONTROL_POWER_P24_BACKUP_01");
    expect(html).toContain("ネット名");
    expect(html).toContain('title="CONTROL_POWER_P24_BACKUP_01"');
  });

  // ja: 配線を選ぶと、ネット名と電位を表示するだけで、入力欄はない
  it("only shows the potential for a wire", async () => {
    load(row("P24"));
    const html = await section(wire);
    expect(html).toContain("直流 + 24 V");
    expect(html).not.toContain("<select");
    expect(html).not.toContain("<input");
  });

  // ja: ラベルのないネットの配線は、ネットラベルの配置を案内する
  it("tells to place a label when the wire's net has none", async () => {
    load(unset("N001", { labels: [], unnamed: true }));
    const html = await section(wire);
    expect(html).toContain("なし");
    expect(html).toContain("ネットラベルを配置すると、電位を設定できます。");
  });
});

describe("potential list panel", () => {
  const open = (...rows: PotentialRow[]) => {
    const store = load(...rows);
    store.panelOpen = true;
    return store;
  };

  // ja: 閉じている間は何も表示しない
  it("renders nothing while closed", async () => {
    load(row("P24"));
    expect(await panel()).not.toContain("電位の一覧");
  });

  // ja: ネットの数、未設定の数、列の見出し、名前のないネットのピンを表示する
  it("lists the nets with counts, columns and the pin of an unnamed net", async () => {
    open(row("P24"), unset("N001", { unnamed: true, first_pin: "K1:13", labels: [] }));
    const html = await panel();
    for (const text of ["2 ネット", "未設定 1", "決定の方法", "供給元", "ネット名なし (K1:13)", "24 V", "電源回路、制御回路"]) {
      expect(html).toContain(text);
    }
    expect(html).not.toContain("不一致");
  });

  // ja: 不一致は先頭に表示し、最初の不一致は内訳と「図面で表示」を開いた状態にする
  it("puts a mismatch first and opens it", async () => {
    open(row("N24"), conflicted);
    const html = await panel();
    expect(html).toContain("不一致 1");
    expect(html).toContain("ネットの電位が一致していません。同じ電位にそろえてください。");
    expect(html).toContain("電源回路 · B2 のネットラベル「P24」");
    expect(html).toContain("図面で表示");
    expect(html.indexOf(">P24<")).toBeLessThan(html.indexOf(">N24<"));
  });

  // ja: 「未設定」で絞り込むと、表示していない件数を知らせる
  it("says how many rows the filter hides", async () => {
    open(row("P24"), unset("SIG1")).only = "unset";
    const html = await panel();
    expect(html).toContain("絞り込みにより 1 件を表示していません。");
    expect(html).not.toContain(">P24<");
  });

  // ja: ネットがないときは、配線を作図すると表示することを知らせる
  it("says there are no nets yet", async () => {
    open();
    const html = await panel();
    expect(html).toContain("ネットがありません。配線を作図すると、ここに表示します。");
    expect(html).not.toContain("0 ネット");
  });
});
