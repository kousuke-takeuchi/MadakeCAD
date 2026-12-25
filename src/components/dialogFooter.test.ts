// ダイアログのフッタの仕様 (design/opendesign/DESIGN.md「ボタン」: 実行するボタン、キャンセルの順)。
import { describe, expect, it } from "vitest";

const sources = import.meta.glob("./**/*.vue", { query: "?raw", eager: true, import: "default" }) as Record<
  string,
  string
>;

/** フッタ (`class="footer"`、ポップオーバーの`popover-actions`など) の中身を、ファイルごとに取り出す。 */
function footers(source: string): string[] {
  const pattern = /\n( *)<(footer|div) class="(?:footer|dfoot|rc-foot|actions|popover-actions)[^"]*"[^>]*>(.*?)\n\1<\/\2>/gs;
  return [...source.matchAll(pattern)].map((m) => m[3]);
}

/** キャンセルのボタンの位置 (文言のキーが`cancel`または`unsavedCancel`)。無ければ-1。 */
function cancelIndex(footer: string): number {
  return footer.search(/t\(["'][\w.]*\.(cancel|unsavedCancel)["']\)/);
}

describe("dialog footers", () => {
  // ja: どのダイアログとポップオーバーでも、フッタは実行するボタン(保存、適用、OKなど)を先に、「キャンセル」をその右に並べる
  it("puts the action button first and Cancel to its right in every dialog and popover", () => {
    const checked: string[] = [];
    for (const [file, source] of Object.entries(sources)) {
      for (const footer of footers(source)) {
        const primary = footer.indexOf("btn primary");
        const cancel = cancelIndex(footer);
        if (primary < 0 || cancel < 0) continue;
        checked.push(file);
        expect(primary, file).toBeLessThan(cancel);
      }
    }
    // 走査が空振りしていないこと (フッタの書き方が変わったら、このテストの読み方も直す)
    expect(checked.length).toBeGreaterThanOrEqual(14);
  });
});
