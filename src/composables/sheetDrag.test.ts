// シートの並べ替えのドラッグの仕様。
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createPinia, setActivePinia } from "pinia";
import { effectScope, type EffectScope } from "vue";
import { ipc, type Command, type Patch } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useSheetOpsStore } from "../stores/sheetOps";
import { useSheetDrag } from "./sheetDrag";

let sent: Command[] = [];
let scope: EffectScope;
let start: ReturnType<typeof useSheetDrag>["start"];

/** 高さ20の行が縦に3つ並ぶ。 */
const rows = [0, 20, 40].map((top) => ({ getBoundingClientRect: () => ({ top, height: 20, left: 0, width: 100 }) }));
const row = { parentElement: { querySelectorAll: () => rows } };

const send = (type: string, props: object = {}) => {
  const ev = Object.assign(new Event(type, { cancelable: true }), { clientX: 0, buttons: 1, ...props });
  window.dispatchEvent(ev);
};
const press = (id: string, clientY: number) => start({ button: 0, currentTarget: row, clientX: 0, clientY } as never, id);

beforeEach(() => {
  setActivePinia(createPinia());
  vi.stubGlobal("window", new EventTarget());
  sent = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command: Command) => {
    sent.push(command);
    return { revision: 2, ops: [] } as Patch;
  });
  useDocumentStore().project = { sheets: ["s1", "s2", "s3"].map((id) => ({ id, name: id, entities: {} })) } as never;
  scope = effectScope();
  scope.run(() => ({ start } = useSheetDrag("tree")));
});
afterEach(() => {
  scope.stop();
  vi.unstubAllGlobals();
});

describe("dragging a sheet", () => {
  // ja: 行をドラッグして離すと、青い線の位置へ移動する
  it("moves the sheet to the marked position when released", () => {
    press("s3", 50);
    send("pointermove", { clientY: 5 });
    expect(useSheetOpsStore().drag).toEqual({ id: "s3", where: "tree", gap: 0 });
    send("pointerup");
    expect(sent).toEqual([{ type: "move_sheet", sheet_id: "s3", index: 0 }]);
  });

  // ja: ドラッグ中にEscを押すと取り消し、離しても移動しない
  it("moves nothing after Esc", () => {
    press("s3", 50);
    send("pointermove", { clientY: 5 });
    send("keydown", { key: "Escape" });
    expect(useSheetOpsStore().drag).toBeNull();
    send("pointermove", { clientY: 8 });
    send("pointerup");
    expect(sent).toEqual([]);
  });

  // ja: 4px未満の動きはクリックとして扱い、移動しない
  it("treats a movement under 4 px as a click", () => {
    press("s2", 30);
    send("pointermove", { clientY: 33 });
    send("pointerup");
    expect(useSheetOpsStore().drag).toBeNull();
    expect(sent).toEqual([]);
  });

  // ja: ウィンドウの外でボタンを離してから戻ると、ドラッグを取り消す
  it("cancels when the button was released outside the window", () => {
    press("s3", 50);
    send("pointermove", { clientY: 5 });
    send("pointermove", { clientY: 5, buttons: 0 });
    expect(useSheetOpsStore().drag).toBeNull();
    send("pointerup");
    expect(sent).toEqual([]);
  });
});
