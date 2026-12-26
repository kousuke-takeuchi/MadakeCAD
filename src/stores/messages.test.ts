// メッセージの一覧の仕様: 保持する件数、絞り込み、未読のエラー、コピーする文字列。
import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { setLocale } from "../i18n";
import { copyText, formatTime, MESSAGE_LIMIT, useMessagesStore } from "./messages";
import { useUiStore } from "./ui";
import { useToastsStore } from "./toasts";

beforeEach(() => {
  setActivePinia(createPinia());
  setLocale("en");
});

describe("message list", () => {
  // ja: メッセージは時刻、重要度、内容を持ち、重要度を指定しなければ「情報」になる
  it("records the time, severity and text, with info as the default severity", () => {
    const before = Date.now();
    useUiStore().log("Saved");
    useUiStore().log("Failed", "error");
    const [saved, failed] = useMessagesStore().items;
    expect(saved).toMatchObject({ severity: "info", text: "Saved" });
    expect(failed.severity).toBe("error");
    expect(saved.time).toBeGreaterThanOrEqual(before);
    expect(failed.id).toBeGreaterThan(saved.id);
  });

  // ja: 一覧は新しいメッセージを上に並べる
  it("lists the newest message first", () => {
    const messages = useMessagesStore();
    messages.add("first");
    messages.add("second");
    expect(messages.rows.map((m) => m.text)).toEqual(["second", "first"]);
  });

  // ja: 200件を超えると、古いメッセージから削除する
  it("keeps the newest 200 messages", () => {
    const messages = useMessagesStore();
    for (let i = 0; i <= MESSAGE_LIMIT; i++) messages.add(`line ${i}`);
    expect(MESSAGE_LIMIT).toBe(200);
    expect(messages.items).toHaveLength(MESSAGE_LIMIT);
    expect(messages.items[0].text).toBe("line 1");
  });

  // ja: ツールの操作の案内はステータスバーに表示し、一覧には追加しない
  it("shows tool guidance in the status bar without listing it", () => {
    const ui = useUiStore();
    ui.hint("Wire: click to add points");
    expect(ui.lastMessage).toBe("Wire: click to add points");
    expect(useMessagesStore().items).toEqual([]);
  });

  // ja: 重要度のバッジで行を絞り込める。件数は絞り込みに関係なく全体の数を示す
  it("filters rows by severity while the counts keep the totals", () => {
    const messages = useMessagesStore();
    messages.add("a", "error");
    messages.add("b", "warning");
    messages.add("c");
    messages.toggleSeverity("info");
    expect(messages.rows.map((m) => m.text)).toEqual(["b", "a"]);
    expect(messages.counts).toEqual({ error: 1, warning: 1, info: 1 });
    messages.toggleSeverity("info");
    expect(messages.rows).toHaveLength(3);
  });

  // ja: 選択した行だけが「コピー」の対象になり、絞り込みで隠した行は選択されていない扱いになる
  it("selects one row and forgets it while the filter hides it", () => {
    const messages = useMessagesStore();
    messages.add("a", "error");
    messages.select(messages.items[0].id);
    expect(messages.selected?.text).toBe("a");
    messages.toggleSeverity("error");
    expect(messages.selected).toBeNull();
    messages.toggleSeverity("error");
    expect(messages.selected).toBeNull();
    messages.select(messages.items[0].id);
    messages.select(messages.items[0].id);
    expect(messages.selected).toBeNull();
  });

  // ja: 赤い件数は、一覧を最後に開いたあとのエラーの数。開くと0になる
  it("counts the errors logged since the list was last opened", () => {
    const messages = useMessagesStore();
    messages.add("a", "error");
    messages.add("b", "warning");
    messages.add("c", "error");
    expect(messages.unreadErrors).toBe(2);
    messages.toggle();
    expect(messages.panelOpen).toBe(true);
    expect(messages.unreadErrors).toBe(0);
  });

  // ja: 一覧を開いている間に出たエラーは、未読に数えない
  it("does not count errors that arrive while the list is open", () => {
    const messages = useMessagesStore();
    messages.open();
    messages.add("a", "error");
    messages.toggle();
    expect(messages.panelOpen).toBe(false);
    expect(messages.unreadErrors).toBe(0);
  });

  // ja: 「クリア」は一覧とステータスバーの文を空にする
  it("clearing empties the list and the status bar text", () => {
    const ui = useUiStore();
    const messages = useMessagesStore();
    ui.log("Failed", "error");
    ui.clearLog();
    expect(messages.items).toEqual([]);
    expect(messages.unreadErrors).toBe(0);
    expect(ui.lastMessage).toBe("");
  });

  // ja: コピーする文字列は、1行ごとに時刻、種類、内容をタブで区切る
  it("copies each row as time, kind and text separated by tabs", () => {
    const time = new Date(2026, 0, 2, 14, 5, 9).getTime();
    expect(formatTime(time)).toBe("14:05:09");
    const rows = [
      { id: 2, time, severity: "error" as const, text: "Could not save", detail: "os error 28" },
      { id: 1, time, severity: "info" as const, text: "two\nlines\tand a tab" },
    ];
    expect(copyText(rows, (s) => s.toUpperCase())).toBe(
      "14:05:09\tERROR\tCould not save (os error 28)\n14:05:09\tINFO\ttwo lines and a tab",
    );
  });
});

describe("toasts in the message list", () => {
  // ja: トーストは題と本文をまとめた1行として一覧に残り、成功のトーストは「情報」になる
  it("adds one row per toast, with a success toast listed as info", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "Could not save", body: "a.mdkproj: no permission" });
    toasts.push({ kind: "ok", title: "Done" });
    toasts.push({ kind: "warn", title: "Partly" });
    expect(useMessagesStore().items.map((m) => [m.severity, m.text])).toEqual([
      ["error", "Could not save. a.mdkproj: no permission"],
      ["info", "Done"],
      ["warning", "Partly"],
    ]);
    expect(useUiStore().lastMessage).toBe("Partly");
  });

  // ja: トーストを閉じても一覧の行は残る
  it("keeps the row after the toast is closed", () => {
    const toasts = useToastsStore();
    toasts.dismiss(toasts.push({ kind: "err", title: "a" }));
    expect(useMessagesStore().items).toHaveLength(1);
  });

  // ja: エラーのトーストには「メッセージを表示」を追加し、押すと一覧を開く
  it("offers to show the message list on an error toast", () => {
    const toasts = useToastsStore();
    toasts.push({ kind: "err", title: "a" });
    const [action] = toasts.items[0].actions;
    expect(action.label).toBe("Show messages");
    action.run();
    expect(useMessagesStore().panelOpen).toBe(true);
  });

  // ja: ほかの操作が2つあるトーストと、エラー以外のトーストには「メッセージを表示」を置かない
  it("adds no list action to a full error toast or to other kinds", () => {
    const toasts = useToastsStore();
    const action = { label: "x", run: () => {} };
    toasts.push({ kind: "err", title: "a", actions: [action, action] });
    toasts.push({ kind: "warn", title: "b" });
    expect(toasts.items[0].actions.map((a) => a.label)).toEqual(["x", "x"]);
    expect(toasts.items[1].actions).toEqual([]);
  });
});
