// メッセージの一覧とステータスバーの仕様: 表示する文言と状態。
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import { useMessagesStore } from "../stores/messages";
import { useUiStore } from "../stores/ui";
import MessagesPanel from "./MessagesPanel.vue";
import StatusBar from "./StatusBar.vue";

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

const panel = () => renderToString(createSSRApp(MessagesPanel).use(pinia).use(i18n));
const statusBar = () =>
  renderToString(
    createSSRApp(StatusBar)
      .use(pinia)
      .use(i18n)
      .provide("controller", { cursorWorld: { x: 0, y: 0 }, vp: { scale: 4 } }),
  );

describe("message list panel", () => {
  // ja: 閉じている間は一覧を表示しない
  it("shows nothing while closed", async () => {
    expect(await panel()).not.toContain("メッセージ");
  });

  // ja: メッセージがないときは「メッセージはまだありません。」と表示する
  it("says there is no message yet", async () => {
    useMessagesStore().open();
    const html = await panel();
    expect(html).toContain("メッセージはまだありません。");
    expect(html).toContain("エラー 0");
    expect(html).not.toContain("クリア");
  });

  // ja: 絞り込みで行がすべて隠れたときは、重要度の絞り込みの確認を案内する
  it("points at the severity filter when it hides every row", async () => {
    const messages = useMessagesStore();
    messages.add("a");
    messages.toggleSeverity("info");
    messages.open();
    const html = await panel();
    expect(html).toContain("表示するメッセージはありません。重要度の絞り込みを確認してください。");
    expect(html).not.toContain("すべてコピー");
  });

  // ja: 行は時刻、種類、内容を表示し、「コピー」は行を選択している間だけ表示する
  it("lists time, kind and text, and offers copy only with a selected row", async () => {
    const messages = useMessagesStore();
    messages.add("保存できませんでした", "error");
    messages.open();
    let html = await panel();
    expect(html).toMatch(/\d\d:\d\d:\d\d/);
    expect(html).toContain("時刻");
    expect(html).toContain("保存できませんでした");
    expect(html).toContain("すべてコピー");
    expect(html).not.toMatch(/>コピー</);
    messages.select(messages.items[0].id);
    html = await panel();
    expect(html).toMatch(/>コピー</);
    expect(html).toContain('aria-pressed="true"');
  });
});

describe("status bar message entry", () => {
  // ja: 一覧のボタンは常に表示し、未読のエラーがあるときだけ件数を付ける
  it("always shows the list button and the unread error count only when there is one", async () => {
    let html = await statusBar();
    expect(html).toContain('title="メッセージを表示"');
    expect(html).not.toContain("unread");
    useUiStore().log("失敗しました", "error");
    html = await statusBar();
    expect(html).toMatch(/class="unread"[^]*?1<\/span>/);
  });

  // ja: ステータスバーの文は、全文をツールチップで表示する
  it("puts the whole message in the tooltip of the status text", async () => {
    useUiStore().log("長いメッセージの全文");
    expect(await statusBar()).toContain('title="長いメッセージの全文"');
  });
});
