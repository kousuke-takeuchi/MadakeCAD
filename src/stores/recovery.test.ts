// 自動保存と復元のストアの仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick } from "vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import {
  ipc,
  type AutosaveEntry,
  type BackupCandidate,
  type FileState,
  type Patch,
  type Project,
} from "../ipc";
import { useDocumentStore } from "./document";
import { useProjectFileStore, type RecentStorage } from "./projectFile";
import { useRecoveryStore } from "./recovery";
import { defaultSettings, useSettingsStore } from "./settings";
import { useToastsStore } from "./toasts";

const MINUTE = 60_000;
const summary = { sheets: 1, parts: 2, wires: 3 };
const memory: RecentStorage = { get: () => [], set() {} };

function project(name = "panel"): Project {
  return { format_version: 2, name, wire_parts: [], plc_assignments: [], sheets: [] };
}

function replaced(revision: number): Patch {
  return { revision, ops: [{ op: "project_replaced", project: project() }] };
}

function edit() {
  const doc = useDocumentStore();
  doc.applyPatch({ revision: doc.revision + 1, ops: [{ op: "wire_parts_replaced", wire_parts: [] }] });
}

function entry(id: string, over: Partial<AutosaveEntry> = {}): AutosaveEntry {
  return {
    id,
    original_path: "/work/panel.mdkproj",
    project_name: "panel",
    saved_at: 100,
    summary,
    file_time: 90,
    file_summary: summary,
    readable: true,
    ...over,
  };
}

function meta(id: string) {
  return { id, original_path: null, project_name: "panel", saved_at: 100, summary };
}

const tick = (minutes: number) => vi.advanceTimersByTimeAsync(minutes * MINUTE);

beforeEach(() => {
  vi.restoreAllMocks();
  vi.useFakeTimers();
  setActivePinia(createPinia());
  useDocumentStore().project = project();
  useDocumentStore().revision = 1;
  useProjectFileStore().attach(memory);
  vi.spyOn(ipc, "writeAutosave").mockResolvedValue(meta("u-now"));
  vi.spyOn(ipc, "discardAutosave").mockResolvedValue();
  vi.spyOn(ipc, "listAutosaves").mockResolvedValue([]);
  vi.spyOn(ipc, "stageAutosave").mockResolvedValue();
  vi.spyOn(ipc, "stageBackup").mockResolvedValue();
  vi.spyOn(ipc, "restoreStaged").mockResolvedValue({
    patch: replaced(10),
    original_path: "/work/panel.mdkproj",
  });
  vi.spyOn(ipc, "saveProject").mockResolvedValue();
  vi.spyOn(ipc, "newProject").mockResolvedValue(replaced(20));
  useRecoveryStore().start();
});

afterEach(() => {
  useRecoveryStore().stop();
  vi.useRealTimers();
});

describe("recovery store: autosave timer", () => {
  // ja: 未保存の変更があるときだけ、5分ごとに自動保存する
  it("writes an autosave every five minutes only while there are unsaved changes", async () => {
    await tick(5);
    expect(ipc.writeAutosave).not.toHaveBeenCalled();
    edit();
    await tick(5);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    expect(ipc.writeAutosave).toHaveBeenCalledWith(null, 2);
    expect(useRecoveryStore().autosaved).toEqual({ revision: 2, time: 100 });
  });

  // ja: 前の自動保存から変更が無ければ、書き直さない
  it("does not rewrite when nothing changed since the last autosave", async () => {
    edit();
    await tick(10);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
  });

  // ja: 「自動保存する」をオフにすると、変更があっても書かない
  it("writes nothing when autosave is turned off", async () => {
    useSettingsStore().settings = { ...defaultSettings(), autosave_enabled: false };
    await nextTick();
    edit();
    await tick(60);
    expect(ipc.writeAutosave).not.toHaveBeenCalled();
  });

  // ja: 間隔を変えると、新しい間隔で自動保存する
  it("uses the new interval once it is changed", async () => {
    useSettingsStore().settings = { ...defaultSettings(), autosave_interval_min: 1 };
    await nextTick();
    edit();
    await tick(1);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
  });

  // ja: 自動保存に失敗したら、理由を知らせるトーストを1回だけ出す
  it("reports a failed autosave with one toast", async () => {
    vi.mocked(ipc.writeAutosave).mockRejectedValue(new Error("disk full"));
    edit();
    await tick(10);
    expect(useToastsStore().items).toHaveLength(1);
    expect(useRecoveryStore().autosaved).toBeNull();
  });

  // ja: 画面が図面の変化に追いついていなくて書けなかったときは、「自動保存済み」にせず、1秒後にもう一度書く
  it("tries again a second later when the window was behind the drawing", async () => {
    vi.mocked(ipc.writeAutosave).mockResolvedValueOnce("stale");
    edit();
    await tick(5);
    expect(useRecoveryStore().autosaved).toBeNull();
    expect(useToastsStore().items).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1000);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(2);
    expect(useRecoveryStore().autosaved).toEqual({ revision: 2, time: 100 });
  });
});

describe("recovery store: when the entry is removed", () => {
  async function autosaved() {
    edit();
    await tick(5);
  }

  /** 次の自動保存を、返した関数を呼ぶまで書き終わらないようにする。 */
  function slowWrite(id: string): () => void {
    let finish!: () => void;
    vi.mocked(ipc.writeAutosave).mockReturnValue(
      new Promise((resolve) => (finish = () => resolve(meta(id)))),
    );
    return () => finish();
  }

  // ja: 保存できたら、この図面の自動保存を削除する
  it("removes the entry after a successful save", async () => {
    await autosaved();
    await useProjectFileStore().saveAs("/work/a.mdkproj");
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-now");
    expect(useRecoveryStore().autosaved).toBeNull();
  });

  // ja: 保存に失敗したら自動保存を残し、失敗の状態にする。次の保存が成功すると解除する
  it("keeps the entry and marks the failure when saving fails", async () => {
    await autosaved();
    vi.mocked(ipc.saveProject).mockRejectedValueOnce(new Error("read only"));
    await expect(useProjectFileStore().saveAs("/work/a.mdkproj")).rejects.toThrow();
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
    expect(useRecoveryStore().saveFailed).toBe(true);
    await useProjectFileStore().saveAs("/work/b.mdkproj");
    expect(useRecoveryStore().saveFailed).toBe(false);
  });

  // ja: 新規作成で図面が入れ替わったら、前の図面の自動保存を削除する
  it("removes the entry after a new drawing replaced the old one", async () => {
    await autosaved();
    await useProjectFileStore().create("x");
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-now");
  });

  // ja: 画面の外から図面が入れ替わったときは、新しい図面を自動保存しても、保存しても、前の図面の自動保存を残す
  it("keeps the entry when the drawing is replaced from outside the window", async () => {
    await autosaved();
    useProjectFileStore().replacedFromOutside();
    edit();
    vi.mocked(ipc.writeAutosave).mockResolvedValue(meta("u-next"));
    await useRecoveryStore().writeNow();
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
    await useProjectFileStore().saveAs("/work/next.mdkproj");
    expect(vi.mocked(ipc.discardAutosave).mock.calls).toEqual([["u-next"]]);
  });

  // ja: 自動保存を書いている間に画面の外から図面が入れ替わっても、書き終わった前の図面の自動保存を残す
  it("keeps an autosave that was being written when the drawing was replaced from outside", async () => {
    const finish = slowWrite("u-late");
    edit();
    await tick(5);
    useProjectFileStore().replacedFromOutside();
    finish();
    await tick(0);
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
    expect(useRecoveryStore().autosaved).toBeNull();
  });

  // ja: 新規作成の知らせが画面の外からの入れ替えと同じ形で先に届いても、前の図面の自動保存を削除する
  it("removes the entry when the notice of the window's own New arrives first", async () => {
    const finish = slowWrite("u-late");
    edit();
    await tick(5);
    vi.mocked(ipc.newProject).mockImplementation(async () => {
      useProjectFileStore().replacedFromOutside();
      finish();
      await Promise.resolve();
      return replaced(20);
    });
    await useProjectFileStore().create("x");
    await tick(0);
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-late");
  });

  // ja: 自動保存を書いている間にウィンドウを閉じるときは、書き終わるのを待ってから削除する
  it("waits for an autosave being written and removes it when closing", async () => {
    const finish = slowWrite("u-late");
    edit();
    await tick(5);
    let closed = false;
    const closing = useRecoveryStore().closing().then(() => (closed = true));
    await tick(0);
    expect(closed).toBe(false);
    finish();
    await closing;
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-late");
  });

  // ja: 前回の起動で残った自動保存は、同じファイルを開いて編集し保存しても、削除しない
  it("does not remove a leftover of an earlier run when the same file is saved", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-left")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    recovery.later();
    useProjectFileStore().path = "/work/panel.mdkproj";
    await autosaved();
    await useProjectFileStore().save();
    expect(vi.mocked(ipc.discardAutosave).mock.calls).toEqual([["u-now"]]);
    expect(recovery.entries.map((e) => e.id)).toEqual(["p-left"]);
  });

  // ja: ウィンドウを閉じることが確定したら、この図面の自動保存を削除する
  it("removes the entry when closing is confirmed", async () => {
    await autosaved();
    await useRecoveryStore().closing();
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-now");
  });

  // ja: いまの図面の自動保存を破棄すると、「自動保存済み」ではなくなる
  it("is no longer autosaved after its own entry is discarded", async () => {
    await autosaved();
    await useRecoveryStore().discard(["u-now"]);
    expect(useRecoveryStore().autosaved).toBeNull();
  });

  // ja: 保存が終わったあとに書き終わった自動保存は、残さず削除する
  it("removes an autosave that finishes after the save did", async () => {
    const finish = slowWrite("u-late");
    edit();
    await tick(5);
    await useProjectFileStore().saveAs("/work/a.mdkproj");
    finish();
    await tick(0);
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-late");
    expect(useRecoveryStore().autosaved).toBeNull();
  });
});

describe("recovery store: startup dialog", () => {
  // ja: 自動保存が残っていなければ、起動時にダイアログを出さない
  it("opens no dialog when nothing is left over", async () => {
    await useRecoveryStore().checkStartup();
    expect(useRecoveryStore().dialogOpen).toBe(false);
  });

  // ja: 自動保存が残っていれば、起動時に1回だけダイアログを出し、読めるものにすべてチェックを付ける
  it("opens the dialog once when entries exist, with the readable ones checked", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([
      entry("p-bad", { readable: false, summary: null }),
      entry("p-ok"),
    ]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    expect(recovery.dialogOpen).toBe(true);
    expect(recovery.checked).toEqual(["p-ok"]);
    expect(recovery.selectedId).toBe("p-ok");
    recovery.later();
    await recovery.checkStartup();
    expect(recovery.dialogOpen).toBe(false);
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
  });

  // ja: 読み込めない行はチェックできず、復元もできない
  it("cannot check or restore an unreadable row", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-bad", { readable: false })]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    recovery.toggle("p-bad");
    expect(recovery.checked).toEqual([]);
    expect(await recovery.restore("p-bad", async () => true)).toBe(false);
    expect(ipc.stageAutosave).not.toHaveBeenCalled();
  });

  // ja: 破棄すると指定した自動保存を削除し、残りが無くなればダイアログを閉じる
  it("discards the chosen entries and closes when none are left", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a"), entry("p-b")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    await recovery.discard(["p-a"]);
    expect(recovery.entries.map((e) => e.id)).toEqual(["p-b"]);
    expect(recovery.dialogOpen).toBe(true);
    await recovery.discard(["p-b"]);
    expect(recovery.dialogOpen).toBe(false);
  });
});

describe("recovery store: restore", () => {
  // ja: 復元した図面は、元の保存先を持つ未保存の状態で開き、自動保存はまだ残る
  it("opens the restored drawing as unsaved with its original path", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    expect(await recovery.restore("p-a", async () => true)).toBe(true);
    const file = useProjectFileStore();
    expect(file.path).toBe("/work/panel.mdkproj");
    expect(file.dirty).toBe(true);
    expect(ipc.saveProject).not.toHaveBeenCalled();
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
    expect(recovery.dialogOpen).toBe(false);
    await useProjectFileStore().saveAs("/work/panel.mdkproj");
    expect(vi.mocked(ipc.discardAutosave).mock.calls.flat().sort()).toEqual(["p-a", "u-now"]);
  });

  // ja: 復元した図面を保存しないで閉じると、復元に使った自動保存は残り、次の起動時にまた選べる
  it("keeps the restored entry when the restored drawing is closed without saving", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    await recovery.restore("p-a", async () => true);
    await recovery.closing();
    expect(vi.mocked(ipc.discardAutosave).mock.calls).toEqual([["u-now"]]);
  });

  // ja: 確認でキャンセルしたあとに別の行を復元すると、あとで選んだ内容を読み直して開く
  it("reads the newly chosen entry after an earlier restore was cancelled", async () => {
    edit();
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a"), entry("p-b")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    await recovery.restore("p-a", async () => false);
    await recovery.restore("p-b", async () => true);
    expect(vi.mocked(ipc.stageAutosave).mock.calls).toEqual([["p-a"], ["p-b"]]);
    expect(ipc.restoreStaged).toHaveBeenCalledTimes(1);
    expect(vi.mocked(ipc.stageAutosave).mock.invocationCallOrder[1]).toBeLessThan(
      vi.mocked(ipc.restoreStaged).mock.invocationCallOrder[0],
    );
  });

  // ja: 画面に未保存の印がまだ出ていなくても、入れ替えの前に必ず確認へ回す (最新の状態で判断する)
  it("always lets the confirmation decide, even when the window shows nothing unsaved", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    expect(await recovery.restore("p-a", async () => false)).toBe(false);
    expect(ipc.restoreStaged).not.toHaveBeenCalled();
  });

  // ja: 未保存の変更の確認でキャンセルすると、図面は入れ替わらない
  it("replaces nothing when the unsaved-changes confirmation is cancelled", async () => {
    edit();
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    const confirm = vi.fn(async () => false);
    expect(await recovery.restore("p-a", confirm)).toBe(false);
    expect(confirm).toHaveBeenCalled();
    expect(ipc.restoreStaged).not.toHaveBeenCalled();
    expect(recovery.dialogOpen).toBe(true);
  });

  // ja: 確認で「保存」して自動保存が消えても、復元した内容をすぐに自動保存し直す
  it("writes the restored content again even if saving removed the entry", async () => {
    edit();
    await tick(5);
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    vi.mocked(ipc.writeAutosave).mockClear().mockResolvedValue(meta("p-a"));
    await recovery.restore("p-a", async () => {
      await useProjectFileStore().saveAs("/work/panel.mdkproj");
      return true;
    });
    expect(ipc.writeAutosave).toHaveBeenCalledWith("/work/panel.mdkproj", 10);
  });

  // ja: 読み込みに失敗したら、図面は変えずに理由をトーストで知らせる
  it("shows why and changes nothing when the content cannot be read", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    vi.mocked(ipc.stageAutosave).mockRejectedValue(new Error("broken"));
    const recovery = useRecoveryStore();
    await recovery.checkStartup();
    expect(await recovery.restore("p-a", async () => true)).toBe(false);
    expect(ipc.restoreStaged).not.toHaveBeenCalled();
    expect(useToastsStore().items[0].kind).toBe("err");
  });
});

describe("recovery store: restore from backup", () => {
  const candidates: BackupCandidate[] = [
    { kind: "current", id: null, time: 30, summary, readable: true },
    { kind: "bak", id: null, time: 10, summary, readable: true },
    { kind: "autosave", id: "p-a", time: 40, summary, readable: true },
  ];

  // ja: 「バックアップから復元」は1つ前の保存を最初に選んだ状態で開く
  it("opens with the previous save selected", async () => {
    vi.spyOn(ipc, "listBackups").mockResolvedValue(candidates);
    useProjectFileStore().path = "/work/panel.mdkproj";
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(recovery.backup?.selected).toBe("bak");
  });

  // ja: 選んだバックアップを、元の保存先を持つ未保存の状態で開き、ファイルには書かない
  it("opens the chosen backup as unsaved without writing the file", async () => {
    vi.spyOn(ipc, "listBackups").mockResolvedValue(candidates);
    useProjectFileStore().path = "/work/panel.mdkproj";
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(await recovery.restoreBackup(async () => true)).toBe(true);
    expect(ipc.stageBackup).toHaveBeenCalledWith("/work/panel.mdkproj", "bak");
    expect(useProjectFileStore().dirty).toBe(true);
    expect(ipc.saveProject).not.toHaveBeenCalled();
    expect(ipc.writeAutosave).not.toHaveBeenCalled();
    expect(recovery.backup).toBeNull();
  });

  // ja: 自動保存を選んで復元すると、自動保存がオフでも、次に保存したときにその自動保存を削除する
  it("removes the restored autosave on the next save even with autosave off", async () => {
    vi.spyOn(ipc, "listBackups").mockResolvedValue(candidates);
    useSettingsStore().settings = { ...defaultSettings(), autosave_enabled: false };
    useProjectFileStore().path = "/work/panel.mdkproj";
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    recovery.selectBackup("autosave");
    await recovery.restoreBackup(async () => true);
    expect(ipc.stageAutosave).toHaveBeenCalledWith("p-a");
    expect(ipc.stageBackup).not.toHaveBeenCalled();
    await useProjectFileStore().saveAs("/work/panel.mdkproj");
    expect(ipc.discardAutosave).toHaveBeenCalledWith("p-a");
  });

  // ja: 読み込めないバックアップは選べない
  it("cannot select an unreadable backup", async () => {
    vi.spyOn(ipc, "listBackups").mockResolvedValue([
      candidates[0],
      { kind: "bak", id: null, time: 10, summary: null, readable: false },
    ]);
    useProjectFileStore().path = "/work/panel.mdkproj";
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(recovery.backup?.selected).toBe("current");
    recovery.selectBackup("bak");
    expect(recovery.backup?.selected).toBe("current");
  });

  // ja: 一度も保存していない図面では、残っている自動保存があれば「図面の復元」を開く
  it("opens the recovery dialog from the ribbon when the drawing has no file", async () => {
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("p-a")]);
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(recovery.dialogOpen).toBe(true);
    expect(recovery.backup).toBeNull();
  });

  // ja: 一度も保存していない図面では、いま開いている図面自身の自動保存は一覧に出さない
  it("does not list the open drawing's own autosave", async () => {
    edit();
    await tick(5);
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("u-now", { original_path: null })]);
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(recovery.dialogOpen).toBe(false);
    expect(recovery.entries).toEqual([]);
    expect(useToastsStore().items[0].kind).toBe("info");
  });

  // ja: 自動保存を書いている間に「バックアップから復元」を開いても、いま開いている図面自身の自動保存は出さない
  it("does not list the open drawing's autosave that is still being written", async () => {
    let finish!: () => void;
    vi.mocked(ipc.writeAutosave).mockReturnValue(
      new Promise((resolve) => (finish = () => resolve(meta("u-now")))),
    );
    edit();
    await tick(5);
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("u-now", { original_path: null })]);
    const recovery = useRecoveryStore();
    const opening = recovery.openFromRibbon();
    finish();
    await opening;
    expect(recovery.dialogOpen).toBe(false);
  });

  // ja: 画面の外から図面が入れ替わると、残した前の図面の自動保存を、再起動しなくても一覧で選べる
  it("offers the kept entry without a restart after a replacement from outside", async () => {
    edit();
    await tick(5);
    vi.mocked(ipc.listAutosaves).mockResolvedValue([entry("u-now", { original_path: null })]);
    const recovery = useRecoveryStore();
    useProjectFileStore().replacedFromOutside();
    await tick(0);
    expect(recovery.entries.map((e) => e.id)).toEqual(["u-now"]);
    expect(recovery.dialogOpen).toBe(false);
    await recovery.openFromRibbon();
    expect(recovery.dialogOpen).toBe(true);
    expect(recovery.atStartup).toBe(false);
  });

  // ja: 一度も保存していない図面で自動保存も無ければ、バックアップが無いことを知らせる
  it("explains that there is no backup for a drawing never saved", async () => {
    const recovery = useRecoveryStore();
    await recovery.openFromRibbon();
    expect(recovery.dialogOpen).toBe(false);
    expect(useToastsStore().items[0].kind).toBe("info");
  });
});

describe("recovery store: 編集の回数と、画面の外の保存", () => {
  const state = (over: Partial<FileState>): FileState => ({
    recovery_id: "d1",
    serial: 1,
    revision: useDocumentStore().revision,
    path: "/work/panel.mdkproj",
    unsaved: true,
    ...over,
  });

  /** 編集を`n`回行い、監視が動くのを待つ。 */
  async function edits(n: number) {
    for (let i = 0; i < n; i++) edit();
    await nextTick();
    await vi.advanceTimersByTimeAsync(0);
  }

  // ja: 時間を待たず、50回の編集がたまると自動保存する
  it("writes an autosave after fifty edits without waiting for the timer", async () => {
    await edits(49);
    expect(ipc.writeAutosave).not.toHaveBeenCalled();
    await edits(1);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    await edits(49);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    await edits(1);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(2);
  });

  // ja: madake save などで画面の外から保存されたら、この図面の自動保存は削除する
  it("removes the autosave of a drawing that is saved from outside the window", async () => {
    const file = useProjectFileStore();
    file.apply(state({}));
    edit();
    await tick(5);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    file.apply(state({ serial: 2, unsaved: false }));
    await vi.advanceTimersByTimeAsync(0);
    expect(ipc.discardAutosave).toHaveBeenCalledWith("u-now");
  });

  // ja: 画面にある新しい編集より前の版の「未保存なし」の知らせでは、自動保存を削除しない
  it("keeps the autosave when the notice with nothing unsaved is older than the edits in the window", async () => {
    const file = useProjectFileStore();
    file.apply(state({}));
    edit();
    const saved = useDocumentStore().revision;
    edit();
    await tick(5);
    file.apply(state({ serial: 2, revision: saved, unsaved: false }));
    await vi.advanceTimersByTimeAsync(0);
    expect(file.dirty).toBe(true);
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
  });

  // ja: 保存の間に届いた編集は、保存した後すぐに自動保存し直す (古い自動保存だけを残さない)
  it("autosaves edits that arrived during a save, instead of only deleting the autosave", async () => {
    edit();
    await tick(5);
    vi.mocked(ipc.writeAutosave).mockClear().mockResolvedValue(meta("u-next"));
    vi.mocked(ipc.saveProject).mockImplementation(async () => edit());
    await useProjectFileStore().saveAs("/work/a.mdkproj");
    await vi.advanceTimersByTimeAsync(0);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    expect(useRecoveryStore().autosaved?.revision).toBe(useDocumentStore().revision);
    expect(vi.mocked(ipc.discardAutosave).mock.calls).toEqual([["u-now"]]);
  });

  // ja: 自動保存を削除している途中に次の自動保存が始まっても、削除が終わってから書く (書いた内容が消えない)
  it("writes a new autosave only after a removal in progress has finished", async () => {
    edit();
    await tick(5);
    vi.mocked(ipc.writeAutosave).mockClear();
    let removed!: () => void;
    vi.mocked(ipc.discardAutosave).mockReturnValue(new Promise((resolve) => (removed = resolve)));
    await useProjectFileStore().saveAs("/work/a.mdkproj");
    edit();
    await tick(5);
    expect(ipc.writeAutosave).not.toHaveBeenCalled();
    removed();
    await vi.advanceTimersByTimeAsync(0);
    expect(ipc.writeAutosave).toHaveBeenCalledTimes(1);
    expect(useRecoveryStore().autosaved?.revision).toBe(useDocumentStore().revision);
  });

  // ja: 別の図面の「未保存なし」の知らせでは、前の図面の自動保存を削除しない
  it("keeps the autosave when the notice with nothing unsaved is about another drawing", async () => {
    const file = useProjectFileStore();
    file.apply(state({}));
    edit();
    await tick(5);
    file.apply(state({ serial: 2, recovery_id: "d2", unsaved: false }));
    await vi.advanceTimersByTimeAsync(0);
    expect(ipc.discardAutosave).not.toHaveBeenCalled();
  });
});
