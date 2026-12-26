// 会話の削除の画面の仕様 (design/opendesign/screens/30-chat-delete.html)。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { createSSRApp, type Component } from "vue";
import { renderToString } from "vue/server-renderer";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { i18n } from "../../i18n";
import { useChatStore } from "../../stores/chat";
import { closeTopModal, resetModals } from "../modalRegistry";
import ChatDeleteDialog from "./ChatDeleteDialog.vue";
import ChatHistoryMenu from "./ChatHistoryMenu.vue";
import ChatHistoryPopup from "./ChatHistoryPopup.vue";

const A = "11111111-1111-4111-8111-111111111111";
const B = "22222222-2222-4222-8222-222222222222";
const NOTE =
  "削除した会話は元に戻せません。会話で変更した図面はそのまま残ります。やり取り単位の「元に戻す」は使えなくなります。";

let pinia: Pinia;
const render = (component: Component, props: Record<string, unknown> = {}) =>
  renderToString(createSSRApp(component, props).use(pinia).use(i18n));

function seed(id: string, text: string) {
  useChatStore().conversations.push({
    id,
    session_id: null,
    messages: [{ role: "user", text, applied_undo_depth: { start: 0, end: 0 } } as never],
    model: null,
    updated_at: 0,
  });
}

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

describe("chat history popup", () => {
  // ja: 会話の行には「会話を削除」のごみ箱を置き、一覧の下に「すべての会話を削除...」を表示する
  it("has a delete button on each row and a delete-all link below", async () => {
    seed(A, "a");
    const html = await render(ChatHistoryPopup);
    expect(html).toContain('title="会話を削除"');
    expect(html).toContain("すべての会話を削除...");
  });

  // ja: 応答中の行にはごみ箱を表示しない
  it("has no delete button on a conversation that is answering", async () => {
    seed(A, "a");
    seed(B, "b");
    useChatStore().setRunning(A, true);
    const html = await render(ChatHistoryPopup);
    expect(html.match(/title="会話を削除"/g)).toHaveLength(1);
  });

  // ja: 会話が無いときは「すべての会話を削除...」を表示しない
  it("has no delete-all link without conversations", async () => {
    const html = await render(ChatHistoryPopup);
    expect(html).toContain("会話はまだありません");
    expect(html).not.toContain("すべての会話を削除");
  });
});

describe("chat history context menu", () => {
  // ja: 会話の右クリックメニューは「会話を開く」と「会話を削除...」を表示する
  it("offers to open or delete the conversation", async () => {
    const html = await render(ChatHistoryMenu, { x: 0, y: 0, running: false });
    expect(html).toContain("会話を開く");
    expect(html).toContain("会話を削除...");
  });

  // ja: 応答中の会話の右クリックメニューは「会話を開く」だけを表示する
  it("offers only to open a conversation that is answering", async () => {
    const html = await render(ChatHistoryMenu, { x: 0, y: 0, running: true });
    expect(html).toContain("会話を開く");
    expect(html).not.toContain("会話を削除");
  });

  // ja: 開いている右クリックメニューは、Escキーでメニューだけを閉じる
  it("closes on Esc", async () => {
    resetModals();
    const onClose = vi.fn();
    await render(ChatHistoryMenu, { x: 0, y: 0, running: false, onClose });
    expect(closeTopModal()).toBe(true);
    expect(onClose).toHaveBeenCalledOnce();
    resetModals();
  });
});

describe("chat delete confirmation", () => {
  // ja: 1件の削除は、会話の題名と、元に戻せないことの説明を表示して確認する
  it("names the conversation and says it cannot be undone", async () => {
    seed(A, "端子台の番号をそろえて");
    useChatStore().requestDelete({ kind: "one", id: A });
    const html = await render(ChatDeleteDialog);
    expect(html).toContain("会話の削除");
    expect(html).toContain("「端子台の番号をそろえて」を削除しますか?");
    expect(html).toContain(NOTE);
    expect(html.indexOf(">削除<")).toBeLessThan(html.indexOf(">キャンセル<"));
  });

  // ja: すべて削除は、削除する件数を表示して確認する
  it("shows how many conversations a delete-all removes", async () => {
    seed(A, "a");
    seed(B, "b");
    useChatStore().requestDelete({ kind: "all" });
    const html = await render(ChatDeleteDialog);
    expect(html).toContain("このプロジェクトの会話 2 件を削除しますか?");
    expect(html).toContain("すべて削除");
    expect(html).not.toContain("は残します");
  });

  // ja: 応答中の会話があるすべて削除は、その件数を残すと知らせる
  it("says which conversations a delete-all keeps", async () => {
    seed(A, "a");
    seed(B, "b");
    useChatStore().setRunning(B, true);
    useChatStore().requestDelete({ kind: "all" });
    const html = await render(ChatDeleteDialog);
    expect(html).toContain("このプロジェクトの会話 1 件を削除しますか?");
    expect(html).toContain("応答中の会話 1 件は残します。");
  });
});
