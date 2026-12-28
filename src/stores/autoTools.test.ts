// 配線の引き直しと部品の並べ直しの仕様。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { keepImeEscape, parseNets, parseWidth, widthError } from "../components/autoTools";
import { i18n } from "../i18n";
import { ipc, type RerouteReply } from "../ipc";
import { useAutoToolsStore } from "./autoTools";
import { useDocumentStore } from "./document";
import { useToastsStore } from "./toasts";

const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});

const reply = (extra: Partial<RerouteReply> = {}): RerouteReply => ({
  rerouted: ["P24"], unchanged: [], wires: { target: 22, changed: 18 }, no_route_wires: [], kept_wires: [], revision: 2, ...extra,
});

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
  const doc = useDocumentStore();
  doc.project = {
    sheets: [
      { id: "s1", name: "制御回路", entities: { w1: { kind: "wire" }, t1: { kind: "text" } } },
      { id: "p1", name: "盤", kind: "panel", entities: {} },
    ],
  } as never;
  doc.activeSheetId = "s1";
  doc.revision = 2;
  vi.spyOn(ipc, "getNetlist").mockResolvedValue([{ name: "P24" }, { name: "N24" }] as never);
});

async function openReroute() {
  const tools = useAutoToolsStore();
  tools.openReroute();
  await vi.waitFor(() => expect(tools.sheetNets).not.toBeNull());
  return tools;
}

describe("auto tools input", () => {
  // ja: ネット名は「,」「、」「，」で区切り、空と重複を除く
  it("splits net names at commas of either width", () => {
    expect(parseNets(" P24、N24, P24，,")).toEqual(["P24", "N24"]);
  });

  // ja: 通り道の幅は全角の数字も読み、2.5 mm の倍数と範囲を確かめる
  it("reads the lane width and reports what is wrong with it", () => {
    expect(parseWidth("１０")).toBe(10);
    expect(widthError("7.5")).toBe("");
    expect(widthError("12")).toBe("multiple");
    expect(widthError("abc")).toBe("number");
    expect(widthError("")).toBe("number");
    expect(widthError("0")).toBe("range");
    expect(widthError("52.5")).toBe("range");
  });

  // ja: 日本語入力の変換中のEscは、ダイアログに伝えない
  it("keeps the Escape of an IME composition away from the dialog", () => {
    const stop = vi.fn();
    keepImeEscape({ key: "Escape", isComposing: true, keyCode: 229, stopPropagation: stop } as never);
    keepImeEscape({ key: "Escape", isComposing: false, keyCode: 27, stopPropagation: stop } as never);
    expect(stop).toHaveBeenCalledTimes(1);
  });
});

describe("reroute dialog", () => {
  // ja: 配線を選んでいないと「選択した配線」は実行できない
  it("cannot reroute the selection without a selected wire", async () => {
    const tools = await openReroute();
    useDocumentStore().selection = new Set(["t1"]);
    tools.target = "selected";
    expect(tools.selectedWires).toEqual([]);
    expect(tools.canReroute).toBe(false);
  });

  // ja: シートにないネット名は実行できない
  it("cannot reroute a net the sheet does not have", async () => {
    const tools = await openReroute();
    tools.target = "nets";
    tools.netsText = "P24, P48";
    expect(tools.badNets).toEqual(["P48"]);
    expect(tools.canReroute).toBe(false);
  });

  // ja: 選んだ配線だけを渡し、結果を本数で知らせる
  it("sends the selected wires and reports the counts", async () => {
    const call = vi.spyOn(ipc, "rerouteWires").mockResolvedValue(reply());
    const tools = await openReroute();
    useDocumentStore().selection = new Set(["w1", "t1"]);
    tools.target = "selected";
    await tools.reroute();
    expect(call).toHaveBeenCalledWith("s1", [], ["w1"]);
    const [toast] = useToastsStore().items;
    expect(toast.title).toBe("配線を引き直しました");
    expect(toast.body).toBe("22 本のうち 18 本を変更しました。");
    expect(tools.open).toBeNull();
  });

  // ja: 経路が見つからない配線は警告で知らせ、選択できる
  it("warns about wires without a route and can select them", async () => {
    vi.spyOn(ipc, "rerouteWires").mockResolvedValue(reply({ no_route_wires: ["w1"] }));
    const tools = await openReroute();
    await tools.reroute();
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("warn");
    toast.actions![0].run();
    expect([...useDocumentStore().selection]).toEqual(["w1"]);
  });

  // ja: あとから図面が変わっていると、「元に戻す」はほかの編集を戻さない
  it("does not undo a later edit from the result", async () => {
    vi.spyOn(ipc, "rerouteWires").mockResolvedValue(reply());
    const undo = vi.fn();
    const tools = await openReroute();
    await tools.reroute();
    const doc = useDocumentStore();
    doc.undo = undo;
    doc.revision = 3;
    useToastsStore().items[0].actions![0].run();
    expect(undo).not.toHaveBeenCalled();
    expect(useToastsStore().items[useToastsStore().items.length - 1].kind).toBe("warn");
  });

  // ja: 実行中は二重に実行できず、閉じられない
  it("cannot run twice or close while running", async () => {
    let finish!: (r: RerouteReply) => void;
    const call = vi.spyOn(ipc, "rerouteWires").mockReturnValue(new Promise((r) => (finish = r)));
    const tools = await openReroute();
    const first = tools.reroute();
    await tools.reroute();
    tools.close();
    expect(tools.open).toBe("reroute");
    expect(call).toHaveBeenCalledTimes(1);
    finish(reply());
    await first;
  });

  // ja: 失敗すると理由を残して知らせ、ダイアログは開いたままにする
  it("reports a failure and stays open", async () => {
    vi.spyOn(ipc, "rerouteWires").mockRejectedValue("sheet not found");
    const tools = await openReroute();
    await tools.reroute();
    expect(useToastsStore().items[0].title).toBe("配線を引き直せませんでした");
    expect(tools.open).toBe("reroute");
    expect(tools.running).toBe(false);
  });

  // ja: 失敗の理由が日本語の文なら表示し、内部の英語の文は表示しない
  it.each([
    ["Link API 400: 計算中に別の図面へ置き換わったため、何も変更しませんでした。", "計算中に別の図面へ置き換わったため、何も変更しませんでした。"],
    ["lock poisoned", undefined],
  ])("shows only a reason the user can read: %s", async (raw, body) => {
    vi.spyOn(ipc, "rerouteWires").mockRejectedValue(new Error(raw));
    const tools = await openReroute();
    await tools.reroute();
    expect(useToastsStore().items[0].body).toBe(body);
  });

  // ja: 盤レイアウトシートでは、引き直しと並べ直しを開かない
  it("does not open on a panel layout sheet", () => {
    useDocumentStore().activeSheetId = "p1";
    const tools = useAutoToolsStore();
    tools.openReroute();
    tools.openArrange();
    expect(tools.open).toBeNull();
  });
});

describe("arrange dialog", () => {
  // ja: 2.5 mm の倍数でない幅では実行できない
  it("cannot run with a width that is not a multiple of 2.5", () => {
    const tools = useAutoToolsStore();
    tools.openArrange();
    tools.width = "11";
    expect(tools.canArrange).toBe(false);
  });

  // ja: 指定した幅で実行し、移動した数を知らせる。ラベル接続にしたネットがあれば警告にする
  it("arranges with the width and warns about labelled nets", async () => {
    const call = vi.spyOn(ipc, "arrangeSheet").mockResolvedValue({ moved: 3, routed: [], labelled: [{ net: "P24", label: "P24" }], revision: 3 });
    const tools = useAutoToolsStore();
    tools.openArrange();
    tools.width = "１５";
    await tools.arrange();
    expect(call).toHaveBeenCalledWith("s1", 15);
    const [toast] = useToastsStore().items;
    expect(toast.kind).toBe("warn");
    expect(toast.body).toContain("部品 3 個を移動しました。");
    expect(toast.body).toContain("1 本は、ラベル接続にしました。");
  });

  // ja: 何も変わらなければ、変更がないことを知らせる
  it("says when nothing changed", async () => {
    vi.spyOn(ipc, "arrangeSheet").mockResolvedValue({ moved: 0, routed: [], labelled: [] });
    const tools = useAutoToolsStore();
    tools.openArrange();
    await tools.arrange();
    expect(useToastsStore().items[0]).toMatchObject({ kind: "info", title: "変更はありません" });
  });
});
