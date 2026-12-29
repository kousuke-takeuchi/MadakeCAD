// F2キーの割り当ての仕様: 1回押したときに動くのは、1つの操作だけ。
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createPinia, setActivePinia } from "pinia";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import { useUiStore } from "../stores/ui";
import { useWireNumbersStore } from "../stores/wireNumbers";
import { runF2 } from "./f2Key";

function select(...ids: string[]) {
  useDocumentStore().selection = new Set(ids);
}

/** F2を押す。`taken`は、押した場所の操作が受け取り済みのとき。 */
function press(taken = false) {
  const ev = new Event("keydown", { cancelable: true });
  if (taken) ev.preventDefault();
  runF2(ev as KeyboardEvent);
}

beforeEach(() => {
  setActivePinia(createPinia());
  const store = useDocumentStore();
  const entities = { w1: { id: "w1", kind: "wire" }, k1: { id: "k1", kind: "symbol" } };
  store.project = { sheets: [{ id: "s1", name: "制御回路", entities }] } as never;
  store.activeSheetId = "s1";
  useUiStore().propertiesOpen = false;
});

describe("the F2 key", () => {
  // ja: 配線を選択してF2を押すと、プロパティの線番の欄へ移動し、シート名は変更しない
  it("goes to the wire number of the selected wire and leaves the sheet name alone", () => {
    select("w1");
    press();
    expect(useWireNumbersStore().focusRequest).toBe(1);
    expect(useUiStore().propertiesOpen).toBe(true);
    expect(useSheetOpsStore().renaming).toBeNull();
  });

  // ja: 何も選択せずにF2を押すと、表示中のシートの名前を変更し、プロパティは開かない
  it("renames the sheet shown when nothing is selected, without opening the properties", () => {
    press();
    expect(useSheetOpsStore().renaming).toMatchObject({ id: "s1", where: "tree" });
    expect(useWireNumbersStore().focusRequest).toBe(0);
    expect(useUiStore().propertiesOpen).toBe(false);
  });

  // ja: 配線と部品を一緒に選択しているときのF2は、表示中のシートの名前を変更する
  it("renames the sheet shown when a wire and a part are selected together", () => {
    select("w1", "k1");
    press();
    expect(useSheetOpsStore().renaming).toMatchObject({ id: "s1" });
    expect(useWireNumbersStore().focusRequest).toBe(0);
  });

  // ja: デバイスタブの行でF2を押したときは、参照記号の変更だけが動き、シート名や線番の操作は動かない
  it("does nothing more when a device row has already taken the key", () => {
    select("w1");
    press(true);
    expect(useWireNumbersStore().focusRequest).toBe(0);
    expect(useSheetOpsStore().renaming).toBeNull();
  });

  // ja: 図面を開いていないときにF2を押しても、何も起こらない
  it("does nothing without a drawing", () => {
    useDocumentStore().project = null;
    press();
    expect(useSheetOpsStore().renaming).toBeNull();
    expect(useWireNumbersStore().focusRequest).toBe(0);
  });
});
