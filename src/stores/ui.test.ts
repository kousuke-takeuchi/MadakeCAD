import { setActivePinia, createPinia } from "pinia";
import { describe, it, expect, beforeEach } from "vitest";
import { useUiStore } from "./ui";
import { useMessagesStore } from "./messages";
import { useChatStore } from "./chat";
import { setLocale } from "../i18n";
import en from "../locales/en.json";
import ja from "../locales/ja.json";

describe("ui store: 左ドックのタブとチャット下書き", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  // ja: 既定はプロジェクトタブ+チャット折りたたみ
  it("defaults are the project tab with the chat collapsed", () => {
    const ui = useUiStore();
    const chat = useChatStore();
    expect(ui.leftPanelTab).toBe("project");
    expect(chat.panelOpen).toBe("collapsed");
  });

  // ja: openAgentTabでエージェントタブ切替とチャット展開が同時に行われる
  it("openAgentTab switches to the agent tab and expands the chat together", () => {
    const ui = useUiStore();
    const chat = useChatStore();
    ui.openAgentTab();
    expect(ui.leftPanelTab).toBe("chat");
    expect(chat.panelOpen).toBe("expanded");
  });

  // ja: closeAgentTabでプロジェクトタブへ戻り、チャットも畳まれる
  it("closeAgentTab returns to the project tab and collapses the chat", () => {
    const ui = useUiStore();
    const chat = useChatStore();
    ui.openAgentTab();
    ui.closeAgentTab();
    expect(ui.leftPanelTab).toBe("project");
    expect(chat.panelOpen).toBe("collapsed");
  });

  // ja: チャット下書きはドックと浮きカードで共有される
  it("the chat draft is shared between the dock and the floating card", () => {
    const ui = useUiStore();
    ui.setChatDraft("24V系にヒューズを追加して");
    expect(ui.chatDraft).toBe("24V系にヒューズを追加して");
    ui.setChatDraft("");
    expect(ui.chatDraft).toBe("");
  });
});

describe("表示クラス (レイヤ)", () => {
  // ja: 既定では全表示クラスが表示される
  it("all view classes are visible by default", () => {
    const ui = useUiStore();
    expect(ui.isClassVisible("wires")).toBe(true);
    expect(ui.isClassVisible("grid")).toBe(true);
    expect(ui.isClassVisible("frame")).toBe(true);
  });

  // ja: toggleViewClassで表示クラスの非表示・再表示を切り替える
  it("toggleViewClass hides and re-shows a class", () => {
    const ui = useUiStore();
    ui.toggleViewClass("texts");
    expect(ui.isClassVisible("texts")).toBe(false);
    expect(ui.isClassVisible("wires")).toBe(true);
    ui.toggleViewClass("texts");
    expect(ui.isClassVisible("texts")).toBe(true);
  });
});

// 盤レイアウトシート (M4仕様 §8) を開いたときのリボン・左ドックの切り替え。
// .pen「M4デザイン - リボン パネル/レポート/管理タブ」の注記
// 「パネルタブは盤レイアウトシート選択時に自動アクティブ化」。
describe("シート種別に合わせた画面の切り替え", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  // ja: 起動直後のリボンは回路図タブ
  it("starts on the schematic ribbon tab", () => {
    expect(useUiStore().ribbonTab).toBe("schematic");
  });

  // ja: 盤レイアウトシートを開くとリボンのパネルタブと左ドックの未配置部品が自動で開く
  it("opens the panel ribbon tab and the unplaced parts dock for a panel sheet", () => {
    const ui = useUiStore();
    ui.syncSheetKind("panel");
    expect(ui.ribbonTab).toBe("panel");
    expect(ui.leftPanelTab).toBe("panel");
  });

  // ja: 回路図シートへ戻すと回路図タブとプロジェクトツリーへ戻る
  it("returns to the schematic tab and the project tree on a schematic sheet", () => {
    const ui = useUiStore();
    ui.syncSheetKind("panel");
    ui.syncSheetKind("schematic");
    expect(ui.ribbonTab).toBe("schematic");
    expect(ui.leftPanelTab).toBe("project");
  });

  // ja: 自分で開いた表示タブは盤シートを開いても勝手に切り替わらない
  it("leaves a ribbon tab the user chose after the panel tab is once shown", () => {
    const ui = useUiStore();
    ui.syncSheetKind("panel");
    ui.setRibbonTab("view");
    ui.syncSheetKind("schematic");
    expect(ui.ribbonTab).toBe("view");
  });

  // ja: エージェントと会話中は左ドックのタブを取り上げない
  it("does not steal the left dock from an open agent conversation", () => {
    const ui = useUiStore();
    ui.openAgentTab();
    ui.syncSheetKind("panel");
    expect(ui.ribbonTab).toBe("panel");
    expect(ui.leftPanelTab).toBe("chat");
  });
});

describe("ui store: the status bar message", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    setLocale("en");
  });

  // ja: 起動直後のステータスバーは、設定の言語が読み込まれたあと、その言語で基本の操作を案内する
  it("the startup hint follows the language once the settings have loaded", () => {
    const ui = useUiStore();
    expect(ui.lastMessage).toBe(en.ui.welcome);
    setLocale("ja");
    expect(ui.lastMessage).toBe(ja.ui.welcome);
  });

  // ja: 起動時の案内は操作の記録には入らない
  it("the startup hint is not part of the message history", () => {
    expect(useMessagesStore().items).toEqual([]);
  });

  // ja: 操作のメッセージが出ると、案内の代わりにそのメッセージを表示する
  it("a logged message replaces the hint", () => {
    const ui = useUiStore();
    ui.log("Saved");
    expect(ui.lastMessage).toBe("Saved");
  });

  // ja: メッセージを消すと基本の案内へ戻り、記録は残る
  it("clearing the message returns to the hint and keeps the history", () => {
    const ui = useUiStore();
    ui.log("Wire: click to add points");
    ui.clearMessage();
    expect(ui.lastMessage).toBe(en.ui.welcome);
    expect(useMessagesStore().items.map((m) => m.text)).toEqual(["Wire: click to add points"]);
  });

  // ja: メッセージを消したあとに出たメッセージは表示する
  it("a message logged after clearing is shown", () => {
    const ui = useUiStore();
    ui.log("first");
    ui.clearMessage();
    ui.log("second");
    expect(ui.lastMessage).toBe("second");
  });

  // ja: 記録が上限の200件を超えても、新しいメッセージを表示する
  it("the newest message still shows after the history passes its 200 line limit", () => {
    const ui = useUiStore();
    for (let i = 0; i < 205; i++) ui.log(`line ${i}`);
    ui.clearMessage();
    ui.log("latest");
    expect(useMessagesStore().items).toHaveLength(200);
    expect(ui.lastMessage).toBe("latest");
  });
});

