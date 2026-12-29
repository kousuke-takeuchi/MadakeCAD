// 画面の言語ごとの言葉づかい: 同じ項目には同じ名前を使い、固定の文も表示言語で出す。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, h } from "vue";
import { renderToString } from "vue/server-renderer";
import ChatMessage from "../components/chat/ChatMessage.vue";
import { i18n } from "../i18n";
import { CANCELLED_MESSAGE } from "../stores/chat";
import { nextCaseName } from "../stores/simulation";
import en from "./en.json";
import zh from "./zh.json";
import es from "./es.json";
import fr from "./fr.json";
import de from "./de.json";

const original = i18n.global.locale.value;
beforeEach(() => {
  setActivePinia(createPinia());
  i18n.global.locale.value = "en";
});
afterEach(() => {
  i18n.global.locale.value = original;
});

describe("wording of the screens", () => {
  // ja: 英語では配線の色と太さを、どの画面でも「Wire color」「Wire size」と呼ぶ
  it("calls the color and the size of a wire the same everywhere in English", () => {
    expect([en.properties.color, en.editTools.color, en.placeTools.wireType.color, en.wireParts.color]).toEqual(Array(4).fill("Wire color"));
    expect(en.properties.gauge).toBe("Wire size");
    expect([en.placeTools.wireType.sq, en.wireParts.sq, en.cable.sqRow, en.electricalSettings.sq]).toEqual(Array(4).fill("Wire size (sq)"));
    for (const messages of [en, zh, es, fr, de]) {
      // キー名は見ず、画面に出る文だけを見る
      expect(JSON.stringify(messages, (_, v) => (v && typeof v === "object" ? Object.values(v) : v))).not.toMatch(/colour|gauge/i);
    }
  });

  // ja: 対象が1個のときは、英語では単数形で知らせる
  it("uses the singular for one item", () => {
    const t = i18n.global.t;
    expect(t("ui.transformSkippedLog", { count: 1 }, 1)).toMatch(/^1 selected item was left as it is:/);
    expect(t("ui.transformSkippedLog", { count: 2 }, 2)).toMatch(/^2 selected items were left as they are:/);
  });

  // ja: 中断した応答の表示は、表示言語で出す
  it("shows a cancelled turn in the language of the screen", async () => {
    const message = { id: "m1", role: "assistant", turn_id: "", text: "", tool_calls: [], blocks: [], applied_revisions: { start: 0, end: 0 }, applied_undo_depth: { start: 0, end: 0 }, error: CANCELLED_MESSAGE };
    const app = createSSRApp({ render: () => h(ChatMessage, { message: message as never }) }).use(createPinia()).use(i18n);
    const html = await renderToString(app);
    expect(html).toContain("Cancelled");
    expect(html).not.toContain(CANCELLED_MESSAGE);
  });

  // ja: 新しい計算ケースの名前は、表示言語の言葉で作る
  it("names a new study case in the language of the screen", () => {
    expect(nextCaseName([])).toBe("Case 1");
  });
});
