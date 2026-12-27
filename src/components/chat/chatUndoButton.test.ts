// 回答の下の「元に戻す」を、どの回答に表示するかの仕様。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { i18n } from "../../i18n";
import { normalizeConversation, useChatStore } from "../../stores/chat";
import ChatDock from "./ChatDock.vue";

const CONV = "11111111-1111-4111-8111-111111111111";
const BUTTON = "元に戻す</button>";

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

/** 図面に残っている編集の数が`live`の回答を並べた会話を開く。 */
function open(live: number[]) {
  const store = useChatStore();
  const messages = live.map((live_edits, i) => ({
    turn_id: `0000000${i}-0000-4000-8000-000000000000`,
    role: "assistant" as const,
    text: `回答${i + 1}`,
    live_edits,
    // どの回答も、途中で履歴は長くなっている
    applied_undo_depth: { start: i, end: i + 1 },
  }));
  store.conversations = [normalizeConversation({ id: CONV, session_id: null, model: null, messages })];
  store.activeId = CONV;
  return store;
}

const html = () => renderToString(createSSRApp(ChatDock).use(pinia).use(i18n));

describe("undo button under an answer", () => {
  // ja: 編集が図面に残っている回答のうち、最新の1つにだけ「元に戻す」を表示する
  it("appears only under the newest answer whose edits are in the drawing", async () => {
    open([1, 2, 0]);
    const page = await html();

    expect(page.split(BUTTON)).toHaveLength(2);
    expect(page.indexOf(BUTTON)).toBeGreaterThan(page.indexOf("回答2"));
    expect(page.indexOf(BUTTON)).toBeLessThan(page.indexOf("回答3"));
    // 図面に編集が残っていない回答には、「図面に適用済み」も表示しない
    expect(page.split("図面に適用済み")).toHaveLength(3);
  });

  // ja: どの回答の編集も図面に残っていなければ、「元に戻す」を表示しない
  it("does not appear when no answer has edits in the drawing", async () => {
    open([0, 0]);
    const page = await html();

    expect(page).toContain("回答2");
    expect(page).not.toContain(BUTTON);
    expect(page).not.toContain("図面に適用済み");
  });

  // ja: 応答中は「元に戻す」を表示しない
  it("does not appear while an answer is running", async () => {
    open([1]).setRunning(CONV, true);

    expect(await html()).not.toContain(BUTTON);
  });
});
