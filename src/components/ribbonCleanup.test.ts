// リボンの仕様: 押して機能するボタンだけを並べ、表示名は実際の動作と一致させる。
import { createPinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import { useUiStore, type RibbonTab } from "../stores/ui";
import RibbonBar from "./RibbonBar.vue";

const TABS: RibbonTab[] = ["home", "project", "schematic", "panel", "report", "io", "view", "admin"];

/** 指定タブのリボンを描画して、ボタンの表示名を並び順で返す。 */
async function buttonLabels(tab: RibbonTab): Promise<string[]> {
  const pinia = createPinia();
  setActivePinia(pinia);
  useUiStore().setRibbonTab(tab);
  const app = createSSRApp(RibbonBar).use(pinia).use(i18n);
  app.provide("controller", { tool: "select", setTool() {}, deleteSelection() {} });
  const html = await renderToString(app);
  const body = html.slice(html.indexOf('class="ribbon-body"'));
  return [...body.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) =>
    m[1].replace(/<svg[\s\S]*?<\/svg>/g, "").replace(/<!--[\s\S]*?-->|<[^>]+>/g, "").trim(),
  );
}

async function allLabels(): Promise<string[]> {
  const labels: string[] = [];
  for (const tab of TABS) labels.push(...(await buttonLabels(tab)));
  return labels;
}

describe("ribbon", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });
  beforeEach(() => setActivePinia(createPinia()));

  // ja: 機能のない操作(部品DB管理・表題欄の編集・型番から挿入・複数母線・トリムなど)はリボンに表示しない
  it("does not show any button without a working function", async () => {
    const labels = await allLabels();
    for (const removed of [
      "部品DB管理", "マクロ管理", "表題欄の編集", "型番から挿入", "ルックアップ編集", "レール整列",
      "複数母線", "信号矢印", "トリム", "移動", "端子台", "帳票のシート化", "CSV書き出し", "出力対象の選択",
    ]) {
      expect(labels, removed).not.toContain(removed);
    }
  });

  // ja: 選択ツールに切り替える大ボタンの表示名は「選択」になる
  it("labels the button that switches to the select tool as Select", async () => {
    const labels = await buttonLabels("schematic");
    expect(labels).toContain("選択");
    expect(labels).not.toContain("編集");
  });

  // ja: どのタブを開いても、押せるボタンが少なくとも1つ表示される
  it("has at least one button on every tab", async () => {
    for (const tab of TABS) expect((await buttonLabels(tab)).length, tab).toBeGreaterThan(0);
  });
});
