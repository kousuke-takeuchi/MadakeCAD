// 古い形式のファイルを開いた後の確認のダイアログ (画面37) の仕様。
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { createPinia, setActivePinia, type Pinia } from "pinia";
import { i18n } from "../i18n";
import { useConversionStore } from "../stores/conversion";
import ConversionDialog from "./ConversionDialog.vue";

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

const render = () => renderToString(createSSRApp(ConversionDialog).use(pinia).use(i18n));

describe("conversion dialog", () => {
  // ja: 件数、要確認を先にした一覧、古いファイルを残す名前を表示する
  it("counts the notes, lists what needs checking first and names the kept copy", async () => {
    useConversionStore().show("制御盤A.mdkproj", ["変えた内容", "確認する内容"], {
      note_kinds: ["changed", "needs_check"],
      kept_copy: "制御盤A.v33.mdkproj.bak",
    });
    const html = await render();
    expect(html).toContain("新しい形式への変換");
    expect(html).toContain("「制御盤A.mdkproj」は旧形式のファイルです。新しい形式に変換して開きました。");
    expect(html).toContain("要確認 1 件、変更 1 件");
    expect(html.indexOf("確認する内容")).toBeLessThan(html.indexOf("変えた内容"));
    expect(html).toContain("最初の保存で、元のファイルを「制御盤A.v33.mdkproj.bak」に残します。");
  });

  // ja: 変更だけのときは変更の件数だけを表示し、写しを作らないときは写しの説明を表示しない
  it("shows only the change count and no copy sentence when no copy is made", async () => {
    useConversionStore().show("a.mdkproj", ["x", "y"], { note_kinds: ["changed", "changed"] });
    const html = await render();
    expect(html).toContain("変更 2 件");
    expect(html).not.toContain("要確認");
    expect(html).not.toContain("に残します");
  });

  // ja: 「一覧をコピー」は、区分と内容をタブで区切って1行ずつコピーする
  it("copies one line per note with its kind", () => {
    const store = useConversionStore();
    store.show("a.mdkproj", ["x", "y"], { note_kinds: ["changed", "needs_check"] });
    expect(store.copyText).toBe("要確認\ty\n変更\tx");
  });

  // ja: 「OK」で閉じると、もう表示しない
  it("is gone once closed", async () => {
    const store = useConversionStore();
    store.show("a.mdkproj", ["x"], { note_kinds: ["changed"] });
    store.close();
    expect(await render()).not.toContain("新しい形式への変換");
  });
});
