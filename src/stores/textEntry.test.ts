// 作図領域の入力欄 (ネットラベルと文字) の確定と取り消しの仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Command, type Entity, type Project, type Sheet } from "../ipc";
import { useDocumentStore } from "./document";
import { useTextEntryStore } from "./textEntry";
import { useUiStore } from "./ui";

const label = { kind: "net_label", id: "l1", at: { x: 10, y: 10 }, name: "P24", rotation: 0, attrs: { tag: "right" } } as Extract<
  Entity,
  { kind: "net_label" }
>;
let sent: Command[];

beforeEach(() => {
  setActivePinia(createPinia());
  vi.restoreAllMocks();
  const doc = useDocumentStore();
  doc.project = { sheets: [{ id: "s1", entities: { l1: label } } as unknown as Sheet] } as unknown as Project;
  sent = [];
  vi.spyOn(ipc, "executeCommand").mockImplementation(async (command) => {
    sent.push(command);
    return { revision: 1, ops: [] };
  });
});

describe("text entry on the canvas", () => {
  // ja: 空白だけの名前は確定せず、入力を求める案内を出して入力欄を開いたままにする
  it("refuses a name of spaces only and stays open", async () => {
    const entry = useTextEntryStore();
    entry.openNew("net_label", "s1", { x: 0, y: 0 });
    entry.value = "  　 ";
    await entry.confirm();
    expect(entry.session).not.toBeNull();
    expect(entry.error).toBeTruthy();
    expect(sent).toHaveLength(0);
  });

  // ja: 空のまま入力欄を離れたときは、何も置かずに閉じる
  it("closes without adding anything when left blank", async () => {
    const entry = useTextEntryStore();
    entry.openNew("text", "s1", { x: 0, y: 0 });
    await entry.commit();
    expect(entry.session).toBeNull();
    expect(sent).toHaveLength(0);
  });

  // ja: 取り消すと図面は変わらない
  it("changes nothing when cancelled", async () => {
    const entry = useTextEntryStore();
    entry.openNew("text", "s1", { x: 0, y: 0 });
    entry.value = "A";
    entry.cancel();
    await entry.commit();
    expect(sent).toHaveLength(0);
  });

  // ja: 名前の変更はほかの属性を残して1回の編集になり、同じ名前なら編集しない
  it("renames a label in one edit and skips an unchanged name", async () => {
    const entry = useTextEntryStore();
    entry.openExisting("s1", label);
    await entry.commit();
    expect(sent).toHaveLength(0);
    entry.openExisting("s1", label);
    entry.value = "N24";
    await entry.commit();
    expect(sent).toEqual([{ type: "update_entity", sheet_id: "s1", entity: { ...label, name: "N24" } }]);
  });

  // ja: 古い入力欄の確定は、あとから開いた入力欄に影響しない
  it("ignores a late commit from a replaced editor", async () => {
    const entry = useTextEntryStore();
    entry.openNew("text", "s1", { x: 0, y: 0 });
    const old = entry.session!.id;
    entry.openNew("text", "s1", { x: 5, y: 5 });
    await entry.commit(old);
    expect(entry.session).not.toBeNull();
  });

  // ja: どこにもつながらないラベルを置いたときは、接続されていないことを知らせる
  it("warns when a new label is connected to nothing", async () => {
    const entry = useTextEntryStore();
    entry.openNew("net_label", "s1", { x: 0, y: 0 }, true);
    entry.value = "X1";
    await entry.commit();
    expect(useUiStore().lastMessage).toContain("X1");
  });
});
