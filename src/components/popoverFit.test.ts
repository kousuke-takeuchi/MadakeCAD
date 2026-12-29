import { describe, expect, it } from "vitest";

import source from "./TerminalEditorDialog.vue?raw";

const template = source.slice(source.indexOf("<template>"), source.indexOf("<style"));

describe("terminal editor popovers", () => {
  // ja: 端子台エディタの指定の画面は、すべて画面の中に収まる位置へ移動するので、ボタンが画面の外へ出ない
  it("keeps every popover of the terminal editor inside the window", () => {
    const popovers = template.match(/<div[^>]*class="popover(?: wide)?"[^>]*>/g) ?? [];
    expect(popovers.length).toBe(7);
    for (const tag of popovers) expect(tag).toContain("v-keep-inside");
  });

  // ja: 端子台エディタのダイアログは、はみ出した指定の画面を切り取らない
  it("does not clip the popovers at the edge of the dialog", () => {
    const dialog = /\n\.dialog \{([^}]*)\}/.exec(source)?.[1].replace(/\/\*[\s\S]*?\*\//g, "") ?? "";
    expect(dialog).toContain("max-height");
    expect(dialog).not.toContain("overflow");
  });

  // ja: 多段生成と予備挿入のプレビューは、シンボルの内部の名前ではなく表示用の名前を示す
  it("shows the display names of terminal blocks in the previews", () => {
    for (const preview of ["levelsPreview", "sparePreview"]) {
      expect(template).toContain(`blockName(${preview}.symbolFrom)`);
      expect(template).toContain(`blockName(${preview}.symbolTo)`);
      expect(template).not.toMatch(new RegExp(`\\{\\{ ${preview}\\.symbol`));
    }
  });
});
