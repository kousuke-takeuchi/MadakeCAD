// 回路の計算の失敗は、電圧降下の一覧とステータスバーでも、帯と同じ読める文で示す。
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, h } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { useSimulationStore } from "../stores/simulation";
import SimVoltageDrops from "./SimVoltageDrops.vue";
import { failureSentence } from "./solveBand";

const raw = "ngspiceの実行に失敗しました: doAnalyses: singular matrix";
const sentence = "回路の計算に失敗しました。電源と負荷の接続を確認してください。";
let pinia: Pinia;

beforeEach(() => {
  i18n.global.locale.value = "ja";
  pinia = createPinia();
  setActivePinia(pinia);
});

describe("a failed calculation", () => {
  // ja: ログに使う文は読める文にし、電源がないなど図面の直し方を述べている文はそのまま使う
  it("is described with a readable sentence, keeping a sentence that already says what to fix", () => {
    expect(failureSentence(raw, i18n.global.t)).toBe(sentence);
    expect(failureSentence(`Link API 400: ${raw}`, i18n.global.t)).toBe(sentence);
    expect(failureSentence("電源がありません", i18n.global.t)).toBe("電源がありません");
  });

  // ja: 電圧降下の一覧には読める文を出し、計算プログラムの出力は［詳細］を押すまで出さない
  it("shows the readable sentence in the voltage drop list, with the raw text only behind the detail button", async () => {
    useSimulationStore().dropsError = raw;
    const app = createSSRApp({ render: () => h(SimVoltageDrops, { loads: [], sheetColumn: false }) }).use(pinia).use(i18n);
    app.provide("controller", {});
    const html = await renderToString(app);
    expect(html).toContain(sentence);
    expect(html).toContain("詳細");
    expect(html).not.toContain("singular");
  });
});
